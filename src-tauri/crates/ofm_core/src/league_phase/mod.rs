//! UEFA-style league phase followed by two-legged knockout rounds.
//!
//! One competition container ([`domain::league::League`]) carries it; this module owns what
//! decides an outcome. See the audit document for the regulation each part implements.
//!
//! * [`draw`]: the constrained draw (pots, opponents per pot, associations), seeded and verified.
//! * [`matchdays`]: the draw on matchdays, with exact home/away balance and a tidy sequence.
//! * [`calendar`] and [`profiles`]: dated, versioned templates and the 2026/27 profiles.
//! * [`table`]: the Article 18 ranking, rebuilt from the fixtures.
//! * [`bracket`]: the knockout paths. [`flow`]: the stage machine that moves an edition along.

pub(crate) mod announce;
pub(crate) mod bracket;
pub(crate) mod calendar;
pub mod coefficient;
pub mod draw;
pub(crate) mod exclusivity;
pub(crate) mod flow;
pub mod matchdays;
pub(crate) mod pots;
pub(crate) mod prize;
pub mod profiles;
pub(crate) mod rollover;
pub(crate) mod table;
pub(crate) mod verify;

use chrono::{DateTime, Datelike, Utc};
use domain::league::{CompetitionFormat, Fixture, FixtureStatus, League};
use domain::league_phase::{CompetitionStage, LeaguePhaseRow, LeaguePhaseRules, LeaguePhaseState};
use std::collections::BTreeMap;

pub use flow::{KnockoutLeg, is_neutral_venue, knockout_leg, settle};

/// The clubs of one edition, as the world supplies them.
#[derive(Debug, Clone, Default)]
pub struct Field {
    /// Strongest first. The pots are chunks of this order, so it is where the coefficient
    /// ranking enters: the world, not this module, decides who is seeded where.
    pub seeding: Vec<String>,
    /// Association of each club, by explicit identity.
    pub associations: BTreeMap<String, String>,
    /// Club coefficients when the world has them; empty otherwise (never invented).
    pub coefficients: BTreeMap<String, u32>,
    /// Mixed into the draw, so two careers from one world draw differently.
    pub salt: u64,
}

/// Why an edition could not be built, as a stable translation key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError {
    pub key: String,
}

fn fail(league: &mut League, key: &str, attempts: u32) -> BuildError {
    league.fixtures.clear();
    league.knockout_rounds.clear();
    let state = league
        .league_phase
        .get_or_insert_with(LeaguePhaseState::default);
    state.stage = CompetitionStage::Created;
    state.draw_error = Some(key.to_string());
    // Counted so the next try (the daily renewal retries a refused draw) draws from another stream.
    state.draw_attempts = attempts.saturating_add(1);
    BuildError {
        key: key.to_string(),
    }
}

/// Builds (or rebuilds) an edition in place: draw, matchdays, dates, fixtures, empty table.
/// Anything the competition held from a previous edition (fixtures, rounds, ties, results) is
/// replaced. On failure the competition holds no fixtures, is in stage `Created` and says why in
/// `draw_error`: a failed draw is never a calendar.
pub fn regenerate_for_season(
    league: &mut League,
    field: &Field,
    season: u32,
    start: DateTime<Utc>,
) -> Result<(), BuildError> {
    // Read before the edition is cleared: an edition that was never played and is being replaced by
    // a later season's is recorded as missed, and every earlier record is carried forward.
    let missed = missed_editions_after(league, season);
    let built = build_edition(league, field, season, start);
    if !missed.is_empty()
        && let Some(state) = league.league_phase.as_mut()
    {
        state.missed_editions = missed;
    }
    built
}

