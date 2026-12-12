use crate::game::Game;
use crate::season_awards::{SeasonAwards, compute_division_season_awards};
use chrono::{DateTime, Datelike, Duration, Utc};
use domain::league::{
    CompetitionFormat, CompetitionScope, CompetitionType, FixtureStatus, League, StandingEntry,
};
use domain::manager::Manager;
use domain::message::*;
use domain::player::PlayerSeasonStats;
use domain::staff::{Staff, StaffAttributes, StaffRole};
use domain::team::{FinancialTransaction, FinancialTransactionKind, TeamSeasonRecord};

mod berths;
pub(crate) mod season_calendar;
mod summary;
use berths::{
    apply_domestic_berth_promotion_relegation, apply_pyramid_promotion_relegation_with,
    resolve_domestic_berth_fields,
};
pub(crate) use berths::{apply_pyramid_promotion_relegation_in_country_with, is_ladder_tier};
pub use berths::{
    berth_qualified_entrants, competition_has_incoming_berths, continental_qualified_entrants,
    resolve_continental_fields,
};
use summary::{DivisionChange, describe_the_renewed_world, division_change_of};
pub use summary::{EndOfSeasonSummary, UserCupResult, UserDivisionMove};

pub fn expected_fixture_count(team_count: usize) -> Option<usize> {
    if team_count >= 2 {
        // Double round robin: every club plays every other home and away.
        // Odd-sized leagues reach the same total via byes.
        Some(team_count * (team_count - 1))
    } else {
        None
    }
}

pub fn has_full_schedule(league: &League) -> bool {
    match expected_fixture_count(league.standings.len()) {
        Some(expected_fixture_count) => {
            league
                .fixtures
                .iter()
                .filter(|fixture| fixture.counts_for_league_standings())
                .count()
                == expected_fixture_count
        }
        None => false,
    }
}

fn free_agent_team_name() -> String {
    ["Free", "Agent"].join(" ")
}

/// Returns true if at least one competitive fixture has been completed or any
/// standing entry records a played match. Used as a guard to prevent premature
/// end-of-season processing for a season that has not yet kicked off.
pub fn season_has_started(league: &League) -> bool {
    league
        .fixtures
        .iter()
        .any(|f| f.counts_for_league_standings() && f.status == FixtureStatus::Completed)
        || league.standings.iter().any(|e| e.played > 0)
}

/// True when a league's season has started and no more scheduled fixtures
/// remain. Unlike `is_league_complete` this does not require a full schedule to
/// be present — which makes it suitable for prize money / history distribution
/// where we only want to skip leagues that are actively in-progress.
pub(crate) fn is_league_season_ended(league: &League) -> bool {
    season_has_started(league)
        && !league
            .fixtures
            .iter()
            .any(|f| f.counts_for_league_standings() && f.status == FixtureStatus::Scheduled)
}

pub fn is_league_complete(league: &League) -> bool {
    season_has_started(league)
        && has_full_schedule(league)
        && league
            .fixtures
            .iter()
            .filter(|fixture| fixture.counts_for_league_standings())
            .all(|fixture| fixture.status == FixtureStatus::Completed)
}

/// Whether the rollover regenerates this competition. League tables that are mid-season (started
/// but not finished) return false so their fixtures are not wiped during a hemisphere-foreign
/// rollover. A cup is regenerated once its edition is finished, or when it has no fixtures yet
/// (freshly-seeded cups must receive new participants each season). A cup with a tie still to
/// play, a final the calendar postponed past the league's last round, say, is kept: the sweep
/// plays or moves it, and it is never dropped unplayed.
pub fn is_regenerated_at_rollover(competition: &League) -> bool {
    match competition.rules.format {
        CompetitionFormat::LeagueTable => is_league_season_ended(competition),
        CompetitionFormat::Knockout | CompetitionFormat::GroupAndKnockout => {
            is_cup_edition_finished(competition)
        }
        CompetitionFormat::LeaguePhaseAndKnockout => {
            crate::league_phase::edition_is_renewable(competition)
        }
    }
}

/// Whether the rollover regenerates `competition`, given whether any league-phase edition is still
/// being played: a finished European edition waits for a sibling still being played (its
/// titleholder is not known yet) and is renewed by the daily renewal instead. The one definition
/// the rollover and the season harness share.
pub fn is_renewed_at_rollover(competition: &League, european_edition_in_progress: bool) -> bool {
    is_regenerated_at_rollover(competition)
        && !(european_edition_in_progress && crate::league_phase::rules_of(competition).is_some())
}

/// A cup with nothing in it is a fresh one; otherwise it is finished once every tie is played.
/// The round bookkeeping is not asked: a round closes, and the next one is drawn, in the same step
/// that records its last result.
pub(crate) fn is_cup_edition_finished(cup: &League) -> bool {
    cup.fixtures
        .iter()
        .all(|fixture| fixture.status == FixtureStatus::Completed)
}

/// Whether a national cup of the player's own country still has this season's final to win.
///
/// Only cups with authored rules wait: a generated cup keeps the old behaviour and never holds the
/// rollover back. For the cups that do wait, only a tie dated on or after today can still be
/// played, so a stranded one cannot block the rollover for ever, and a cup already renewed for the
/// next edition belongs to the season after the one being settled and never blocks it.
fn a_user_national_cup_is_still_to_win(
    game: &Game,
    user_countries: &std::collections::BTreeSet<&str>,
    settling_season: u32,
    today: &str,
) -> bool {
    game.competitions.iter().any(|competition| {
        competition.kind == CompetitionType::Cup
            && competition.scope == CompetitionScope::Domestic
            && competition.rules.format == CompetitionFormat::Knockout
            && competition.rules.cup.is_authored()
            && competition
                .country_id
                .as_deref()
                .is_some_and(|country| user_countries.contains(country))
            && competition.season <= settling_season
            && !competition.fixtures.is_empty()
            && !is_cup_edition_finished(competition)
            && has_a_reachable_remaining_tie(competition, today)
    })
}

/// Check if the season is complete for the purposes of allowing rollover.
/// Only the user's own league(s) gate the button; foreign leagues on different
/// hemispheres may still be in progress and are skipped during regeneration.
pub fn is_season_complete(game: &Game) -> bool {
    // Only the user's own league(s) gate the season-complete button. Other
    // leagues (different hemisphere, foreign divisions) may still be in
    // progress without blocking the rollover.
    let user_id = game.manager.team_id.as_deref().unwrap_or_default();
    if !game.competitions.is_empty() {
        let user_leagues: Vec<&League> = game
            .competitions
            .iter()
            .filter(|c| {
                c.rules.format == CompetitionFormat::LeagueTable
                    && c.participant_ids.iter().any(|id| id == user_id)
            })
            .collect();
        if !user_leagues.is_empty() {
            if !user_leagues.iter().copied().all(is_league_complete) {
                return false;
            }
            // The rest of the user's own pyramid has to be finished too, or the
            // rollover fires while a division below is still playing and the
            // ladder skips the whole country. Brazil is the shipped case: its
            // first division starts in January and its second in March, so at
            // the first division's last matchday the second still had eight
            // rounds to go. Promotion happened every *other* season, and the
            // second division skipped a calendar year each time.
            //
            // Waiting costs nothing on the calendar — the first division's next
            // season still starts on its own date in January. Only tiers that
            // have actually kicked off can block, so a division whose fixtures
            // were never generated cannot strand a career.
            let user_countries: std::collections::BTreeSet<&str> = user_leagues
                .iter()
                .filter_map(|league| league.country_id.as_deref())
                .collect();
            let today = game.clock.current_date.format("%Y-%m-%d").to_string();
            // The season the player's own tables are settling. A cup already renewed for the next
            // edition (its opener near enough for the daily cup hook) belongs to that next season,
            // not this one: its unplayed next bracket must not hold this rollover back for ever.
            let settling_season = user_leagues
                .iter()
                .map(|league| league.season)
                .max()
                .unwrap_or(0);
            // A national cup of the user's country has to be won before the season turns over:
            // a final left to the next season would be renewed over, unplayed.
            if a_user_national_cup_is_still_to_win(game, &user_countries, settling_season, &today) {
                return false;
            }
            let countrymen_still_playing = game.competitions.iter().any(|competition| {
                berths::is_ladder_tier(competition)
                    && competition
                        .country_id
                        .as_deref()
                        .is_some_and(|country| user_countries.contains(country))
                    && season_has_started(competition)
                    && !is_league_season_ended(competition)
                    && has_a_fixture_still_to_come(competition, &today)
            });
            // Nor can the rollover fire while another country's league that runs the same calendar
            // year is still playing. With real calendars a 34-round league finishes in April and a
            // 46-round one in late June: rolling over at the first left the second mid-season, which
            // is then skipped by the regeneration, finishes alone, and sits idle until the
            // *following* rollover, whose renewed season starts a month after it. In the FM24 world
            // that was a full calendar year with no Premier League, and every later season played
            // from May to January. "The same year" is read from the fixtures, not from a declared
            // start month that a package may leave at its default: the leagues' first rounds fall
            // within two months of the user's. A league on the other side of the year (Brazil,
            // starting in January) is not concurrent and still rolls over on its own calendar.
            let user_first_rounds: Vec<chrono::NaiveDate> = user_leagues
                .iter()
                .filter_map(|league| first_league_round(league))
                .collect();
            let concurrent_league_still_playing = game.competitions.iter().any(|competition| {
                berths::is_ladder_tier(competition)
                    && competition
                        .country_id
                        .as_deref()
                        .is_some_and(|country| !user_countries.contains(country))
                    && first_league_round(competition).is_some_and(|first| {
                        user_first_rounds.iter().any(|user_first| {
                            (first - *user_first).num_days().abs() <= CONCURRENT_START_WINDOW_DAYS
                        })
                    })
                    && season_has_started(competition)
                    && !is_league_season_ended(competition)
                    && has_a_fixture_still_to_come(competition, &today)
            });
            return !(countrymen_still_playing || concurrent_league_still_playing);
        }
        // Fallback when user has no known league (e.g. international-only):
        // all league tables must complete before rollover is available.
        let all_leagues: Vec<&League> = game
            .competitions
            .iter()
            .filter(|c| c.rules.format == CompetitionFormat::LeagueTable)
            .collect();
        return !all_leagues.is_empty() && all_leagues.into_iter().all(is_league_season_ended);
    }
    // Legacy single-league path.
    let leagues: Vec<&League> = game.league.iter().collect();
    !leagues.is_empty() && leagues.into_iter().all(is_league_complete)
}

