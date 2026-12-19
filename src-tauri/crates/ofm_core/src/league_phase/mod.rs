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
pub(crate) mod edition_check;
pub(crate) mod exclusivity;
pub(crate) mod flow;
pub mod matchdays;
pub(crate) mod participation;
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

pub use flow::{
    FIRST_LEG_UNPLAYED_ERROR, KnockoutLeg, StalledTie, is_neutral_venue, knockout_leg, settle,
    stalled_ties,
};
pub use participation::{club_is_still_in, has_a_tie_left_to_play};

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
    build_edition_with(league, field, season, start, |_| {})
}

/// [`build_edition`] with a hook that may alter the finished edition just before it is verified, so
/// a test can prove an invalid edition is refused rather than kept. Production passes a no-op.
fn build_edition_with(
    league: &mut League,
    field: &Field,
    season: u32,
    start: DateTime<Utc>,
    before_verification: impl FnOnce(&mut League),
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
    // The pots are the ranking, unless the ranking leaves no possible draw: then the cheapest layout
    // that does (recorded exchanges, never silent) takes its place.
    let tag = format!("league-phase/draw/{}/{season}", league.id);
    let (seeding, pots, pot_adjustments, plan) =
        match draw_and_schedule(field, &rules, &tag, attempts) {
            Ok(built) => built,
            Err(key) => {
                league.participant_ids = field.seeding.clone();
                return Err(fail(league, key, attempts));
            }
        };
    league.participant_ids = seeding.clone();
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
    // The edition is proved from its fixtures before it is kept: a graph that verified is not yet a
    // calendar. A fault is a bug, never a field, so it is logged and the edition stays "not drawn".
    before_verification(league);
    if let Err(fault) = edition_check::verify_scheduled(league) {
        log::error!(
            "[league-phase] {} season {season} was built but failed its check: {fault:?}",
            league.id
        );
        // What was just built is discarded whole: a refused edition holds no pots, table or draw.
        league.league_phase = None;
        return Err(fail(
            league,
            "be.error.leaguePhase.schedule.unverified",
            attempts,
        ));
    }
    Ok(())
}

/// Other pairings tried for an edition whose first pairings cannot be put on matchdays.
///
/// A valid draw is not yet a playable competition: the pairings are an `M`-regular graph and each
/// matchday must be a perfect matching of it. Nearly every graph can be split that way and the
/// scheduler almost never fails, but when it does, the draw is not accepted as the edition. The next
/// pairings come from the next stream of the same draw (same pots, same rules), so the result is
/// still deterministic for a seed.
const MAX_SCHEDULE_VARIANTS: u32 = 8;
/// Keeps each variant's streams apart from the retries of the daily renewal (`attempts` counts those).
const VARIANT_STREAM_STRIDE: u32 = 1_000;

/// What one edition's draw and schedule produced.
type Built = (
    Vec<String>,
    Vec<Vec<String>>,
    Vec<domain::league_phase::PotAdjustment>,
    matchdays::MatchdayPlan,
);

/// Draws the field and puts the pairings on matchdays, trying other pairings (up to
/// [`MAX_SCHEDULE_VARIANTS`]) when a draw cannot be scheduled. The error is the translation key of
/// the last thing that went wrong.
fn draw_and_schedule(
    field: &Field,
    rules: &domain::league_phase::LeaguePhaseRules,
    tag: &str,
    attempts: u32,
) -> Result<Built, &'static str> {
    draw_and_schedule_with(field, rules, (tag, attempts), |graph, clubs| {
        matchdays::schedule(graph, clubs, rules.matches_per_club(), field.salt, tag)
    })
}

/// [`draw_and_schedule`] with the scheduler as a parameter, so a scheduler that refuses a draw can
/// be tested without hunting for a graph the real one cannot colour.
fn draw_and_schedule_with(
    field: &Field,
    rules: &domain::league_phase::LeaguePhaseRules,
    (tag, attempts): (&str, u32),
    schedule: impl Fn(
        &draw::LeagueGraph,
        usize,
    ) -> Result<matchdays::MatchdayPlan, matchdays::ScheduleError>,
) -> Result<Built, &'static str> {
    for variant in 0..MAX_SCHEDULE_VARIANTS {
        let attempt = attempts.saturating_add(variant * VARIANT_STREAM_STRIDE);
        let (seeding, pots, graph, adjustments) =
            draw_from_ranking(field, rules, (tag, attempt)).map_err(|error| error.key())?;
        if let Ok(plan) = schedule(&graph, seeding.len()) {
            return Ok((seeding, pots, adjustments, plan));
        }
    }
    Err("be.error.leaguePhase.schedule.noColouring")
}

/// What one edition's draw produced: the order of the clubs after the pots were laid out, the pots,
/// the pairings, and the exchanges that moved clubs off their ranked pots.
type Drawn = (
    Vec<String>,
    Vec<Vec<String>>,
    draw::LeagueGraph,
    Vec<domain::league_phase::PotAdjustment>,
);

/// Lays the ranked field out in pots and draws it: the pots as ranked when they can be drawn,
/// otherwise the cheapest layout that can (see [`pots`]). The draw tries the fast local search and,
/// when that finds nothing, the exact search (see [`draw`]), so an edition is refused only with a
/// proof that no draw exists or after both searches spent their budgets, never from a local minimum.
fn draw_from_ranking(
    field: &Field,
    rules: &domain::league_phase::LeaguePhaseRules,
    (tag, attempt): (&str, u32),
) -> Result<Drawn, draw::DrawError> {
    let (seeding, pot_adjustments) = pots::relax(&field.seeding, &field.associations, rules);
    let pots: Vec<Vec<String>> = seeding
        .chunks(rules.pot_size())
        .map(<[String]>::to_vec)
        .collect();
    let graph = draw::draw(&draw::DrawInput {
        pots: &pots,
        associations: &field.associations,
        rules,
        seed: field.salt,
        tag,
        attempt,
    })?;
    Ok((seeding, pots, graph, pot_adjustments))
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
mod draw_corpus_tests;
#[cfg(test)]
mod draw_stress_tests;
#[cfg(test)]
mod edition_check_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
pub(crate) mod tests;