/// The editions this competition has never played: those already recorded, plus the one being
/// replaced when it was refused (or never drawn) and a later season now takes its place. A retry
/// of the same season is not a miss: that edition is still awaiting its opener.
fn missed_editions_after(league: &League, season: u32) -> Vec<domain::league_phase::MissedEdition> {
    let Some(state) = league.league_phase.as_ref() else {
        return Vec::new();
    };
    let mut missed = state.missed_editions.clone();
    let never_played = league.fixtures.is_empty() && state.stage == CompetitionStage::Created;
    if never_played && league.season < season {
        log::error!(
            "[league-phase] {} season {} was never played ({}); season {season} replaces it",
            league.id,
            league.season,
            state.draw_error.as_deref().unwrap_or("never drawn")
        );
        missed.push(domain::league_phase::MissedEdition {
            season: league.season,
            reason: state
                .draw_error
                .clone()
                .unwrap_or_else(|| "none".to_string()),
            draw_attempts: state.draw_attempts,
        });
    }
    missed
}

fn build_edition(
    league: &mut League,
    field: &Field,
    season: u32,
    start: DateTime<Utc>,
) -> Result<(), BuildError> {
    league.season = season;
    // Read before the edition is cleared: how many times this one has already been refused.
    let attempts = league
        .league_phase
        .as_ref()
        .filter(|state| state.draw_error.is_some())
        .map_or(0, |state| state.draw_attempts);
    crate::calendar_identity::record_regenerated_calendar(league, start);
    league.standings.clear();
    league.groups.clear();
    league.fixtures.clear();
    league.knockout_rounds.clear();
    league.league_phase = None;

    let Some(rules) = league.rules.league_phase.clone() else {
        return Err(fail(league, "be.error.leaguePhase.rulesMissing", attempts));
    };
    if let Err(key) = rules.validate() {
        return Err(fail(league, key, attempts));
    }
    if field.seeding.len() != rules.field_size() {
        return Err(fail(
            league,
            "be.error.leaguePhase.draw.fieldShape",
            attempts,
        ));
    }
    // Rounds follow each other as the regulations date them, a rest window apart at least; the
    // generic cup gap (two weeks) would push every round past its published window.
    league.rules.knockout_round_gap_days = crate::calendar_booking::MIN_GAP_DAYS as u32;
    // The pots are the ranking, unless the ranking leaves no possible draw: then the smallest
    // trade across a pot boundary (recorded, never silent) makes one possible.
    let (mut seeding, mut pot_adjustments) =
        pots::relax(&field.seeding, &field.associations, &rules);
    let tag = format!("league-phase/draw/{}/{season}", league.id);
    let (pots, graph) = match draw_relieving_crowded_pots(
        &mut seeding,
        &mut pot_adjustments,
        field,
        &rules,
        (&tag, attempts),
    ) {
        Ok(drawn) => drawn,
        Err(error) => {
            league.participant_ids = seeding.clone();
            return Err(fail(league, error.key(), attempts));
        }
    };
    league.participant_ids = seeding.clone();
    let plan = match matchdays::schedule(
        &graph,
        seeding.len(),
        rules.matches_per_club(),
        field.salt,
        &tag,
    ) {
        Ok(plan) => plan,
        Err(_) => {
            return Err(fail(
                league,
                "be.error.leaguePhase.schedule.noColouring",
                attempts,
            ));
        }
    };
    let calendar_year = start.year();
    let dates =
        match calendar::edition_dates(&rules.calendar, calendar_year, rules.matches_per_club()) {
            Ok(dates) => dates,
            Err(error) => return Err(fail(league, error.key(), attempts)),
        };
    league.fixtures = league_fixtures(league, &plan, &seeding, &dates, season);
    league.league_phase = Some(LeaguePhaseState {
        stage: CompetitionStage::LeaguePhaseScheduled,
        calendar_year,
        draw_seed: field.salt,
        seeding: seeding.clone(),
        pots,
        pot_adjustments,
        associations: field.associations.clone(),
        coefficients: field.coefficients.clone(),
        table: initial_table(&seeding, &field.coefficients),
        ..Default::default()
    });
    Ok(())
}