const PRIZE_MONEY_BY_POSITION: [i64; 10] = [
    5_000_000, 3_000_000, 1_500_000, 750_000, 400_000, 300_000, 250_000, 200_000, 175_000, 150_000,
];

const SEASON_PAYOUT_LEDGER_DESCRIPTION_KEY: &str = "be.msg.seasonPayout.ledgerDescription";

fn position_suffix(position: u32) -> &'static str {
    match position {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

fn backend_text_with_params(key: &str, params: [(&str, String); 3]) -> String {
    let mut text = String::from(key);

    for (index, (param_name, param_value)) in params.into_iter().enumerate() {
        text.push(if index == 0 { '?' } else { '&' });
        text.push_str(param_name);
        text.push('=');
        text.push_str(&param_value);
    }

    text
}

fn prize_money_ledger_description(season: u32, position: u32, suffix: &str) -> String {
    backend_text_with_params(
        SEASON_PAYOUT_LEDGER_DESCRIPTION_KEY,
        [
            ("season", season.to_string()),
            ("position", position.to_string()),
            ("suffix", suffix.to_string()),
        ],
    )
}

fn prize_money_for_position(position: u32) -> i64 {
    if position == 0 {
        return 0;
    }

    PRIZE_MONEY_BY_POSITION
        .get(position.saturating_sub(1) as usize)
        .copied()
        .unwrap_or(150_000)
}

/// Prize money for a finishing position, halved for each tier below the top
/// flight (tier 0 = top division).
fn division_prize_money(position: u32, tier: u32) -> i64 {
    prize_money_for_position(position) >> tier
}

/// Leagues whose first rounds fall within this many days of each other play the same year.
const CONCURRENT_START_WINDOW_DAYS: i64 = 60;

/// The date of a league table's first round of league fixtures, if it has any.
fn first_league_round(league: &League) -> Option<chrono::NaiveDate> {
    league
        .fixtures
        .iter()
        .filter(|fixture| fixture.counts_for_league_standings())
        .filter_map(|fixture| chrono::NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").ok())
        .min()
}

/// True when `competition` still has a match the day loop can reach.
///
/// A fixture is played on the day it is dated, and the loop never looks back,
/// so one the clock has already passed is unreachable and its competition will
/// never report its season ended. Such a tier is stale rather than playing, and
/// waiting on it would mean the season could never complete at all: the
/// rollover would refuse forever and the end-of-season screen would never
/// appear — the very failure the country-wide wait exists to prevent.
fn has_a_fixture_still_to_come(competition: &League, today: &str) -> bool {
    competition.fixtures.iter().any(|fixture| {
        fixture.counts_for_league_standings()
            && fixture.status == FixtureStatus::Scheduled
            && fixture.date.as_str() >= today
    })
}

/// Whether a knockout competition still has a tie the day loop can reach: a competitive fixture
/// dated today or later. One the clock has already passed will never be played, so it must not
/// hold the rollover for ever.
pub(crate) fn has_a_reachable_remaining_tie(competition: &League, today: &str) -> bool {
    competition.fixtures.iter().any(|fixture| {
        fixture.is_competitive()
            && fixture.status == FixtureStatus::Scheduled
            && fixture.date.as_str() >= today
    })
}

/// Reduce a country's tables to one per division.
///
/// A split-season country plays the same clubs through an Apertura and a
/// Clausura, which are two competitions over one division. Counted separately
/// they were ranked as though the second were a tier below the first, so an
/// Argentine club banked a top-flight prize for one half and a second-division
/// prize for the other — 7,500,000 for a single year — and its career history
/// gained two entries every season.
///
/// The half that finishes last is the one kept: it is the table the club ends
/// its year on. `group` is already ordered by rank, and that order is preserved.
/// The clubs a competition registers.
fn division_roster(league: &League) -> std::collections::BTreeSet<&str> {
    league.participant_ids.iter().map(String::as_str).collect()
}

/// The date a competition last played, or `None` if it never has.
///
/// This is what decides which of a country's repeated tables counts: the half
/// the year ended on. One definition, because the payout and the user's own
/// summary must pick the same one — a club crowned champion from the opening
/// table and paid for second from the closing one is telling the player two
/// different stories about the same season.
fn division_finished_on(league: &League) -> Option<&str> {
    league
        .fixtures
        .iter()
        .filter(|fixture| fixture.status == FixtureStatus::Completed)
        .map(|fixture| fixture.date.as_str())
        .max()
}

fn collapse_repeated_divisions(group: &mut Vec<&League>) {
    let roster = division_roster;
    let finished_on = division_finished_on;

    let mut kept: Vec<&League> = Vec::with_capacity(group.len());
    for league in group.iter().copied() {
        match kept
            .iter()
            .position(|other| !roster(other).is_empty() && roster(other) == roster(league))
        {
            Some(index) if finished_on(league) > finished_on(kept[index]) => kept[index] = league,
            Some(_) => {}
            None => kept.push(league),
        }
    }
    *group = kept;
}

/// A division whose season has just been played out: its final table, how far
/// down its own pyramid it sits, the season it belongs to, and the day it ended.
pub(crate) struct FinishedDivision {
    pub(crate) standings: Vec<StandingEntry>,
    pub(crate) tier: u32,
    pub(crate) season: u32,
    pub(crate) finished_on: String,
}

impl FinishedDivision {
    /// The clubs of the division, whose transfer envelopes renew once the ladder has moved.
    pub(crate) fn club_ids(&self) -> Vec<String> {
        self.standings
            .iter()
            .map(|standing| standing.team_id.clone())
            .collect()
    }
}

/// The finished-division record of one played-out table. `fallback` dates it when the table has no
/// completed fixture to read (an empty or restored edition).
pub(crate) fn finished_division_of(league: &League, tier: u32, fallback: &str) -> FinishedDivision {
    FinishedDivision {
        standings: league.sorted_standings(),
        tier,
        season: league.season,
        finished_on: division_finished_on(league)
            .map(str::to_string)
            .unwrap_or_else(|| fallback.to_string()),
    }
}

/// Final standings for every league-table competition that has finished,
/// falling back to the legacy single league.
///
/// Tier is the rank by `priority` among *all* the leagues sharing a country,
/// not just the finished ones. Ranking the finished ones alone made a second
/// division the top flight whenever the first was still playing, and prize
/// money is halved per tier — so its champion banked a top-flight 5,000,000
/// instead of 2,500,000.
///
/// Each division also carries its own season. The caller used to stamp every
/// record with the *user's* season, which mislabels a foreign league running on
/// another calendar: its 2034 results were recorded as 2035.
fn division_standings_with_tiers(game: &Game) -> Vec<FinishedDivision> {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    if game.competitions.is_empty() {
        return game
            .league
            .iter()
            .map(|league| finished_division_of(league, 0, &today))
            .collect();
    }
    ranked_divisions(game)
        .into_iter()
        .filter(|(league, _)| is_league_season_ended(league))
        .map(|(league, tier)| finished_division_of(league, tier, &today))
        .collect()
}

/// The finished divisions of one country, ranked exactly as the rollover ranks them, so a country
/// the daily hook renews is paid and recorded before its tables are cleared.
///
/// Repeated halves of a split season collapse to the one the year ended on, inside
/// [`ranked_divisions`], so this pays a country like Argentina once rather than twice.
pub(crate) fn finished_divisions_of_country(game: &Game, country: &str) -> Vec<FinishedDivision> {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    ranked_divisions(game)
        .into_iter()
        .filter(|(league, _)| {
            league.country_id.as_deref() == Some(country) && is_league_season_ended(league)
        })
        .map(|(league, tier)| finished_division_of(league, tier, &today))
        .collect()
}

/// Every league-table division of the world with how far down its own pyramid it sits (0 the top
/// flight), finished or not: the ranking [`division_standings_with_tiers`] pays out by, and the one
/// a club's earlier finish is read against ([`division_tiers`]), so there is one answer to "which
/// tier is this".
fn ranked_divisions(game: &Game) -> Vec<(&League, u32)> {
    use std::collections::BTreeMap;

    let mut by_country: BTreeMap<&str, Vec<&League>> = BTreeMap::new();
    let mut standalone: Vec<&League> = Vec::new();
    // The same predicate the ladder admits on. A cup or a regional side
    // competition can be scored as a table and share a country, but it is not a
    // rung of the pyramid: ranked as one it takes a tier number, and because it
    // often shares a roster with the real division it could win the collapse
    // below and hand that division's prize money and history to whoever
    // happened to win it.
    for league in game
        .competitions
        .iter()
        .filter(|competition| berths::is_ladder_tier(competition))
    {
        match league.country_id.as_deref() {
            Some(country) => by_country.entry(country).or_default().push(league),
            None => standalone.push(league),
        }
    }

    let mut divisions: Vec<(&League, u32)> = Vec::new();
    for mut group in by_country.into_values() {
        group.sort_by_key(|league| league.priority);
        collapse_repeated_divisions(&mut group);
        divisions.extend(
            group
                .into_iter()
                .enumerate()
                .map(|(tier, league)| (league, tier as u32)),
        );
    }
    divisions.extend(standalone.into_iter().map(|league| (league, 0)));
    divisions
}

/// The tier of each division of the world by its id (0 the top flight). A division the pyramid does
/// not rank (a cup, a repeated edition) is absent, and a reader takes that as "no answer".
pub(crate) fn division_tiers(game: &Game) -> std::collections::HashMap<String, u32> {
    if game.competitions.is_empty() {
        return game
            .league
            .iter()
            .map(|league| (league.id.clone(), 0))
            .collect();
    }
    ranked_divisions(game)
        .into_iter()
        .map(|(league, tier)| (league.id.clone(), tier))
        .collect()
}

/// Roll every competition over to the next season: apply promotion/relegation
/// to domestic pyramids, regenerate fixtures and standings in place (preserving
/// each competition's identity), and keep the legacy `league` slot in sync.
///
/// `rollover_anchor` is the global trigger point (current date + 28 days). Each
/// competition advances its own edition and keeps its configured opener when
/// it is still ahead. An overdue opener is postponed to this anchor rather than
/// skipping the edition or generating unplayable past fixtures.
fn regenerate_competitions_for_new_season(
    game: &mut Game,
    _next_season: u32,
    rollover_anchor: DateTime<Utc>,
) {
    // Fall back to the legacy single league when no competition list exists yet.
    if game.competitions.is_empty()
        && let Some(league) = game.league.clone()
    {
        game.competitions.push(league);
    }
    if game.competitions.is_empty() {
        return;
    }
    crate::edition_archive::archive_finished_editions(
        &mut game.edition_archive,
        &game.competitions,
    );

    // Read the World Cup field from this cycle's qualifying before competitions
    // are retired below.
    let kickoff = game.clock.current_date + Duration::days(2);
    let world_cup_due = crate::world_cup::is_world_cup_summer(kickoff.year());
    let qualified_field = if world_cup_due {
        // The club season can finish before the campaign's June dates play
        // out; settle whatever remains (the last matchday, the playoff) so the
        // field is derived from a finished campaign, not a truncated one.
        // Seeded per year so a reloaded save settles to the same field.
        crate::world_cup::settle_outstanding_qualifying(game);
        let host = crate::world_cup::host_for_year(game, kickoff.year());
        crate::world_cup::qualified_field_from_game(
            game,
            crate::world_cup::FORMAT_48.field,
            host.as_deref(),
        )
    } else {
        None
    };

    // World Cups and their qualifying are one-shot competitions: retire last
    // cycle's editions instead of regenerating them, and stage new ones when the
    // calendar says so. A full qualifying campaign spans two seasons, so an
    // in-progress campaign (its cup still ahead) survives the intermediate
    // rollover and is re-anchored below.
    let kickoff_year = kickoff.year().max(0) as u32;
    game.competitions.retain(|competition| {
        if !crate::world_cup::is_world_cup_competition(competition) {
            return true;
        }
        (crate::world_cup::is_world_cup_qualifying(competition)
            || crate::world_cup::is_world_cup_playoff(competition))
            && competition.season > kickoff_year
    });
    let remaining_ids: std::collections::HashSet<String> = game
        .competitions
        .iter()
        .map(|competition| competition.id.clone())
        .collect();
    game.active_competition_ids
        .retain(|competition_id| remaining_ids.contains(competition_id));

    // Continental qualification reflects the season just completed: capture each
    // continental field from final domestic standings and cup winners before
    // regeneration resets those standings.
    let berth_fields = resolve_continental_fields(game);
    // A finished European edition waits for a sibling still being played: renewing it now would
    // draw its next edition before the sibling's titleholder is known, and the place would be lost.
    // It keeps its edition and the field set aside; the daily renewal settles all three together.
    let defer_european = crate::league_phase::any_edition_in_progress(&game.competitions);
    let regenerates = |competition: &League| is_renewed_at_rollover(competition, defer_european);
    let domestic_berth_fields = resolve_domestic_berth_fields(game);
    let mut continental_entrants: std::collections::HashMap<String, Vec<String>> = game
        .competitions
        .iter()
        .filter(|competition| {
            competition.scope == CompetitionScope::Continental
                && competition.kind == CompetitionType::ContinentalClub
        })
        .map(|competition| {
            // Data-defined berths win when present (resolved together so the
            // cascade and cross-target exclusivity hold); otherwise fall back to
            // the inferred top-of-each-first-division + cup-winners field.
            let entrants = berth_fields
                .get(&competition.id)
                .cloned()
                .unwrap_or_else(|| continental_qualified_entrants(game, competition));
            (competition.id.clone(), entrants)
        })
        .collect();
    // Inferred fields offer the same strongest clubs to every league-phase competition; a club
    // holds one European place, the higher competition's.
    crate::league_phase::exclusivity::make_fields_exclusive(game, &mut continental_entrants);

    let movements = {
        let mut ties = crate::playoff_sim::SquadTies {
            players: &game.players,
            seed: game.seed,
            date: rollover_anchor.format("%Y-%m-%d").to_string(),
        };
        apply_pyramid_promotion_relegation_with(&mut game.competitions, &mut ties)
    };
    for record in &movements {
        crate::edition_archive::attach_movements(&mut game.edition_archive, record);
    }
    apply_domestic_berth_promotion_relegation(game, &domestic_berth_fields);

    // Re-seed continental competitions with this season's qualified entrants
    // before regeneration resets their brackets. Done as a separate pass so
    // cups that haven't started yet (no fixtures) still get new participants
    // even when the completeness guard below would otherwise skip them.
    //
    // A competition that is mid-season is the one case that must be left
    // alone: it keeps its own fixtures and standings, so handing it next
    // season's field leaves a table scoring clubs that are no longer in it and
    // fixtures between clubs it no longer lists.
    for competition in game.competitions.iter_mut() {
        let Some(entrants) = continental_entrants.get(&competition.id) else {
            continue;
        };
        if crate::league_phase::rules_of(competition).is_some() {
            let renewing = regenerates(competition);
            crate::league_phase::rollover::offer_field(competition, entrants, renewing);
            continue;
        }
        if entrants.len() >= 2
            && (competition.fixtures.is_empty() || is_regenerated_at_rollover(competition))
        {
            competition.participant_ids = entrants.clone();
        }
    }

    // The competitions the player has already seen the dates of: a league kept through the
    // rollover because its season has not ended. The calendar step records a move of theirs.
    let retained: std::collections::HashSet<String> = game
        .competitions
        .iter()
        .filter(|competition| !regenerates(competition))
        .map(|competition| competition.id.clone())
        .collect();
    // The cups fed by divisions read their entrants now that the divisions have moved.
    let refreshed_cup_entrants =
        crate::cup_entrants::refreshed_entrants(&game.competitions, &game.teams);
    let seed = game.seed;
    let european_coefficients = crate::league_phase::coefficient::european_coefficients(game);
    for competition in game.competitions.iter_mut() {
        // A surviving mid-campaign qualifying competition must not be rebuilt
        // as a plain league — its groups and played results carry over; the
        // international-calendar pass below re-anchors its remaining fixtures.
        if crate::world_cup::is_world_cup_competition(competition) {
            continue;
        }
        if !regenerates(competition) {
            // A competition still playing, or one the daily country hook has already renewed for
            // its next edition. A foreign league whose own opener is still ahead is renewed here
            // on that opener (the rollover only does it early), so it never drifts off its
            // calendar; see `turn::country_renewal`.
            continue;
        }

        let season_calendar::NextEdition {
            season: comp_next_season,
            start: comp_next_start,
        } = season_calendar::next_edition(competition, &game.clock, rollover_anchor);

        match competition.rules.format {
            CompetitionFormat::LeagueTable => {
                crate::schedule::regenerate_league_for_season(
                    competition,
                    comp_next_season,
                    comp_next_start,
                );
            }
            CompetitionFormat::GroupAndKnockout => {
                crate::group_stage::regenerate_for_season(
                    competition,
                    comp_next_season,
                    comp_next_start,
                );
            }
            CompetitionFormat::LeaguePhaseAndKnockout => crate::league_phase::rollover::renew(
                competition,
                &game.teams,
                &game.edition_archive,
                &european_coefficients,
                seed,
                (comp_next_season, comp_next_start),
            ),
            CompetitionFormat::Knockout => {
                if let Some(entrants) = refreshed_cup_entrants.get(&competition.id) {
                    competition.participant_ids = entrants.clone();
                    competition.rules.cup.draw_salt = seed;
                }
                crate::schedule::regenerate_knockout_for_season(
                    competition,
                    comp_next_season,
                    comp_next_start,
                );
            }
        }
    }

    manage_international_calendar(
        game,
        rollover_anchor,
        kickoff,
        world_cup_due,
        qualified_field,
        &retained,
    );
    refresh_user_competition_scope(game);
    game.sync_legacy_league();
}

/// Put the user's competitions back in scope after the ladder has moved their
/// club between divisions.
///
/// `active_competition_ids` is the simulation scope chosen when the career
/// started, and an empty list means no filter at all. Rollover already drops
/// the ids of retired competitions, but nothing ever added the division a
/// promoted or relegated club now plays in. The day loop skips competitions
/// out of scope, so it could not see the user's own fixtures, fell through to
/// the legacy `game.league` mirror, and ran their match against whichever
/// competition happened to sort first — an English manager relegated to the
/// second division was sent to an Argentine fixture.
///
/// `resolve_simulation_scope` applies this same rule when the career starts,
/// and taking a new job calls this too — otherwise a manager appointed
/// mid-career keeps a scope that never mentions their new club, and the day
/// loop resolves their own matches through dormant simulation.
pub fn refresh_user_competition_scope(game: &mut Game) {
    if game.active_competition_ids.is_empty() {
        return;
    }
    let Some(team_id) = game.manager.team_id.clone() else {
        return;
    };
    let joined: Vec<String> = game
        .competitions
        .iter()
        .filter(|competition| {
            competition.participant_ids.contains(&team_id)
                && !game.active_competition_ids.contains(&competition.id)
        })
        .map(|competition| competition.id.clone())
        .collect();
    game.active_competition_ids.extend(joined);
}

/// Decide what the upcoming season's international calendar looks like:
/// - a World Cup summer stages the tournament in the break (no club friendlies);
/// - the season before a World Cup hosts qualifying in the windows;
/// - any other season hosts national-team friendlies in the windows.
fn manage_international_calendar(
    game: &mut Game,
    next_start: DateTime<Utc>,
    kickoff: DateTime<Utc>,
    world_cup_due: bool,
    qualified_field: Option<Vec<String>>,
    retained: &std::collections::HashSet<String>,
) {
    if world_cup_due {
        if !game
            .competitions
            .iter()
            .any(crate::world_cup::is_world_cup_competition)
        {
            crate::world_cup::schedule_world_cup_with_field(
                game,
                kickoff,
                &crate::world_cup::FORMAT_48,
                qualified_field,
            );
        }
        // The tournament fills the break; clear any stale window friendlies.
        for national_team in game.national_teams.iter_mut() {
            national_team.fixtures.clear();
        }
        // No windows to keep clear of and no preseason friendlies, but the regenerated club
        // competitions still have to share the calendar with each other.
        crate::world::foundations::settle_club_calendar(game, &Default::default(), retained);
        return;
    }

    let window_dates = crate::national_team::international_window_dates(next_start);
    if window_dates.is_empty() {
        return;
    }
    let leads_into_world_cup = crate::world_cup::season_leads_into_world_cup(next_start);
    let starts_qualifying = crate::world_cup::season_starts_world_cup_qualifying(next_start);
    let qualifying_in_progress = game
        .competitions
        .iter()
        .any(crate::world_cup::is_world_cup_qualifying);
    // Qualifying spreads each window's matches across a multi-day block, so club
    // fixtures must keep clear of the whole span rather than just the openers.
    let blackout =
        crate::national_team::international_blackout_dates(next_start, qualifying_in_progress);
    for national_team in game.national_teams.iter_mut() {
        national_team.fixtures.clear();
    }
    crate::world::foundations::place_club_calendar(game, &blackout, retained);

    if leads_into_world_cup {
        // The windows host the qualifying campaign instead of friendlies: the
        // second half of a two-season campaign continues on this season's
        // windows; a world without one (a save that started late) squeezes a
        // compressed campaign into the single remaining season.
        if qualifying_in_progress {
            crate::world_cup::continue_world_cup_qualifying(game, &window_dates);
        } else {
            crate::world_cup::schedule_world_cup_qualifying(
                game,
                next_start.year() + 1,
                &window_dates,
            );
        }
        return;
    }

    if starts_qualifying {
        // Two summers out: the full home-and-away campaign gets under way.
        // The in-progress guard mirrors the branch above — under the four-year
        // cadence a campaign can't still be running here, but scheduling must
        // never double up if that invariant ever bends.
        if !qualifying_in_progress {
            crate::world_cup::schedule_world_cup_qualifying(
                game,
                next_start.year() + 2,
                &window_dates,
            );
        }
        return;
    }

    if qualifying_in_progress {
        // Unreachable under the four-year cadence, but if a campaign ever
        // survives into a neutral season, keep it anchored to this season's
        // windows rather than stacking friendlies on top of stale fixtures.
        crate::world_cup::continue_world_cup_qualifying(game, &window_dates);
        return;
    }

    // Which nations meet in which window. Keyed by the year the windows belong to, so a
    // replay of this rollover draws the same fixtures.
    let mut friendlies_rng =
        game.rng_for("national-team-friendlies", &next_start.year().to_string());
    crate::national_team::schedule_national_team_friendlies(
        &mut game.national_teams,
        &window_dates,
        &mut friendlies_rng,
    );
}

/// The league-table competition the user's club contests. Falls back to the
/// primary competition when the user has no club in any division (e.g. an
/// unemployed manager) or for legacy single-league saves.
pub fn user_division<'a>(game: &'a Game, user_team_id: &str) -> Option<&'a League> {
    club_league_table(game, user_team_id).or(game.league.as_ref())
}