/// The draw is tried on the pots as ranked (or as `relax` traded them). When the search is exhausted
/// though the pots pass the counts, the most crowded pot sheds a club (recorded in `adjustments`, and
/// `seeding` follows) and the draw is tried again, a few times at most: a competition is not lost to a
/// pot with four clubs of one association (an FM24 Champions League of a whole season was).
fn draw_relieving_crowded_pots(
    seeding: &mut Vec<String>,
    adjustments: &mut Vec<domain::league_phase::PotAdjustment>,
    field: &Field,
    rules: &domain::league_phase::LeaguePhaseRules,
    (tag, attempt): (&str, u32),
) -> Result<(Vec<Vec<String>>, draw::LeagueGraph), draw::DrawError> {
    let mut escalations = 0;
    loop {
        let pots: Vec<Vec<String>> = seeding
            .chunks(rules.pot_size())
            .map(<[String]>::to_vec)
            .collect();
        match draw::draw(&draw::DrawInput {
            pots: &pots,
            associations: &field.associations,
            rules,
            seed: field.salt,
            tag,
            attempt,
        }) {
            Ok(graph) => return Ok((pots, graph)),
            Err(error) => {
                let exhausted = matches!(error, draw::DrawError::SearchExhausted { .. });
                let trade = (exhausted && escalations < pots::MAX_ESCALATING_TRADES)
                    .then(|| pots::crowded_trade(seeding, &field.associations, rules))
                    .flatten();
                let Some((traded, adjustment)) = trade else {
                    return Err(error);
                };
                *seeding = traded;
                adjustments.push(adjustment);
                escalations += 1;
            }
        }
    }
}

/// The field of an edition from the world's clubs: seeded by reputation (strongest first, the id
/// breaking ties) because the world carries no club coefficients, with each club's association
/// read from its football nation. A club the world does not know has no association, and the draw
/// refuses it rather than guessing.
pub fn field_from_teams(teams: &[domain::team::Team], participants: &[String], salt: u64) -> Field {
    field_from_teams_with(teams, participants, &BTreeMap::new(), salt)
}

/// [`field_from_teams`] seeded by the game's own coefficients ([`coefficient`]) when it has any:
/// a higher coefficient is seeded higher, reputation then the id break ties, and a club with no
/// coefficient (an association with no European history) is seeded after those that have one. With
/// no coefficients at all the seeding is the reputation order, exactly as before: the first edition
/// of a career, which has no archived season behind it.
pub fn field_from_teams_with(
    teams: &[domain::team::Team],
    participants: &[String],
    coefficients: &BTreeMap<String, u32>,
    salt: u64,
) -> Field {
    let by_id: BTreeMap<&str, &domain::team::Team> =
        teams.iter().map(|team| (team.id.as_str(), team)).collect();
    let reputation = |id: &String| by_id.get(id.as_str()).map_or(0, |team| team.reputation);
    let coefficient = |id: &String| coefficients.get(id.as_str()).copied().unwrap_or(0);
    let mut seeding = participants.to_vec();
    seeding.sort_by(|a, b| {
        coefficient(b)
            .cmp(&coefficient(a))
            .then_with(|| reputation(b).cmp(&reputation(a)))
            .then_with(|| a.cmp(b))
    });
    let associations = seeding
        .iter()
        .filter_map(|id| {
            by_id
                .get(id.as_str())
                .map(|team| (id.clone(), team.football_nation.clone()))
        })
        .collect();
    Field {
        coefficients: seeding
            .iter()
            .filter_map(|id| coefficients.get(id).map(|value| (id.clone(), *value)))
            .collect(),
        seeding,
        associations,
        salt,
    }
}

/// Renews an edition from the world's clubs; see [`regenerate_for_season`].
pub fn renew_from_teams(
    league: &mut League,
    teams: &[domain::team::Team],
    salt: u64,
    season: u32,
    start: DateTime<Utc>,
) -> Result<(), BuildError> {
    renew_with_coefficients(league, teams, &BTreeMap::new(), salt, season, start)
}

/// [`renew_from_teams`] seeded by the game's coefficients; see [`field_from_teams_with`].
pub fn renew_with_coefficients(
    league: &mut League,
    teams: &[domain::team::Team],
    coefficients: &BTreeMap<String, u32>,
    salt: u64,
    season: u32,
    start: DateTime<Utc>,
) -> Result<(), BuildError> {
    let field = field_from_teams_with(teams, &league.participant_ids.clone(), coefficients, salt);
    regenerate_for_season(league, &field, season, start)
}

fn initial_table(seeding: &[String], coefficients: &BTreeMap<String, u32>) -> Vec<LeaguePhaseRow> {
    table::ranked_rows(std::iter::empty::<&Fixture>(), seeding, coefficients)
}

/// The league-phase fixtures: each matchday's matches dealt across that matchday's dates (every
/// club plays once a matchday, so any split is legal), ordered by a stable hash so the split does
/// not favour the strongest clubs.
fn league_fixtures(
    league: &League,
    plan: &matchdays::MatchdayPlan,
    seeding: &[String],
    dates: &calendar::EditionDates,
    season: u32,
) -> Vec<Fixture> {
    let competition = flow::fixture_competition(league);
    let mut fixtures = Vec::new();
    for (matchday, days) in dates.league.iter().enumerate() {
        let mut matches: Vec<(String, &matchdays::ScheduledMatch)> = plan
            .matches
            .iter()
            .filter(|scheduled| scheduled.matchday == matchday)
            .map(|scheduled| {
                let id = crate::seed::derived_id(&[
                    "league-phase-fixture",
                    &league.id,
                    &season.to_string(),
                    &matchday.to_string(),
                    &seeding[scheduled.home],
                    &seeding[scheduled.away],
                ]);
                (id, scheduled)
            })
            .collect();
        matches.sort_by(|a, b| a.0.cmp(&b.0));
        for (index, (id, scheduled)) in matches.into_iter().enumerate() {
            fixtures.push(Fixture {
                id,
                competition_id: league.id.clone(),
                matchday: matchday as u32 + 1,
                date: days[index % days.len()].format("%Y-%m-%d").to_string(),
                home_team_id: seeding[scheduled.home].clone(),
                away_team_id: seeding[scheduled.away].clone(),
                competition: competition.clone(),
                status: FixtureStatus::Scheduled,
                result: None,
                postponement: None,
            });
        }
    }
    fixtures
}

/// Draws one edition may have refused before the daily retry gives up on it. A refusal draws from a
/// new stream each time, so retries are not repeats, but they are not endless either: after this
/// many the edition stays refused (its error kept, a miss recorded when the next season replaces
/// it) instead of searching every day until its opener.
pub const MAX_DRAW_ATTEMPTS: u32 = 30;

/// Draws every league-phase edition a freshly built game holds undrawn, and returns how many it
/// drew.
///
/// An authored competition is built undrawn, because a draw needs each club's association and only
/// the whole world knows them. A world built from a package therefore has its European competitions
/// as empty shells until this runs; a game that starts in the middle of a season rebuilds them
/// through `world::foundations` instead. The draw is the game's own (seeded by the game's seed and
/// the competition's id), never UEFA's. A refused draw is recorded on the competition and retried
/// by the daily renewal, so it is never fatal here.
pub fn draw_pending_editions(game: &mut crate::game::Game) -> usize {
    let season = crate::world::preseason_league_year(&game.clock);
    let game_start = game.clock.start_date;
    let seed = game.seed;
    let mut drawn = 0;
    for index in 0..game.competitions.len() {
        let competition = &game.competitions[index];
        let undrawn = rules_of(competition).is_some()
            && competition.fixtures.is_empty()
            && competition
                .league_phase
                .as_ref()
                .is_none_or(|state| state.stage == CompetitionStage::Created);
        if !undrawn {
            continue;
        }
        let (start, _) = crate::generator::start_date_at_game_open(
            game_start,
            competition.season_start_month,
            competition.season_start_day,
        );
        let id = competition.id.clone();
        match renew_from_teams(
            &mut game.competitions[index],
            &game.teams,
            seed,
            season,
            start,
        ) {
            Ok(()) => drawn += 1,
            Err(error) => log::error!("[league-phase] {id} cannot be drawn: {}", error.key),
        }
    }
    drawn
}