/// The league table a club contests, for any club. `None` when no league table lists it (a cup
/// has no table).
///
/// A split-season country runs a club through more than one table. Take the one the year
/// ended on — the same one the payout and the club's record are taken from — or the summary
/// crowns them from one half while they are paid for the other.
pub fn club_league_table<'a>(game: &'a Game, club_id: &str) -> Option<&'a League> {
    let contains_club = |competition: &League| {
        competition.rules.format == CompetitionFormat::LeagueTable
            && (competition.participant_ids.iter().any(|id| id == club_id)
                || competition
                    .standings
                    .iter()
                    .any(|standing| standing.team_id == club_id))
    };

    game.competitions
        .iter()
        .filter(|competition| contains_club(competition))
        .max_by(|left, right| {
            division_finished_on(left)
                .cmp(&division_finished_on(right))
                .then_with(|| right.priority.cmp(&left.priority))
        })
}

/// Send a board message when the user's club starts the new season in a
/// different division of its pyramid (promoted when the new division ranks
/// higher, relegated when it ranks lower).
fn notify_user_division_change(game: &mut Game, change: Option<&DivisionChange>, date: &str) {
    let Some(change) = change else {
        return;
    };
    let kind = if change.promoted {
        "promotion"
    } else {
        "relegation"
    };
    let msg_id = format!("{kind}_{}", change.renewed_season);
    if crate::inbox::already_emitted(game, &msg_id) {
        return;
    }

    let mut params = std::collections::HashMap::new();
    params.insert("division".to_string(), change.division_name.clone());
    params.insert("season".to_string(), change.renewed_season.to_string());

    let message = InboxMessage::new(
        msg_id,
        String::new(),
        String::new(),
        String::new(),
        date.to_string(),
    )
    .with_category(MessageCategory::BoardDirective)
    .with_priority(MessagePriority::High)
    .with_sender_role("")
    .with_i18n(
        &format!("be.msg.{kind}.subject"),
        &format!("be.msg.{kind}.body"),
        params,
    )
    .with_sender_i18n("be.sender.boardOfDirectors", "be.role.chairman");
    crate::inbox::emit(game, message);
}

/// Process end-of-season: record history, compute awards, reset stats, generate next season.
/// Returns a summary struct for the frontend to display.
/// What a season's end does to squads: players age and some retire, every AI
/// club rebuilds before the new season rather than on its next review day — a
/// summer's retirements can take several players from one club at once — and
/// then every club takes its youth intake. The intake comes last so the rebuild
/// cannot promote a youngster on the day he joins: academy promotion goes by
/// rating, and nothing else would stop a fifteen-year-old being picked.
pub fn apply_season_end_squad_turnover(game: &mut Game, date: chrono::NaiveDate, season: u32) {
    crate::aging::apply_seasonal_aging(game, date, season);
    crate::ai_contracts::plan_every_ai_squad(game);
    crate::youth_intake::apply_youth_intake(game, date, season);
}

/// Records a finished division on its clubs' careers and pays its prize money. Returns the clubs
/// whose prize money actually reached the ledger. The transfer envelope each club takes into the
/// new season is *not* set here: it is read against the division the club now plays in, which is
/// only known once the ladder has moved (`transfer_envelope::renew_envelopes`).
///
/// The rollover and the daily country hook share it so a country renewed on its own calendar is
/// crowned and paid the same way as one the rollover settles, exactly once.
pub(crate) fn record_and_pay_finished_division(
    game: &mut Game,
    division: FinishedDivision,
) -> std::collections::HashSet<String> {
    let FinishedDivision {
        standings,
        tier,
        season,
        finished_on,
    } = division;
    let mut paid = std::collections::HashSet::new();
    for (idx, standing) in standings.iter().enumerate() {
        let position = (idx + 1) as u32;
        let prize_money = division_prize_money(position, tier);
        let team_id = standing.team_id.clone();
        let prize_posted = if prize_money > 0 {
            let date = chrono::NaiveDate::parse_from_str(&finished_on, "%Y-%m-%d")
                .unwrap_or_else(|_| game.clock.current_date.date_naive());
            match crate::finances::post(
                game,
                &team_id,
                prize_money,
                crate::finances::CashKind::PrizeMoney,
                date,
            ) {
                Ok(_) => {
                    paid.insert(team_id.clone());
                    true
                }
                Err(err) => {
                    log::error!("end-of-season prize post failed for {team_id}: {err}");
                    false
                }
            }
        } else {
            false
        };
        if let Some(team) = game.teams.iter_mut().find(|t| t.id == team_id) {
            team.history.push(TeamSeasonRecord {
                origin: domain::record_origin::RecordOrigin::Recorded,
                season,
                league_position: position,
                tier: Some(tier),
                played: standing.played,
                won: standing.won,
                drawn: standing.drawn,
                lost: standing.lost,
                goals_for: standing.goals_for,
                goals_against: standing.goals_against,
            });
            team.form.clear();

            if prize_posted {
                team.financial_ledger.push(FinancialTransaction {
                    date: finished_on.clone(),
                    description: prize_money_ledger_description(
                        season,
                        position,
                        position_suffix(position),
                    ),
                    amount: prize_money,
                    kind: FinancialTransactionKind::PrizeMoney,
                });
            }
        }
    }

    crate::reputation::update_team_reputation(game, &standings);
    paid
}