/// Where an edition is in its life. The six states the renewal and the checks must never confuse:
/// an edition that was never drawn or whose draw was refused is **not** a completed one, whatever a
/// predicate that only asks "may it be renewed?" says. (There is no "cancelled" state in the model:
/// an edition is renewed past, and the miss is recorded in `LeaguePhaseState::missed_editions`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditionPhase {
    /// No fixtures and no draw attempted yet (a freshly built or freshly renewed shell).
    NotDrawn,
    /// No fixtures: the draw was refused and says why in `draw_error`; the daily retry has it.
    DrawRefused,
    /// Drawn and dated, no match played.
    Scheduled,
    /// Between the first match and the final.
    InProgress,
    /// Played to a final with a champion.
    Completed,
}

/// The phase an edition is in, from its state and its fixtures alone (no clock): see [`EditionPhase`].
pub fn edition_phase(league: &League) -> EditionPhase {
    let Some(state) = &league.league_phase else {
        return if league.fixtures.is_empty() {
            EditionPhase::NotDrawn
        } else {
            EditionPhase::InProgress
        };
    };
    match state.stage {
        CompetitionStage::Created if league.fixtures.is_empty() => {
            if state.draw_error.is_some() {
                EditionPhase::DrawRefused
            } else {
                EditionPhase::NotDrawn
            }
        }
        CompetitionStage::Created | CompetitionStage::LeaguePhaseScheduled => {
            EditionPhase::Scheduled
        }
        CompetitionStage::Completed if state.champion_id.is_some() => EditionPhase::Completed,
        _ => EditionPhase::InProgress,
    }
}

/// Whether an edition with no fixtures has outlived its authored opener: it can no longer be
/// drawn for its own season, so it is a missed edition, not one still awaiting its opening date.
/// Before the opener the same edition is merely waiting for its (retried) draw.
pub fn edition_has_missed_its_opener(league: &League, today: DateTime<Utc>) -> bool {
    matches!(
        edition_phase(league),
        EditionPhase::NotDrawn | EditionPhase::DrawRefused
    ) && crate::end_of_season::season_calendar::authored_opener(league, league.season)
        .is_some_and(|opener| opener < today)
}

/// Whether the edition was played to a champion. The strict question: a zero-fixture edition is
/// never completed, so this is the one a completion invariant must read.
pub fn edition_is_completed(league: &League) -> bool {
    edition_phase(league) == EditionPhase::Completed
}

/// Whether an edition may be replaced by the next one: it is completed, or it never started (not
/// drawn yet, or its draw was refused) and so has nothing to lose. An edition in the middle of any
/// stage is not renewable, whatever its fixtures say. This says nothing about *success*: renewing
/// past a never-played edition is recorded as a missed edition by `regenerate_for_season`.
pub fn edition_is_renewable(league: &League) -> bool {
    matches!(
        edition_phase(league),
        EditionPhase::Completed | EditionPhase::NotDrawn | EditionPhase::DrawRefused
    )
}

/// Whether any league-phase competition is in the middle of an edition (drawn and begun, not yet
/// completed). A finished one, or one renewed and not yet begun, is not. The next fields depend on
/// every edition's result (a titleholder moves up a competition), so no competition is renewed
/// while another is still being played.
pub fn any_edition_in_progress(competitions: &[League]) -> bool {
    competitions.iter().any(|competition| {
        rules_of(competition).is_some()
            && competition.league_phase.as_ref().is_some_and(|state| {
                !matches!(
                    state.stage,
                    CompetitionStage::Created
                        | CompetitionStage::LeaguePhaseScheduled
                        | CompetitionStage::Completed
                )
            })
    })
}

/// Whether the edition has results worth archiving before it is renewed: it was played.
pub fn edition_was_played(league: &League) -> bool {
    !league.fixtures.is_empty()
}

/// The rules of a competition, when it has the league-phase format.
pub fn rules_of(league: &League) -> Option<&LeaguePhaseRules> {
    (league.rules.format == CompetitionFormat::LeaguePhaseAndKnockout)
        .then_some(league.rules.league_phase.as_ref())
        .flatten()
}

#[cfg(test)]
mod draw_stress_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
pub(crate) mod tests;