/// What the season's final table and awards say about the user's division, before anything the
/// rollover changes.
fn opening_summary(
    game: &Game,
    (season, league_name): (u32, String),
    final_standings: &[StandingEntry],
    (user_position, user_standing): (u32, Option<&StandingEntry>),
    awards: &SeasonAwards,
) -> EndOfSeasonSummary {
    let champion_id = final_standings
        .first()
        .map(|s| s.team_id.clone())
        .unwrap_or_default();
    let champion_name = game
        .teams
        .iter()
        .find(|t| t.id == champion_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();

    EndOfSeasonSummary {
        season,
        league_name,
        champion_id,
        champion_name,
        user_position,
        user_points: user_standing.map(|s| s.points).unwrap_or(0),
        user_won: user_standing.map(|s| s.won).unwrap_or(0),
        user_drawn: user_standing.map(|s| s.drawn).unwrap_or(0),
        user_lost: user_standing.map(|s| s.lost).unwrap_or(0),
        user_goals_for: user_standing.map(|s| s.goals_for).unwrap_or(0),
        user_goals_against: user_standing.map(|s| s.goals_against).unwrap_or(0),
        golden_boot_player: awards
            .golden_boot
            .first()
            .map(|e| e.player_name.clone())
            .unwrap_or_default(),
        golden_boot_goals: awards
            .golden_boot
            .first()
            .map(|e| e.value as u32)
            .unwrap_or(0),
        poty_player: awards
            .player_of_year
            .first()
            .map(|e| e.player_name.clone())
            .unwrap_or_default(),
        poty_rating: awards
            .player_of_year
            .first()
            .map(|e| e.value)
            .unwrap_or(0.0),
        total_teams: final_standings.len() as u32,
        season_awards: awards.clone(),
        ..EndOfSeasonSummary::default()
    }
}

/// Each player's season goes on his record, the squads turn over, and the season's counters
/// start again.
fn record_player_season(game: &mut Game, season: u32) {
    for player in game.players.iter_mut() {
        if player.stats.appearances > 0 {
            let team_name = player
                .team_id
                .as_ref()
                .and_then(|tid| game.teams.iter().find(|t| &t.id == tid))
                .map(|t| t.name.clone())
                .unwrap_or_else(free_agent_team_name);
            let team_id = player.team_id.clone().unwrap_or_default();

            player.career.push(domain::player::CareerEntry {
                season,
                team_id,
                team_name,
                appearances: player.stats.appearances,
                goals: player.stats.goals,
                assists: player.stats.assists,
                synthetic: false,
            });
        }
    }

    apply_season_end_squad_turnover(game, game.clock.current_date.date_naive(), season);

    for player in game.players.iter_mut() {
        // Reset stats for next season
        player.stats = PlayerSeasonStats::default();
    }
}

/// The season's matches and finish go on the manager's career, in the open spell at this club.
fn record_manager_season(
    game: &mut Game,
    user_standing: Option<&StandingEntry>,
    user_position: u32,
    user_team_id: &str,
) {
    let Some(standing) = user_standing else {
        return;
    };
    let total_matches = standing.won + standing.drawn + standing.lost;
    game.manager.career_stats.matches_managed += total_matches;
    game.manager.career_stats.wins += standing.won;
    game.manager.career_stats.draws += standing.drawn;
    game.manager.career_stats.losses += standing.lost;
    if user_position == 1 {
        game.manager.career_stats.trophies += 1;
    }
    let best = game.manager.career_stats.best_finish;
    if best.is_none() || best.unwrap() > user_position {
        game.manager.career_stats.best_finish = Some(user_position);
    }
    // Update or create career history entry for current team
    let team_name = game
        .teams
        .iter()
        .find(|t| t.id == user_team_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let today_str = game.clock.current_date.format("%Y-%m-%d").to_string();
    // Check if there's an existing open entry for this team
    let existing = game
        .manager
        .career_history
        .iter_mut()
        .find(|e| e.team_id == user_team_id && e.end_date.is_none());
    if let Some(entry) = existing {
        entry.matches += total_matches;
        entry.wins += standing.won;
        entry.draws += standing.drawn;
        entry.losses += standing.lost;
        let prev_best = entry.best_league_position;
        if prev_best.is_none() || prev_best.unwrap() > user_position {
            entry.best_league_position = Some(user_position);
        }
    } else {
        game.manager
            .career_history
            .push(domain::manager::ManagerCareerEntry {
                origin: domain::record_origin::RecordOrigin::Recorded,
                team_id: user_team_id.to_string(),
                team_name,
                start_date: today_str,
                end_date: None,
                matches: total_matches,
                wins: standing.won,
                draws: standing.drawn,
                losses: standing.lost,
                best_league_position: Some(user_position),
            });
    }
}

/// What paying the finished divisions settled, as far as the rest of the rollover needs it.
struct SettledDivisions {
    user_tier: u32,
    user_prize_posted: bool,
    /// Every club of the divisions settled.
    club_ids: Vec<String>,
}

/// Team season history, prize money and reputation for every league division, not just the
/// user's competition, so the whole pyramid crowns champions and keeps records.
fn settle_finished_divisions(game: &mut Game, user_team_id: &str) -> SettledDivisions {
    let divisions = division_standings_with_tiers(game);
    let mut settled = SettledDivisions {
        user_tier: divisions
            .iter()
            .find(|division| {
                division
                    .standings
                    .iter()
                    .any(|entry| entry.team_id == user_team_id)
            })
            .map(|division| division.tier)
            .unwrap_or(0),
        user_prize_posted: false,
        club_ids: Vec::new(),
    };
    for division in divisions {
        settled.club_ids.extend(division.club_ids());
        let paid = record_and_pay_finished_division(game, division);
        if paid.contains(user_team_id) {
            settled.user_prize_posted = true;
        }
    }
    settled
}

/// The board's prize money note and its verdict on the season, each sent once.
fn send_season_end_messages(
    game: &mut Game,
    summary: &EndOfSeasonSummary,
    last_fixture_date: &str,
    user_team_id: &str,
    settled: &SettledDivisions,
) {
    let (season, user_position) = (summary.season, summary.user_position);
    let next_season = season + 1;
    let pos_suffix = position_suffix(user_position);

    let user_team_name = game
        .teams
        .iter()
        .find(|t| t.id == user_team_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();

    // Each check reads the live ledger rather than a snapshot: the three emits
    // below are interleaved with the checks, so a snapshot would go stale.
    let payout_msg_id = format!("season_payout_{}", season);
    let user_prize_money = division_prize_money(user_position, settled.user_tier);
    if settled.user_prize_posted && !crate::inbox::already_emitted(game, &payout_msg_id) {
        let payout_message = InboxMessage::new(
            payout_msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::Finance)
        .with_priority(MessagePriority::High)
        .with_sender_role("")
        .with_i18n("be.msg.seasonPayout.subject", "be.msg.seasonPayout.body", {
            let mut params = std::collections::HashMap::new();
            params.insert("season".to_string(), season.to_string());
            params.insert("amount".to_string(), user_prize_money.to_string());
            params.insert("position".to_string(), user_position.to_string());
            params
        })
        .with_sender_i18n("be.sender.boardOfDirectors", "be.role.chairman");
        crate::inbox::emit(game, payout_message);
    }

    let msg_id = format!("season_end_{}", season);
    if !crate::inbox::already_emitted(game, &msg_id) {
        let (body_key, mut i18n_params) = if user_position == 1 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.champion", p)
        } else if user_position <= 4 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.topFour", p)
        } else if user_position <= summary.total_teams / 2 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.midTable", p)
        } else {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.lowerHalf", p)
        };
        i18n_params.insert("season".to_string(), season.to_string());

        let msg = InboxMessage::new(
            msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::BoardDirective)
        .with_priority(MessagePriority::High)
        .with_sender_role("")
        .with_i18n("be.msg.seasonReview.subject", body_key, i18n_params)
        .with_sender_i18n("be.sender.boardOfDirectors", "be.role.chairman");
        crate::inbox::emit(game, msg);
    }

    let sched_msg_id = format!("new_season_{}", next_season);
    if !crate::inbox::already_emitted(game, &sched_msg_id) {
        let mut sched_params = std::collections::HashMap::new();
        sched_params.insert("season".to_string(), next_season.to_string());
        let sched_msg = InboxMessage::new(
            sched_msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::LeagueInfo)
        .with_priority(MessagePriority::Normal)
        .with_sender_role("")
        .with_i18n(
            "be.msg.newSeasonSchedule.subject",
            "be.msg.newSeasonSchedule.body",
            sched_params,
        )
        .with_sender_i18n("be.sender.leagueOffice", "be.role.competitionSecretary");
        crate::inbox::emit(game, sched_msg);
    }

    crate::season_context::refresh_game_context(game);
}

pub fn process_end_of_season(game: &mut Game) -> EndOfSeasonSummary {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    // Renew any country whose own next edition is due today before the payout below reads
    // finished divisions. The hook pays and records the divisions it renews, and they are
    // unstarted by the time the payout runs, so no club is crowned or paid twice. A country whose
    // opener is still ahead is left to the regeneration at the end, on that opener.
    crate::turn::country_renewal::renew_due_countries(game, &today);

    // The summary, board review, and manager career must reflect the division
    // the user's club actually contests — not whichever competition happens to
    // be first in the list.
    let user_team_id = game.manager.team_id.clone().unwrap_or_default();
    let league = match user_division(game, &user_team_id) {
        Some(l) => l,
        None => return EndOfSeasonSummary::default(),
    };

    let season = league.season;
    let league_name = league.name.clone();
    // Messages should be dated on the last match day, not on the clock date
    // (which may already be one day ahead due to process_day advancing the clock).
    let last_fixture_date = league
        .fixtures
        .iter()
        .filter(|f| f.counts_for_league_standings() && f.status == FixtureStatus::Completed)
        .map(|f| f.date.as_str())
        .max()
        .unwrap_or(today.as_str())
        .to_string();

    // 1. Compute final standings
    let final_standings = league.sorted_standings();

    // 2. Compute the user's division's awards before resetting stats
    let awards = compute_division_season_awards(game, league);

    // The winners are remembered for the people the memory follows, dated by the last match.
    let division_id = league.id.clone();
    // 3. Build summary
    let user_position = final_standings
        .iter()
        .position(|s| s.team_id == user_team_id)
        .map(|i| i + 1)
        .unwrap_or(0) as u32;
    let user_standing = final_standings
        .iter()
        .find(|s| s.team_id == user_team_id)
        .cloned();

    let mut summary = opening_summary(
        game,
        (season, league_name),
        &final_standings,
        (user_position, user_standing.as_ref()),
        &awards,
    );

    crate::career_memory::observe_awards(game, &awards, season, &division_id, &last_fixture_date);

    // The season as it stands: before the statistics reset and before any new-season transaction.
    crate::season_review::capture(game, &summary, &division_id);

    let settled = settle_finished_divisions(game, &user_team_id);

    // 4b. The boards of the AI clubs reset their wage budgets from a year of income.
    crate::ai_budget_review::review_wage_budgets(game);
    // The budget review has read its year of income; older months are folded now.
    crate::finances::journal::fold_old_posts(game);

    record_player_season(game, season);

    // 5b. Convert retired players to unemployed manager/scout candidates, then
    //     ensure the unemployed pools meet the season-end floor.
    convert_retired_players_to_candidates(game, season);
    crate::manager_retirement::retire_unemployed_managers(game);
    crate::generator::replenish_manager_and_scout_market(game);

    record_manager_season(game, user_standing.as_ref(), user_position, &user_team_id);

    // 6b. Evaluate board objectives and adjust satisfaction
    let obj_delta = crate::board_objectives::evaluate_objectives(game);
    let new_sat = (game.manager.satisfaction as i16 + obj_delta as i16).clamp(0, 100) as u8;
    game.manager.satisfaction = new_sat;
    // Clear objectives for next season (will be regenerated on first process_day)
    game.board_objectives.clear();

    // 6c. Clear old news articles from the previous season
    game.news.clear();

    // 6d. Publish the season awards ceremony article (skipped when no marquee winners)
    if let Some(article) = crate::news::season_awards_article(&awards, season, &last_fixture_date) {
        game.news.push(article);
    }

    // 7. Roll every competition over to the next season, applying domestic
    //    promotion/relegation, and keep the legacy `league` slot in sync.
    //    Each competition computes its own next-season start from its stored
    //    season_start_month; `rollover_anchor` is just the global trigger point.
    let next_season = season + 1;
    let rollover_anchor = game.clock.current_date + Duration::days(28);
    let user_division_before =
        user_division(game, &user_team_id).map(|division| (division.id.clone(), division.priority));
    regenerate_competitions_for_new_season(game, next_season, rollover_anchor);
    // 7b. The boards of promoted and relegated AI clubs re-base their wage budgets.
    crate::division_move::rebase_wage_budgets(game);
    // 7c. Every club of the divisions settled above takes its new transfer envelope, read against
    //     the division it now plays in.
    crate::transfer_envelope::renew_envelopes(game, &settled.club_ids);
    let division_change = division_change_of(game, user_division_before.as_ref(), &user_team_id);
    notify_user_division_change(game, division_change.as_ref(), &last_fixture_date);

    describe_the_renewed_world(&mut summary, game, division_change.as_ref(), &user_team_id);
    crate::season_review::seal(game, &summary);

    let preview_date = game.clock.current_date.to_rfc3339();
    let team_names: Vec<String> = game.teams.iter().map(|team| team.name.clone()).collect();
    game.news.push(crate::news::season_preview_article(
        &team_names,
        &preview_date,
    ));

    send_season_end_messages(game, &summary, &last_fixture_date, &user_team_id, &settled);

    summary
}

/// Roll a finished season over: the one sequence behind the player's "advance
/// to next season" button and behind the season harness.
///
/// Refuses, touching nothing, unless [`is_season_complete`]. Then the rollover
/// proper, then the firing check. The order matters:
/// [`process_end_of_season`] re-evaluates the board's objectives and can drop
/// the manager's satisfaction, so a sacking it causes has to be decided here
/// rather than left for the next day's turn.
///
/// Whether the manager lost the job is readable from `game.manager.team_id`
/// afterwards; the summary describes the season that just ended either way.
pub fn advance_to_next_season(game: &mut Game) -> Result<EndOfSeasonSummary, String> {
    if !is_season_complete(game) {
        return Err("be.error.seasonNotComplete".to_string());
    }

    let summary = process_end_of_season(game);
    crate::firing::check_manager_firing(game);
    crate::squad_floor::warn_user_after_rollover(game);
    crate::inbox_archive::archive_old_mail(game);
    Ok(summary)
}

// ---------------------------------------------------------------------------
// Retiree conversion
// ---------------------------------------------------------------------------

/// For every player archived this season with at least one career entry:
/// * Creates an unemployed manager candidate with deterministic ID `mgr_retired_{player_id}`.
/// * Creates an unattached scout with deterministic ID `staff_retired_scout_{player_id}`.
///
/// Both checks are idempotent — if the ID already exists the entry is not duplicated.
fn convert_retired_players_to_candidates(game: &mut Game, season: u32) {
    // Snapshot eligible players (avoid holding borrows across mutations).
    struct RetiredSnapshot {
        player_id: String,
        first_name: String,
        last_name: String,
        date_of_birth: String,
        nationality: String,
        ovr: u8,
        career_len: usize,
        vision: u8,
        decisions: u8,
        positioning: u8,
        teamwork: u8,
        leadership: u8,
    }

    let retirees: Vec<RetiredSnapshot> = game
        .retired_players
        .iter()
        .filter(|p| p.retired_season == season && !p.career.is_empty())
        .map(|p| {
            let mut name_parts = p.full_name.splitn(2, ' ');
            let first_name = name_parts.next().unwrap_or(&p.full_name).to_string();
            let last_name = name_parts.next().unwrap_or("").to_string();
            RetiredSnapshot {
                player_id: p.id.clone(),
                first_name,
                last_name,
                date_of_birth: p.date_of_birth.clone(),
                nationality: p.nationality.clone(),
                ovr: p.ovr,
                career_len: p.career.len(),
                vision: p.attributes.vision,
                decisions: p.attributes.decisions,
                positioning: p.attributes.positioning,
                teamwork: p.attributes.teamwork,
                leadership: p.attributes.leadership,
            }
        })
        .collect();

    if retirees.is_empty() {
        return;
    }

    // The archive counts: a retired manager must not be converted afresh every season.
    let existing_mgr_ids: std::collections::HashSet<String> = game
        .managers
        .iter()
        .chain(&game.retired_managers)
        .map(|m| m.id.clone())
        .collect();
    let existing_staff_ids: std::collections::HashSet<String> =
        game.staff.iter().map(|s| s.id.clone()).collect();

    let mut new_managers: Vec<Manager> = Vec::new();
    let mut new_scouts: Vec<Staff> = Vec::new();

    for r in &retirees {
        // Manager candidate
        let mgr_id = format!("mgr_retired_{}", r.player_id);
        if !existing_mgr_ids.contains(&mgr_id) {
            let reputation = (200u32)
                .saturating_add((r.ovr as u32) * 6)
                .saturating_add(r.career_len as u32 * 30)
                .clamp(200, 900);

            let mut mgr = Manager::new(
                mgr_id,
                r.first_name.clone(),
                r.last_name.clone(),
                r.date_of_birth.clone(),
                r.nationality.clone(),
            );
            mgr.reputation = reputation;
            mgr.satisfaction = 50;
            mgr.fan_approval = 50;
            // team_id stays None (unemployed)
            new_managers.push(mgr);
        }

        // Scout candidate
        let scout_id = format!("staff_retired_scout_{}", r.player_id);
        if !existing_staff_ids.contains(&scout_id) {
            let judging_ability = ((r.vision as u16 + r.decisions as u16) / 2).min(100) as u8;
            let judging_potential = ((r.positioning as u16 + r.teamwork as u16) / 2).min(100) as u8;
            let coaching = (r.leadership / 2).max(10);

            let mut scout = Staff::new(
                scout_id,
                r.first_name.clone(),
                r.last_name.clone(),
                r.date_of_birth.clone(),
                StaffRole::Scout,
                StaffAttributes {
                    coaching,
                    judging_ability,
                    judging_potential,
                    physiotherapy: 10,
                },
            );
            scout.nationality = r.nationality.clone();
            // team_id stays None (unattached market candidate)
            new_scouts.push(scout);
        }
    }

    game.managers.extend(new_managers);
    game.staff.extend(new_scouts);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::TimeZone;
    use domain::league::FixtureCompetition;

    fn at(year: i32, month: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(year, month, day, 12, 0, 0).unwrap()
    }

    fn calendar_game(now: DateTime<Utc>) -> Game {
        let manager = Manager::new(
            "mgr".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        Game::new(GameClock::new(now), manager, vec![], vec![], vec![], vec![])
    }

    fn add_division(game: &mut Game, id: &str, region: &str, start: DateTime<Utc>) {
        let teams: Vec<String> = (0..8).map(|i| format!("{id}-{i}")).collect();
        let mut division = crate::schedule::generate_league(id, start.year() as u32, &teams, start);
        division.id = id.into();
        division.region_id = Some(region.into());
        division.scope = CompetitionScope::Domestic;
        division.season_start_month = start.month() as u8;
        division.season_start_day = start.day() as u8;
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        for fixture in &mut division.fixtures {
            fixture.competition_id = id.into();
            if fixture.date < today {
                fixture.status = FixtureStatus::Completed;
                fixture.result = Some(domain::league::MatchResult {
                    home_goals: 1,
                    away_goals: 0,
                    ..Default::default()
                });
            }
        }
        game.competitions.push(division);
    }

    fn initialize_rollover_calendar(game: &mut Game) {
        let now = game.clock.current_date;
        let retained = game
            .competitions
            .iter()
            .filter(|competition| !is_regenerated_at_rollover(competition))
            .map(|competition| competition.id.clone())
            .collect();
        manage_international_calendar(
            game,
            now + Duration::days(28),
            now + Duration::days(2),
            false,
            None,
            &retained,
        );
    }

    fn assert_no_past_scheduled_fixtures(game: &Game) {
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        assert!(
            game.competitions
                .iter()
                .flat_map(|c| &c.fixtures)
                .all(|f| { f.status != FixtureStatus::Scheduled || f.date >= today }),
            "no Scheduled fixture may predate the clock"
        );
    }

    fn retained_division_receives_no_friendlies(
        id: &str,
        now: DateTime<Utc>,
        start: DateTime<Utc>,
    ) {
        let mut game = calendar_game(now);
        add_division(&mut game, id, "south-america", start);
        assert!(season_has_started(&game.competitions[0]));
        assert!(
            game.competitions[0]
                .fixtures
                .iter()
                .any(|f| f.status == FixtureStatus::Scheduled)
        );
        let count = game.competitions[0].fixtures.len();

        initialize_rollover_calendar(&mut game);

        assert_no_past_scheduled_fixtures(&game);
        assert_eq!(
            game.competitions[0].fixtures.len(),
            count,
            "{id} retains its schedule"
        );
        assert!(
            game.competitions[0]
                .fixtures
                .iter()
                .all(|f| { f.competition != FixtureCompetition::Friendly }),
            "a retained {id} receives no preseason friendlies"
        );
    }

    fn regenerated_division_receives_future_friendlies(
        id: &str,
        region: &str,
        now: DateTime<Utc>,
        next_start: DateTime<Utc>,
        expected: usize,
    ) {
        let mut game = calendar_game(now);
        add_division(
            &mut game,
            id,
            region,
            next_start.with_year(next_start.year() - 1).unwrap(),
        );
        assert!(
            game.competitions[0]
                .fixtures
                .iter()
                .all(|f| f.status == FixtureStatus::Completed)
        );
        crate::schedule::regenerate_league_for_season(
            &mut game.competitions[0],
            next_start.year() as u32,
            next_start,
        );
        assert_eq!(game.competitions[0].season, next_start.year() as u32);
        assert!(
            game.competitions[0]
                .standings
                .iter()
                .all(|row| row.played == 0)
        );

        initialize_rollover_calendar(&mut game);

        assert_no_past_scheduled_fixtures(&game);
        assert_eq!(
            game.competitions[0]
                .fixtures
                .iter()
                .filter(|f| { f.competition == FixtureCompetition::Friendly })
                .count(),
            expected,
            "{id} keeps all remaining preseason slots"
        );
    }

    /// Given a division kept through the rollover because its season has not ended, with a match
    /// the player has already seen dated on the coming season's first international window,
    /// When the rollover settles the calendar,
    /// Then the match moves off the window, is recorded as postponed from the date the player saw,
    ///      and the user, whose club plays in it, is told.
    #[test]
    fn a_retained_divisions_match_moved_at_rollover_is_marked_postponed_and_announced() {
        let mut game = calendar_game(at(2035, 6, 20));
        add_division(&mut game, "ar-d1-apertura", "south-america", at(2035, 4, 1));
        let last = game.competitions[0]
            .fixtures
            .iter()
            .rposition(|f| f.status == FixtureStatus::Scheduled)
            .expect("the division still has matches to play");
        game.competitions[0].fixtures[last].date = "2035-09-09".to_string();
        let seen_id = game.competitions[0].fixtures[last].id.clone();
        let user_club = game.competitions[0].fixtures[last].home_team_id.clone();
        game.manager.hire(user_club);

        // Through the production path, so the derivation of the retained set is the one the
        // game runs: the division is kept (its season has not ended), not regenerated.
        regenerate_competitions_for_new_season(&mut game, 2036, at(2035, 7, 18));

        let moved = game.competitions[0]
            .fixtures
            .iter()
            .find(|f| f.id == seen_id)
            .expect("the match is kept");
        assert_ne!(moved.date, "2035-09-09");
        let postponement = moved
            .postponement
            .as_ref()
            .expect("a moved match is marked");
        assert_eq!(postponement.original_date, "2035-09-09");
        assert_eq!(
            postponement.reason,
            domain::league::RescheduleReason::InternationalWindow
        );
        assert_eq!(
            game.messages
                .iter()
                .filter(|m| m.subject_key.as_deref() == Some("be.msg.matchesMoved.subject"))
                .count(),
            1
        );
    }

    /// Given a World Cup year, where the rollover returns before the windows and friendlies, and
    /// two regenerated competitions whose dates clash for one club,
    /// When the rollover builds the international calendar,
    /// Then the clash is still settled and no friendly is added.
    #[test]
    fn the_world_cup_year_branch_still_settles_club_clashes() {
        let mut game = calendar_game(at(2035, 6, 20));
        let first_division_club = "ar-d1-apertura-0".to_string();
        add_division(&mut game, "ar-d1-apertura", "south-america", at(2035, 9, 1));
        let league_day = game.competitions[0].fixtures[0].date.clone();
        let mut cup = League::new("cup".into(), "Cup".into(), 2035, &[]);
        cup.id = "cup".into();
        cup.rules.format = CompetitionFormat::Knockout;
        cup.fixtures.push(domain::league::Fixture {
            id: "tie".into(),
            competition_id: "cup".into(),
            date: league_day.clone(),
            home_team_id: first_division_club,
            away_team_id: "outsider".into(),
            competition: FixtureCompetition::Cup,
            ..Default::default()
        });
        game.competitions.push(cup);
        // An existing tournament, so the branch has nothing to schedule.
        let mut world_cup = League::new("world-cup".into(), "World Cup".into(), 2035, &[]);
        world_cup.id = "world-cup".into();
        world_cup.kind = CompetitionType::InternationalNation;
        world_cup.scope = CompetitionScope::International;
        game.competitions.push(world_cup);

        manage_international_calendar(
            &mut game,
            at(2035, 7, 18),
            at(2035, 6, 22),
            true,
            None,
            &Default::default(),
        );

        let tie = game.competitions[1].fixtures[0].date.clone();
        assert!(
            game.competitions[0]
                .fixtures
                .iter()
                .filter(|f| {
                    f.home_team_id == "ar-d1-apertura-0" || f.away_team_id == "ar-d1-apertura-0"
                })
                .all(|f| {
                    let apart = (chrono::NaiveDate::parse_from_str(&f.date, "%Y-%m-%d").unwrap()
                        - chrono::NaiveDate::parse_from_str(&tie, "%Y-%m-%d").unwrap())
                    .num_days()
                    .abs();
                    apart >= crate::calendar_booking::MIN_GAP_DAYS
                }),
            "the league and the cup tie of one club are inside the rest window"
        );
        assert!(
            game.competitions
                .iter()
                .flat_map(|c| &c.fixtures)
                .all(|f| f.competition != FixtureCompetition::Friendly)
        );
    }

    /// Given a cup whose final was postponed past the rollover, so its edition is not finished,
    /// When the rollover regenerates the competitions,
    /// Then the edition is kept with its unplayed final: it is played or moved by the sweep, never
    ///      dropped.
    #[test]
    fn an_unplayed_cup_edition_is_not_dropped_at_rollover() {
        let mut game = calendar_game(at(2033, 7, 1));
        let mut cup = crate::competition_test_support::cup(8);
        let final_round = cup.knockout_rounds.last_mut().expect("a cup has a final");
        final_round.completed = false;
        let final_id = final_round.fixture_ids[0].clone();
        let unplayed = cup
            .fixtures
            .iter_mut()
            .find(|fixture| fixture.id == final_id)
            .expect("the final is a fixture");
        unplayed.status = FixtureStatus::Scheduled;
        unplayed.result = None;
        let season = cup.season;
        game.competitions.push(cup);

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2033, 7, 1));

        let kept = &game.competitions[0];
        assert_eq!(kept.season, season, "the edition was not replaced");
        assert!(
            kept.fixtures
                .iter()
                .any(|fixture| fixture.id == final_id && fixture.status == FixtureStatus::Scheduled),
            "the postponed final is still to be played"
        );
    }

    /// Given a cup whose edition is finished, When the rollover regenerates, Then it starts the next
    /// edition: the guard above must not keep a finished cup.
    #[test]
    fn a_finished_cup_is_regenerated_at_rollover() {
        let mut game = calendar_game(at(2033, 7, 1));
        let cup = crate::competition_test_support::cup(8);
        let season = cup.season;
        game.competitions.push(cup);

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2033, 7, 1));

        let renewed = &game.competitions[0];
        assert!(renewed.season > season, "a new edition");
        assert!(!renewed.fixtures.is_empty(), "with its ties scheduled");
        assert!(
            renewed
                .fixtures
                .iter()
                .all(|fixture| fixture.status == FixtureStatus::Scheduled)
        );
    }

    /// Given a club that moves division at a rollover whose renewed edition carries a different
    /// season label than "last season plus one" (a delayed edition renews to the calendar year),
    /// When the board writes to the user,
    /// Then the message names the renewed edition, in its id and in its text.
    #[test]
    fn the_division_change_message_uses_the_renewed_edition() {
        let mut game = calendar_game(at(2035, 7, 1));
        add_division(&mut game, "eng-d2", "europe", at(2035, 8, 1));
        game.competitions[0].priority = 1;
        game.competitions[0].season = 2036;
        game.manager.hire("eng-d2-0".to_string());

        let change = division_change_of(&game, Some(&("eng-d3".to_string(), 2)), "eng-d2-0");
        notify_user_division_change(&mut game, change.as_ref(), "2035-07-01");

        let message = game
            .messages
            .iter()
            .find(|message| message.id.starts_with("promotion_"))
            .expect("a promotion to a higher-ranked division is announced");
        assert_eq!(message.id, "promotion_2036");
        assert_eq!(message.i18n_params["season"], "2036");
    }

    /// Given the user's league whose last round is played but one match, postponed past it, is not,
    /// When the season-over check is made, Then the season is not over; once that match is played,
    /// it is. "Season over" means every fixture is played, wherever the calendar put the last one.
    #[test]
    fn season_over_means_all_fixtures_played() {
        let mut game = calendar_game(at(2035, 7, 1));
        add_division(&mut game, "eng-d1", "europe", at(2034, 8, 1));
        game.manager.hire("eng-d1-0".to_string());
        for fixture in &mut game.competitions[0].fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(domain::league::MatchResult::default());
        }
        let postponed = game.competitions[0].fixtures.len() - 1;
        game.competitions[0].fixtures[postponed].status = FixtureStatus::Scheduled;
        game.competitions[0].fixtures[postponed].result = None;
        game.competitions[0].fixtures[postponed].date = "2035-09-20".to_string();
        game.sync_legacy_league();
        assert!(
            !is_season_complete(&game),
            "one match is still to be played"
        );

        game.competitions[0].fixtures[postponed].status = FixtureStatus::Completed;
        game.competitions[0].fixtures[postponed].result =
            Some(domain::league::MatchResult::default());
        game.sync_legacy_league();
        assert!(is_season_complete(&game), "every fixture is played");
    }

    /// Given the user's league is over and its national cup has already been renewed for next
    /// season, When the season-over check is made, Then the unplayed next bracket does not hold the
    /// rollover back: it belongs to the season after the one being settled.
    #[test]
    fn a_cup_already_renewed_for_next_season_does_not_hold_the_rollover() {
        let mut game = calendar_game(at(2035, 7, 1));
        add_division(&mut game, "eng-d1", "europe", at(2034, 8, 1));
        game.competitions[0].country_id = Some("ENG".to_string());
        game.manager.hire("eng-d1-0".to_string());
        let mut cup = League::new(
            "eng-cup".to_string(),
            "English Cup".to_string(),
            2036,
            &["eng-d1-0".to_string(), "eng-d1-1".to_string()],
        );
        cup.kind = CompetitionType::Cup;
        cup.scope = CompetitionScope::Domestic;
        cup.country_id = Some("ENG".to_string());
        cup.rules.format = CompetitionFormat::Knockout;
        // Authored, the way a data-defined cup is: only authored cups wait for their final, so
        // only this one exercises the season the rollover is settling.
        cup.rules.cup.feeder_ids = vec!["eng-d1".to_string()];
        cup.fixtures.push(domain::league::Fixture {
            date: "2036-08-01".to_string(),
            competition: domain::league::FixtureCompetition::Cup,
            status: FixtureStatus::Scheduled,
            ..Default::default()
        });
        game.competitions.push(cup);
        game.sync_legacy_league();

        assert!(
            is_season_complete(&game),
            "the cup's next edition is not this season's unfinished business"
        );
    }

    /// Given the user's league is over while another country's league that runs the same calendar
    /// year (its season starts the same month) still has rounds to play,
    /// When the season-over check is made,
    /// Then the season is not over until that league has finished too; a league that starts on the
    ///      other side of the year does not hold the rollover back.
    #[test]
    fn a_league_running_the_same_year_holds_the_rollover_back() {
        let mut game = calendar_game(at(2035, 10, 15));
        add_division(&mut game, "fr-d1", "europe", at(2035, 8, 1));
        add_division(&mut game, "en-d1", "europe", at(2035, 8, 15));
        add_division(&mut game, "br-d1", "south-america", at(2035, 1, 20));
        for (id, country) in [("fr-d1", "FR"), ("en-d1", "EN"), ("br-d1", "BR")] {
            let league = game.competitions.iter_mut().find(|c| c.id == id).unwrap();
            league.country_id = Some(country.to_string());
        }
        game.manager.hire("fr-d1-0".to_string());
        let user = game
            .competitions
            .iter_mut()
            .find(|c| c.id == "fr-d1")
            .unwrap();
        for fixture in &mut user.fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(domain::league::MatchResult::default());
        }
        game.sync_legacy_league();

        assert!(
            !is_season_complete(&game),
            "the English league is mid-season and runs the same year"
        );

        let english = game
            .competitions
            .iter_mut()
            .find(|c| c.id == "en-d1")
            .unwrap();
        for fixture in &mut english.fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(domain::league::MatchResult::default());
        }
        game.sync_legacy_league();
        assert!(
            is_season_complete(&game),
            "the Brazilian league started in January and never held the rollover back"
        );
    }

    /// Given a cup the completion hook has already renewed, When the rollover regenerates the
    /// competitions, Then the cup is not renewed a second time and its finished edition is archived
    /// once: renewal changes the state both the hook and the rollover test.
    #[test]
    fn a_cup_renewed_by_the_hook_is_not_renewed_again_at_the_rollover() {
        let mut game = calendar_game(at(2034, 7, 1));
        let mut finished = crate::competition_test_support::cup(8);
        finished.season = 2033;
        finished.season_start_month = 7;
        finished.season_start_day = 20;
        let season = finished.season;
        game.competitions.push(finished);

        assert_eq!(
            crate::turn::cup_renewal::renew_finished_cups(&mut game, "2034-07-01"),
            1
        );
        let renewed = serde_json::to_string(&game.competitions[0]).unwrap();

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2034, 7, 1));

        assert_eq!(
            serde_json::to_string(&game.competitions[0]).unwrap(),
            renewed
        );
        assert_eq!(game.edition_archive.len(), 1);
    }

    /// Given a cup kept at the rollover because its final was postponed past it, When the final is
    /// played, Then the day's hook renews the cup without waiting for the next rollover.
    #[test]
    fn a_cup_that_finishes_after_the_rollover_is_renewed_without_waiting() {
        let mut game = calendar_game(at(2034, 7, 1));
        let mut cup = crate::competition_test_support::cup(8);
        cup.season = 2033;
        cup.season_start_month = 7;
        cup.season_start_day = 20;
        let season = cup.season;
        let final_round = cup.knockout_rounds.last_mut().expect("a final");
        final_round.completed = false;
        let final_id = final_round.fixture_ids[0].clone();
        let final_tie = cup
            .fixtures
            .iter_mut()
            .find(|fixture| fixture.id == final_id)
            .unwrap();
        let played = final_tie.result.take();
        final_tie.status = FixtureStatus::Scheduled;
        game.competitions.push(cup);
        regenerate_competitions_for_new_season(&mut game, season + 1, at(2034, 7, 1));
        assert_eq!(game.competitions[0].season, season, "kept at the rollover");

        // The postponed final is played.
        let cup = &mut game.competitions[0];
        if let Some(fixture) = cup
            .fixtures
            .iter_mut()
            .find(|fixture| fixture.id == final_id)
        {
            fixture.status = FixtureStatus::Completed;
            fixture.result = played;
        }
        crate::schedule::advance_knockout_competition_round(cup);
        assert_eq!(
            crate::turn::cup_renewal::renew_finished_cups(&mut game, "2034-07-02"),
            1
        );

        assert!(game.competitions[0].season > season, "renewed at once");
        assert_eq!(game.edition_archive.len(), 1);
    }

    /// Given a domestic cup the hook has renewed before the rollover, in a country whose league is
    /// still on the finished season,
    /// When the continental field is worked out at the rollover,
    /// Then the cup's winner qualifies: the archived edition holds it.
    #[test]
    fn a_cup_renewed_by_the_hook_still_qualifies_its_winner_at_the_rollover() {
        let mut game = calendar_game(at(2034, 7, 1));
        let mut cup = crate::competition_test_support::cup(8);
        cup.season = 2033;
        cup.season_start_month = 7;
        cup.season_start_day = 20;
        cup.kind = CompetitionType::Cup;
        cup.scope = CompetitionScope::Domestic;
        cup.country_id = Some("ES".to_string());
        cup.region_id = Some("europe".to_string());
        let winner = crate::world_cup::world_cup_champion(&cup).expect("a finished cup");
        let mut league = crate::competition_test_support::table(4, 2);
        league.season = 2033;
        league.kind = CompetitionType::League;
        league.scope = CompetitionScope::Domestic;
        league.country_id = Some("ES".to_string());
        league.region_id = Some("europe".to_string());
        let mut continental = League::new("europe-cup".into(), "Europe".into(), 2033, &[]);
        continental.kind = CompetitionType::ContinentalClub;
        continental.scope = CompetitionScope::Continental;
        continental.required_region_ids = vec!["europe".to_string()];
        game.competitions = vec![league, cup, continental];

        assert_eq!(
            crate::turn::cup_renewal::renew_finished_cups(&mut game, "2034-07-01"),
            1
        );
        let europe = game
            .competitions
            .iter()
            .find(|c| c.id == "europe-cup")
            .unwrap();
        let field = continental_qualified_entrants(&game, europe);

        assert!(
            field.contains(&winner),
            "{winner} is missing from {field:?}"
        );
    }

    /// Given a cup with no fixtures yet, entrants listed (a cup seeded for the coming season),
    /// When the rollover regenerates the competitions,
    /// Then it is drawn: an empty cup counts as finished, so it receives its edition.
    #[test]
    fn an_empty_cup_is_drawn_at_the_rollover() {
        let mut game = calendar_game(at(2033, 7, 1));
        let mut cup = crate::competition_test_support::cup(8);
        cup.fixtures.clear();
        cup.knockout_rounds.clear();
        cup.standings.clear();
        let season = cup.season;
        game.competitions.push(cup);

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2033, 7, 1));

        let drawn = &game.competitions[0];
        assert!(!drawn.fixtures.is_empty(), "the empty cup was drawn");
        assert!(drawn.season > season);
    }

    #[test]
    fn preseason_rollover_retains_midseason_apertura() {
        retained_division_receives_no_friendlies("ar-d1-apertura", at(2035, 4, 18), at(2035, 2, 1));
    }

    #[test]
    fn preseason_rollover_regenerates_future_european_division() {
        regenerated_division_receives_future_friendlies(
            "eng-d1",
            "europe",
            at(2035, 4, 18),
            at(2035, 8, 1),
            16,
        );
    }

    #[test]
    fn preseason_rollover_retains_midseason_clausura() {
        retained_division_receives_no_friendlies("ar-d1-clausura", at(2035, 9, 18), at(2035, 7, 1));
    }

    /// Given a finished edition and the user's rollover, when competitions regenerate, then the
    /// finished edition is frozen with its pre-reset table before the live competition restarts.
    #[test]
    fn rollover_freezes_the_finished_edition_before_regenerating_it() {
        let mut game = calendar_game(at(2033, 7, 1));
        let mut finished = crate::competition_test_support::table(4, 2);
        finished.calendar = Some(domain::competition_calendar::CalendarMetadata {
            league_legs: Some(2),
            ..Default::default()
        });
        let final_table = serde_json::to_value(finished.sorted_standings()).unwrap();
        let (id, season) = (finished.id.clone(), finished.season);
        game.competitions.push(finished);

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2033, 7, 1));

        let [record] = game.edition_archive.as_slice() else {
            panic!("expected one archived edition");
        };
        assert!(record.is_edition_of(&id, season));
        assert_eq!(
            serde_json::to_value(&record.standings).unwrap(),
            final_table
        );
    }

    /// Given a finished division regenerated at the rollover whose new first round falls on the
    /// coming season's first international window,
    /// When the rollover settles the calendar,
    /// Then the round moves off the window and nothing is recorded as postponed: its dates were
    ///      never shown to the player, and the user is told nothing.
    #[test]
    fn a_regenerated_divisions_moves_at_rollover_record_no_postponement() {
        let mut game = calendar_game(at(2035, 6, 20));
        add_division(&mut game, "eng-d1", "europe", at(2034, 9, 9));
        for fixture in &mut game.competitions[0].fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(domain::league::MatchResult::default());
        }
        let season = game.competitions[0].season;
        let user_club = game.competitions[0].participant_ids[0].clone();
        game.manager.hire(user_club);

        regenerate_competitions_for_new_season(&mut game, season + 1, at(2035, 7, 18));

        let division = &game.competitions[0];
        assert!(
            division
                .fixtures
                .iter()
                .any(|f| f.status == FixtureStatus::Scheduled)
        );
        assert!(division.fixtures.iter().all(|f| f.date != "2035-09-09"));
        assert!(division.fixtures.iter().all(|f| f.postponement.is_none()));
        assert!(
            game.messages
                .iter()
                .all(|m| m.subject_key.as_deref() != Some("be.msg.matchesMoved.subject"))
        );
    }

    #[test]
    fn preseason_rollover_regenerates_next_season_clausura() {
        regenerated_division_receives_future_friendlies(
            "ar-d1-clausura",
            "south-america",
            at(2035, 6, 18),
            at(2035, 7, 1),
            4,
        );
    }
}
