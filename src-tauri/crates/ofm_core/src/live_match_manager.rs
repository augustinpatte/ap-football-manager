// Squad selection and the domain → engine conversion live in `turn::squad`,
// which is where the crate's boundary rule puts them: `engine` has no knowledge
// of `domain`, and `ofm_core/turn/` is the single bridge between the two. The
// live path and the instant path both build their sides from there, so there is
// one answer to "who is playing" rather than one per code path.
use crate::turn::matchday_lookups::MatchdayLookups;
pub use crate::turn::squad::auto_select_set_pieces;
use crate::turn::squad::{apply_mindsets, build_team_with_bench_from, set_piece_takers_among};

use rand_chacha::ChaCha12Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

use crate::dynamics::match_day::{MatchOccasion, side_mindsets};
use crate::game::Game;
use crate::manager_identity::ManagerIdentity;
use crate::spatial_adapter::{self, MatchSelection, TeamSelection};

use domain::league::{FixtureStatus, StandingEntry};
use domain::manager::Manager;
use domain::player::Player;
use domain::team::MatchRoles;
use engine::ai::{self, AiPersonality, AiProfile};
use engine::{
    LiveMatchState, MatchCommand, MatchConfig, MatchPhase, MatchReport, MatchSnapshot,
    MinuteResult, Side, TacticalDial, TeamData,
};

const LIVE_MATCH_NO_LEAGUE_ERROR: &str = "be.error.liveMatch.noLeague";

/// Upper bound on minutes a single match can run: 120 of extra time plus generous stoppage.
/// Used only to keep a caller-supplied step count from over-reserving.
const MAX_MATCH_MINUTES: usize = 140;

/// Phases a fast-forward has to stop at, because the manager is owed a decision:
/// a team talk at either interval, or the shootout order before penalties.
fn phase_needs_manager(phase: MatchPhase) -> bool {
    matches!(
        phase,
        MatchPhase::HalfTime | MatchPhase::ExtraTimeHalfTime | MatchPhase::PenaltyShootout
    )
}
/// Shared with [`crate::matchday`], which refuses a competition index that names no competition
/// rather than quietly playing the fixture out of whatever the legacy mirror holds. One key, so
/// the two refusals cannot drift into saying different things about the same failure.
pub(crate) const LIVE_MATCH_FIXTURE_NOT_FOUND_ERROR: &str = "be.error.liveMatch.fixtureNotFound";
const LIVE_MATCH_FIXTURE_NOT_SCHEDULED_ERROR: &str = "be.error.liveMatch.fixtureNotScheduled";
/// A side with nobody available cannot play. Refused here rather than handed to
/// the engine, which has no way to resolve a pass, a shot or a goalkeeper.
const LIVE_MATCH_EMPTY_SQUAD_ERROR: &str = "be.error.liveMatch.emptySquad";

fn resolve_match_role_assignment(
    assigned_id: &Option<String>,
    starter_ids: &HashSet<String>,
    fallback_id: Option<String>,
) -> Option<String> {
    if let Some(player_id) = assigned_id
        && starter_ids.contains(player_id)
    {
        return Some(player_id.clone());
    }

    fallback_id
}

fn apply_saved_match_roles(
    match_state: &mut LiveMatchState,
    side: Side,
    match_roles: &MatchRoles,
    starter_ids: &[String],
    auto_selection: (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ),
) {
    let starter_id_set = starter_ids.iter().cloned().collect::<HashSet<_>>();
    let (auto_captain, auto_penalty, auto_free_kick, auto_corner) = auto_selection;

    if let Some(player_id) =
        resolve_match_role_assignment(&match_roles.captain, &starter_id_set, auto_captain)
    {
        let _ = match_state.apply_command(MatchCommand::SetCaptain { side, player_id });
    }

    if let Some(player_id) =
        resolve_match_role_assignment(&match_roles.penalty_taker, &starter_id_set, auto_penalty)
    {
        let _ = match_state.apply_command(MatchCommand::SetPenaltyTaker { side, player_id });
    }

    if let Some(player_id) = resolve_match_role_assignment(
        &match_roles.free_kick_taker,
        &starter_id_set,
        auto_free_kick,
    ) {
        let _ = match_state.apply_command(MatchCommand::SetFreeKickTaker { side, player_id });
    }

    if let Some(player_id) =
        resolve_match_role_assignment(&match_roles.corner_taker, &starter_id_set, auto_corner)
    {
        let _ = match_state.apply_command(MatchCommand::SetCornerTaker { side, player_id });
    }
}

// ---------------------------------------------------------------------------
// MatchMode — how the user wants to experience this match
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchMode {
    /// User controls their team live (full interactivity)
    Live,
    /// User watches as spectator (no interaction, can control speed)
    Spectator,
    /// Instantly simulate — no UI, just get the result
    Instant,
}

// ---------------------------------------------------------------------------
// LiveMatchSession — wraps LiveMatchState + metadata for Tauri layer
// ---------------------------------------------------------------------------

pub struct LiveMatchSession {
    pub match_state: LiveMatchState,
    pub rng: ChaCha12Rng,
    pub mode: MatchMode,
    /// Index into the fixtures of the competition identified by
    /// `competition_id` — NOT necessarily into `game.league`, which
    /// `sync_legacy_league` resets to the user's domestic league.
    pub fixture_index: usize,
    /// Stable identity of the selected fixture, checked again before finish.
    pub fixture_id: String,
    /// Id of the competition (league or cup) this fixture belongs to; the
    /// finish path uses it to apply the report to the right competition.
    pub competition_id: String,
    /// The matchday and table of the competition *being played* — a cup, if the user is in a cup
    /// tie. Kept for callers that describe the tie itself.
    pub round_matchday: u32,
    pub round_previous_standings: Vec<StandingEntry>,
    /// The matchday and table of the user's own league, as they stood before any of today's
    /// fixtures were played, for the round digest.
    ///
    /// Two separate things, because they are two separate competitions on a cup day. The digest
    /// describes the user's league round, so it needs that league's baseline — and it has to be
    /// captured here, at session creation, because the GUI simulates the rest of the round
    /// immediately afterwards. Reading the table at finish time instead reports every delta as
    /// zero, since by then the round has been played.
    ///
    /// `None` when the user has no competition, in which case the finish path falls back to
    /// today's context.
    pub league_round_context: Option<crate::matchday::LeagueRoundContext>,
    pub home_team_id: String,
    pub away_team_id: String,
    pub user_side: Option<Side>,
    pub ai_home: AiProfile,
    pub ai_away: AiProfile,
}

impl LiveMatchSession {
    /// Step one minute and apply AI decisions for computer-controlled sides.
    pub fn step(&mut self) -> MinuteResult {
        let result = self.match_state.step_minute(&mut self.rng);

        // Apply AI decisions for non-user sides (only during playing phases)
        if !result.is_finished {
            self.apply_ai_decisions();
        }

        result
    }

    /// Step multiple minutes at once (for fast-forward / instant sim).
    ///
    /// Stops early at full time **and when the match reaches a phase that needs the manager**.
    /// Callers decide what to do from the last result, so batching straight through half time
    /// would leave the last result reading "second half" and the half-time team talk would never
    /// be offered. Stopping on the transition means a caller sees the same sequence of decision
    /// points it would have seen stepping a minute at a time.
    ///
    /// Use [`Self::run_to_completion`] to simulate a whole match without stopping.
    pub fn step_many(&mut self, count: u16) -> Vec<MinuteResult> {
        // Callers include MCP tools, where the count comes from a model and can be any u16.
        // Reserving for the request rather than for a plausible match would let `match_step(65535)`
        // allocate ~65k slots to return about 45.
        let mut results = Vec::with_capacity((count as usize).min(MAX_MATCH_MINUTES));
        let starting_phase = self.match_state.phase();
        for _ in 0..count {
            let result = self.step();
            let finished = result.is_finished;
            let needs_manager = result.phase != starting_phase && phase_needs_manager(result.phase);
            results.push(result);
            if finished || needs_manager {
                break;
            }
        }
        results
    }

    /// Run the entire match to completion instantly.
    pub fn run_to_completion(&mut self) -> Vec<MinuteResult> {
        let mut results = Vec::with_capacity(100);
        loop {
            let result = self.step();
            let finished = result.is_finished;
            results.push(result);
            if finished {
                break;
            }
        }
        results
    }

    /// Reads both sides' mindsets again from the career as it stands now: after words heard or a
    /// change to the eleven before kick-off (the session was built before them), or at half time for
    /// the rest of the match. Nothing already played changes; a session past kick-off and not at
    /// half time is left alone, and `false` says nothing was read into it.
    pub fn refresh_mindsets(&mut self, game: &Game) -> bool {
        let second_half = match self.match_state.phase() {
            MatchPhase::PreKickOff => false,
            MatchPhase::HalfTime => true,
            _ => return false,
        };
        let occasion = MatchOccasion::for_fixture(game, &self.competition_id, &self.fixture_id);
        let snapshot = self.match_state.snapshot();
        let mut sides = Vec::new();
        for (side, club_id, team, bench) in [
            (
                Side::Home,
                &self.home_team_id,
                &snapshot.home_team,
                &snapshot.home_bench,
            ),
            (
                Side::Away,
                &self.away_team_id,
                &snapshot.away_team,
                &snapshot.away_bench,
            ),
        ] {
            let club = crate::match_day_eligibility::club_players(&game.players, club_id);
            let starters = starters_among(team, &club);
            let squad: Vec<&Player> = starters
                .iter()
                .copied()
                .chain(bench_among(bench, &club))
                .collect();
            let map = side_mindsets(game, club_id, &starters, &squad, &occasion, second_half);
            sides.push((side, map.into_iter().collect()));
        }
        for (side, map) in sides {
            self.match_state.set_mindsets(side, &map);
        }
        true
    }

    pub fn snapshot(&self) -> MatchSnapshot {
        self.match_state.snapshot()
    }

    pub fn apply_command(&mut self, cmd: MatchCommand) -> Result<(), String> {
        self.match_state.apply_command(cmd)
    }

    pub fn is_finished(&self) -> bool {
        self.match_state.is_finished()
    }

    fn apply_ai_decisions(&mut self) {
        // AI for home team (if not user-controlled)
        if self.user_side != Some(Side::Home) {
            let cmds = ai::ai_decide(&self.match_state, Side::Home, &self.ai_home, &mut self.rng);
            for cmd in cmds {
                let _ = self.match_state.apply_command(cmd);
            }
        }

        // AI for away team (if not user-controlled)
        if self.user_side != Some(Side::Away) {
            let cmds = ai::ai_decide(&self.match_state, Side::Away, &self.ai_away, &mut self.rng);
            for cmd in cmds {
                let _ = self.match_state.apply_command(cmd);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Helper: build a LiveMatchSession from the Game state
// ---------------------------------------------------------------------------

/// Make both sides of a fixture in `game.league` fit to kick off: a club short
/// of the squad floor signs free agents first (see
/// [`crate::squad_floor::ready_for_kick_off`]). Every path that plays a club
/// fixture goes through this before building the teams — the unwatched path
/// directly, the player's own matches through [`kick_off_live_match`] — so no
/// match starts with a side that cannot be fielded.
pub(crate) fn prepare_kick_off(
    game: &mut Game,
    fixture_index: usize,
    lookups: Option<&mut MatchdayLookups>,
) {
    let Some((home_team_id, away_team_id)) = game.league.as_ref().and_then(|league| {
        league
            .fixtures
            .get(fixture_index)
            .map(|fixture| (fixture.home_team_id.clone(), fixture.away_team_id.clone()))
    }) else {
        return;
    };
    // Counted together before either club is topped up: a top-up draws on the free agents and on
    // that club's own academy, so it cannot change the other club's seniors.
    let (home_seniors, away_seniors) = match lookups.as_deref() {
        Some(lookups) => (
            crate::squad_floor::senior_counts_among(
                game,
                &home_team_id,
                lookups.club(game, &home_team_id),
            ),
            crate::squad_floor::senior_counts_among(
                game,
                &away_team_id,
                lookups.club(game, &away_team_id),
            ),
        ),
        None => crate::squad_floor::senior_counts_of_two(game, &home_team_id, &away_team_id),
    };
    let brought_in = crate::squad_floor::ready_for_kick_off(game, &home_team_id, home_seniors);
    let brought_in =
        crate::squad_floor::ready_for_kick_off(game, &away_team_id, away_seniors) || brought_in;
    if brought_in && let Some(lookups) = lookups {
        lookups.players_moved(game);
    }
    crate::turn::squad::reconcile_user_starting_xi(game, &home_team_id);
    crate::turn::squad::reconcile_user_starting_xi(game, &away_team_id);
}

/// Kick off a fixture in `game.league` as a live session: both squads made fit
/// to play first, then the session built.
///
/// The entry point for starting a real match. [`create_live_match`] only reads
/// the game, so it cannot sign anyone; calling it directly skips the kick-off
/// top-up, which is only right for a caller that has already done it.
pub fn kick_off_live_match(
    game: &mut Game,
    fixture_index: usize,
    mode: MatchMode,
    allows_extra_time: bool,
) -> Result<LiveMatchSession, String> {
    kick_off_live_match_with(game, fixture_index, mode, allows_extra_time, None)
}

fn kick_off_live_match_with(
    game: &mut Game,
    fixture_index: usize,
    mode: MatchMode,
    allows_extra_time: bool,
    mut lookups: Option<&mut MatchdayLookups>,
) -> Result<LiveMatchSession, String> {
    prepare_kick_off(game, fixture_index, lookups.as_deref_mut());
    create_live_match_with(
        game,
        fixture_index,
        mode,
        allows_extra_time,
        lookups.as_deref(),
    )
}

fn starter_ids(team: &TeamData) -> Vec<String> {
    team.players
        .iter()
        .map(|player| player.id.clone())
        .collect()
}

/// The domain players of `team`'s starting eleven, in the team's order, found among the club's.
fn starters_among<'a>(team: &TeamData, club: &[&'a Player]) -> Vec<&'a Player> {
    team.players
        .iter()
        .filter_map(|starter| club.iter().find(|player| player.id == starter.id).copied())
        .collect()
}

fn bench_among<'a>(bench: &[engine::PlayerData], club: &[&'a Player]) -> Vec<&'a Player> {
    bench
        .iter()
        .filter_map(|entry| club.iter().find(|player| player.id == entry.id).copied())
        .collect()
}

fn squad_mindsets(
    game: &Game,
    club_id: &str,
    selection: &TeamSelection<'_>,
    occasion: &MatchOccasion<'_>,
) -> BTreeMap<String, i8> {
    let squad: Vec<&Player> = selection
        .starters
        .iter()
        .chain(&selection.bench)
        .copied()
        .collect();
    side_mindsets(game, club_id, &selection.starters, &squad, occasion, false)
}

/// Create a live match session for a specific fixture.
pub fn create_live_match(
    game: &Game,
    fixture_index: usize,
    mode: MatchMode,
    allows_extra_time: bool,
) -> Result<LiveMatchSession, String> {
    create_live_match_with(game, fixture_index, mode, allows_extra_time, None)
}

/// Whether the managed engine is told to play extra time and a shootout for this match.
///
/// The classic engine is given the first leg's goals and settles a second leg on the aggregate.
/// The managed engine's contract has no such field: it can only decide a tie on this match's own
/// score. So it is asked to decide only where that is the tie's score, a single match or a second
/// leg whose first leg was goalless. A second leg after a first leg with goals is left as it was
/// (played to 90 minutes), which is a known gap rather than a tie decided on the wrong score.
fn engine_decides_the_tie(
    fixture_allows_extra_time: bool,
    leg: Option<&crate::league_phase::KnockoutLeg>,
) -> bool {
    fixture_allows_extra_time && leg.is_none_or(|leg| leg.first_leg_goals == (0, 0))
}

/// Builds the spatial-contract input from the exact squad selection used by
/// the normal match path. It only reads `game`; a failed M12 run therefore
/// cannot alter the career before its report has passed validation.
pub fn adapt_spatial_fixture(
    game: &Game,
    fixture_index: usize,
) -> Result<spatial_adapter::AdaptedMatch, String> {
    let league = game.league.as_ref().ok_or(LIVE_MATCH_NO_LEAGUE_ERROR)?;
    let fixture = league
        .fixtures
        .get(fixture_index)
        .ok_or(LIVE_MATCH_FIXTURE_NOT_FOUND_ERROR)?;
    if fixture.status != FixtureStatus::Scheduled {
        return Err(LIVE_MATCH_FIXTURE_NOT_SCHEDULED_ERROR.into());
    }
    let club = |team_id: &str| crate::match_day_eligibility::club_players(&game.players, team_id);
    let home_club = club(&fixture.home_team_id);
    let away_club = club(&fixture.away_team_id);
    let (home_xi, home_bench) =
        build_team_with_bench_from(game, &fixture.home_team_id, &home_club, None);
    let (away_xi, away_bench) =
        build_team_with_bench_from(game, &fixture.away_team_id, &away_club, None);
    let home_team = game
        .teams
        .iter()
        .find(|team| team.id == fixture.home_team_id)
        .ok_or(LIVE_MATCH_EMPTY_SQUAD_ERROR)?;
    let away_team = game
        .teams
        .iter()
        .find(|team| team.id == fixture.away_team_id)
        .ok_or(LIVE_MATCH_EMPTY_SQUAD_ERROR)?;
    let home = TeamSelection {
        team: home_team,
        starters: starters_among(&home_xi, &home_club),
        bench: bench_among(&home_bench, &home_club),
    };
    let away = TeamSelection {
        team: away_team,
        starters: starters_among(&away_xi, &away_club),
        bench: bench_among(&away_bench, &away_club),
    };
    let occasion = MatchOccasion::for_fixture(game, &league.id, &fixture.id);
    let mut mindsets = squad_mindsets(game, &fixture.home_team_id, &home, &occasion);
    mindsets.extend(squad_mindsets(
        game,
        &fixture.away_team_id,
        &away,
        &occasion,
    ));
    spatial_adapter::adapt(MatchSelection {
        fixture,
        game_seed: game.seed,
        neutral_venue: crate::league_phase::is_neutral_venue(league, &fixture.id),
        allow_extra_time: engine_decides_the_tie(
            crate::matchday::fixture_allows_extra_time(game, fixture_index),
            crate::league_phase::knockout_leg(league, &fixture.id).as_ref(),
        ),
        home,
        away,
        mindsets,
    })
    .map_err(|error| format!("spatial adapter: {error}"))
}

/// The engine configuration of a match. The home multiplier stands for the home ground, so a match
/// at a neutral venue (a final, whose "home" side is a bracket label) plays without it.
fn match_config_for(leg: Option<&crate::league_phase::KnockoutLeg>) -> MatchConfig {
    let mut config = MatchConfig::default();
    if leg.is_some_and(|leg| leg.neutral_venue) {
        config.home_advantage = 1.0;
    }
    config
}

/// [`create_live_match`] for a matchday that has already found the clubs with a match soon
/// (`lookups`: where each club's players stand, and who plays again soon).
fn create_live_match_with(
    game: &Game,
    fixture_index: usize,
    mode: MatchMode,
    allows_extra_time: bool,
    lookups: Option<&MatchdayLookups>,
) -> Result<LiveMatchSession, String> {
    let league = game.league.as_ref().ok_or(LIVE_MATCH_NO_LEAGUE_ERROR)?;
    let fixture = league
        .fixtures
        .get(fixture_index)
        .ok_or(LIVE_MATCH_FIXTURE_NOT_FOUND_ERROR)?;
    if fixture.status != FixtureStatus::Scheduled {
        return Err(LIVE_MATCH_FIXTURE_NOT_SCHEDULED_ERROR.to_string());
    }

    let home_team_id = fixture.home_team_id.clone();
    let away_team_id = fixture.away_team_id.clone();

    // Each club's players are found once and serve its team, its bench and its set-piece takers.
    let club_of = |team_id: &str| -> Vec<&Player> {
        match lookups {
            Some(lookups) => lookups
                .club(game, team_id)
                .iter()
                .map(|&position| &game.players[position])
                .collect(),
            None => crate::match_day_eligibility::club_players(&game.players, team_id),
        }
    };
    let (home_club, away_club) = (club_of(&home_team_id), club_of(&away_team_id));
    let (mut home_xi, mut home_bench) =
        build_team_with_bench_from(game, &home_team_id, &home_club, lookups);
    let (mut away_xi, mut away_bench) =
        build_team_with_bench_from(game, &away_team_id, &away_club, lookups);
    let occasion = MatchOccasion::for_fixture(game, &league.id, &fixture.id);
    for (club_id, xi, bench, club) in [
        (&home_team_id, &mut home_xi, &mut home_bench, &home_club),
        (&away_team_id, &mut away_xi, &mut away_bench, &away_club),
    ] {
        let starters = starters_among(xi, club);
        let squad: Vec<&Player> = starters
            .iter()
            .copied()
            .chain(bench_among(bench, club))
            .collect();
        let map = side_mindsets(game, club_id, &starters, &squad, &occasion, false);
        apply_mindsets(xi, bench, &map);
    }
    let home_starter_ids = starter_ids(&home_xi);
    let away_starter_ids = starter_ids(&away_xi);
    let home_match_roles = game
        .teams
        .iter()
        .find(|team| team.id == home_team_id)
        .map(|team| team.match_roles.clone())
        .unwrap_or_default();
    let away_match_roles = game
        .teams
        .iter()
        .find(|team| team.id == away_team_id)
        .map(|team| team.match_roles.clone())
        .unwrap_or_default();
    let home_auto_selection = set_piece_takers_among(&starters_among(&home_xi, &home_club));
    let away_auto_selection = set_piece_takers_among(&starters_among(&away_xi, &away_club));

    if home_xi.players.is_empty() || away_xi.players.is_empty() {
        return Err(LIVE_MATCH_EMPTY_SQUAD_ERROR.to_string());
    }

    let leg = crate::league_phase::knockout_leg(league, &fixture.id);
    let config = match_config_for(leg.as_ref());

    let mut match_state = LiveMatchState::new(
        home_xi,
        away_xi,
        config,
        home_bench,
        away_bench,
        allows_extra_time,
    );
    // A second leg is level, goes to extra time and then to penalties, on the aggregate of the
    // tie, not on its own score: the engine is told the first leg's goals as two plain numbers.
    if let Some(leg) = leg {
        match_state.set_first_leg_goals(leg.first_leg_goals.0, leg.first_leg_goals.1);
    }
    apply_saved_match_roles(
        &mut match_state,
        Side::Home,
        &home_match_roles,
        &home_starter_ids,
        home_auto_selection,
    );
    apply_saved_match_roles(
        &mut match_state,
        Side::Away,
        &away_match_roles,
        &away_starter_ids,
        away_auto_selection,
    );

    // Determine user side
    let user_side = game.manager.team_id.as_ref().and_then(|tid| {
        if *tid == home_team_id {
            Some(Side::Home)
        } else if *tid == away_team_id {
            Some(Side::Away)
        } else {
            None
        }
    });

    // The AI's match-day response to the side in front of it. A club's plan is built from its own
    // squad and its manager's identity and is persisted; it is not a plan for this opponent. Both
    // dugouts read each other before a ball is kicked, so the two answers are computed from the two
    // plans as they were named and only then applied: neither side answers a plan the other side
    // just changed. The player's own dugout is his to set, and nothing here is saved — see
    // [`crate::matchday_tactics`].
    let mut responses = Vec::new();
    for side in [Side::Home, Side::Away] {
        if Some(side) == user_side {
            continue;
        }
        let own = match_state.tactics(side).clone();
        let opponent_style = match_state.play_style(side.opposite());
        let opponent = match_state.tactics(side.opposite()).clone();
        responses.push((
            side,
            crate::matchday_tactics::opponent_response(&own, opponent_style, &opponent),
        ));
    }
    for (side, moves) in responses {
        turn_the_dials(&mut match_state, side, moves)?;
    }

    let team_reputation = |team_id: &str| {
        game.teams
            .iter()
            .find(|t| t.id == team_id)
            .map_or(500, |t| t.reputation)
    };
    let ai_home = ai_profile_for(game, &home_team_id, team_reputation(&home_team_id));
    let ai_away = ai_profile_for(game, &away_team_id, team_reputation(&away_team_id));

    Ok(LiveMatchSession {
        match_state,
        // The clubs tell this match from any other played today, as for a batch match.
        rng: game.rng_today(&format!("match/{home_team_id}/{away_team_id}")),
        mode,
        fixture_index,
        fixture_id: fixture.id.clone(),
        competition_id: league.id.clone(),
        round_matchday: fixture.matchday,
        round_previous_standings: league.standings.clone(),
        league_round_context: crate::matchday::user_league_round_context(game),
        home_team_id,
        away_team_id,
        user_side,
        ai_home,
        ai_away,
    })
}

/// What a fixture nobody watched produced, with the two clubs it belongs to so
/// the caller can apply it without re-reading the fixture.
#[derive(Debug)]
pub struct UnwatchedFixture {
    pub report: MatchReport,
    pub home_team_id: String,
    pub away_team_id: String,
    /// The user's league round as it stood before this fixture was played, for
    /// the round digest — see [`crate::matchday::user_league_round_context`].
    pub league_round_context: Option<crate::matchday::LeagueRoundContext>,
}

/// Play a fixture nobody is watching, start to finish.
///
/// The same session the player's own match runs on, with one difference: no side
/// belongs to the user. `create_live_match` reads the user's club off
/// `game.manager`, which is the right answer while the player is sitting through
/// the match and exactly the wrong one here — it would leave one dugout empty,
/// and the empty one would always be the player's. A match nobody watches has an
/// AI manager on both touchlines.
///
/// The one way a fixture in `game.league` is played without anyone watching:
/// the matchday loop plays every other fixture of the day through it, and
/// [`crate::matchday::play_user_matchday_with_capture`] the player's own when
/// they delegate. It kicks off through the squad floor's gate
/// ([`kick_off_live_match`]) and decides extra time by the one predicate,
/// [`crate::matchday::fixture_allows_extra_time`], so no caller can pass the
/// wrong answer (#601). An `Err` is a side nobody could field.
pub fn play_unwatched_fixture(
    game: &mut Game,
    fixture_index: usize,
) -> Result<UnwatchedFixture, String> {
    play_unwatched_fixture_with(game, fixture_index, None)
}

/// [`play_unwatched_fixture`] for a matchday that has already found the clubs with a match soon.
pub(crate) fn play_unwatched_fixture_with(
    game: &mut Game,
    fixture_index: usize,
    lookups: Option<&mut MatchdayLookups>,
) -> Result<UnwatchedFixture, String> {
    let allows_extra_time = crate::matchday::fixture_allows_extra_time(game, fixture_index);
    let mut session = kick_off_live_match_with(
        game,
        fixture_index,
        MatchMode::Instant,
        allows_extra_time,
        lookups,
    )?;
    session.user_side = None;
    let league_round_context = session.league_round_context.clone();
    session.run_to_completion();

    Ok(UnwatchedFixture {
        home_team_id: session.home_team_id.clone(),
        away_team_id: session.away_team_id.clone(),
        report: session.match_state.into_report(),
        league_round_context,
    })
}

/// Turn `side`'s dials as its match-day response names them, before a ball is kicked.
///
/// Read-only on the game: the adjustments land on the live match's copy of the side, so a club's
/// saved plan is the same after the match as before it. Errors are the engine refusing a dial,
/// which it does not do for [`MatchCommand::ChangeTacticalDial`], and are propagated rather than
/// dropped so a future refusal cannot be silent.
fn turn_the_dials(
    match_state: &mut LiveMatchState,
    side: Side,
    dials: Vec<TacticalDial>,
) -> Result<(), String> {
    for dial in dials {
        match_state.apply_command(MatchCommand::ChangeTacticalDial { side, dial })?;
    }
    Ok(())
}

fn manager_for_team<'a>(game: &'a Game, team_id: &str) -> Option<&'a Manager> {
    let manager_id = game
        .teams
        .iter()
        .find(|team| team.id == team_id)
        .and_then(|team| team.manager_id.as_deref())?;

    game.managers
        .iter()
        .find(|manager| manager.id == manager_id)
        .or_else(|| (game.manager.id == manager_id).then_some(&game.manager))
}

/// The manager on `team_id`'s touchline as the match engine sees him: how experienced (from the
/// club's standing), which personality, and his appetite for risk. The last two come from his
/// [`ManagerIdentity`], the same disposition the line-up and formation reviews read, so one
/// manager is one character from the team sheet to the final whistle. The player's own club and a
/// club with no manager get the neutral identity, and so the reputation-and-record rule.
fn ai_profile_for(game: &Game, team_id: &str, reputation: u32) -> AiProfile {
    let team = game.teams.iter().find(|team| team.id == team_id);
    let identity = ManagerIdentity::for_club(game, team);
    AiProfile {
        reputation,
        experience: (reputation / 10).min(100) as u8,
        personality: derive_personality(reputation, manager_for_team(game, team_id), &identity),
        risk: identity.risk,
    }
}

/// An AI personality from the manager's identity, then from reputation and career statistics.
/// - Visionary: a manager who leans towards boldness; otherwise high reputation (700+) with
///   substantial matches managed (50+), or a very high one (800+)
/// - Reactive: a manager who adapts readily; otherwise a moderate reputation with a winning
///   record (win rate ≥ 55 %)
/// - Pragmatist: a cautious manager, whatever his club; otherwise the default
///
/// When a manager is both bold and adaptable the stronger disposition decides.
fn derive_personality(
    rep: u32,
    manager: Option<&Manager>,
    identity: &ManagerIdentity,
) -> AiPersonality {
    let bold = identity.is_clearly_bold();
    let adaptable = identity.is_clearly_adaptable();
    if bold && (!adaptable || identity.risk >= identity.adaptability) {
        return AiPersonality::Visionary;
    }
    if adaptable {
        return AiPersonality::Reactive;
    }
    if identity.is_clearly_cautious() {
        return AiPersonality::Pragmatist;
    }

    if let Some(manager) = manager {
        let stats = &manager.career_stats;
        let total = stats.matches_managed;
        if rep >= 700 && total >= 50 {
            return AiPersonality::Visionary;
        }
        if total >= 20 {
            let win_rate = stats.wins as f64 / total as f64;
            if win_rate >= 0.55 {
                return AiPersonality::Reactive;
            }
        }
    }

    if rep >= 800 {
        return AiPersonality::Visionary;
    }

    AiPersonality::Pragmatist
}

#[cfg(test)]
mod tests {
    use super::{
        MatchMode, ai_profile_for, create_live_match, derive_personality, match_config_for,
    };
    use crate::clock::GameClock;
    use crate::game::Game;
    use crate::manager_identity::ManagerIdentity;
    use chrono::{TimeZone, Utc};
    use domain::league::{Fixture, FixtureStatus, League};
    use domain::manager::Manager;
    use engine::ai::AiPersonality;

    /// Given a final at a neutral venue, a two-legged tie and an ordinary league match
    /// When the engine's configuration is chosen for each
    /// Then only the final loses the home multiplier; the others keep the default advantage.
    #[test]
    fn a_neutral_final_plays_without_the_home_ground_advantage() {
        use crate::league_phase::KnockoutLeg;
        let leg = |neutral_venue| KnockoutLeg {
            allows_extra_time: true,
            first_leg_goals: (0, 0),
            neutral_venue,
        };
        let default = engine::MatchConfig::default().home_advantage;

        assert!(default > 1.0, "the default carries a home advantage");
        assert_eq!(match_config_for(Some(&leg(true))).home_advantage, 1.0);
        assert_eq!(match_config_for(Some(&leg(false))).home_advantage, default);
        assert_eq!(match_config_for(None).home_advantage, default);
    }

    /// A manager id whose identity satisfies `wanted`: identities are derived from the id, so a
    /// test that needs a bold or a cautious manager has to find one.
    fn manager_id_where(wanted: impl Fn(&ManagerIdentity) -> bool) -> String {
        (0..500)
            .map(|index| format!("manager-{index}"))
            .find(|id| wanted(&ManagerIdentity::of(id)))
            .expect("five hundred managers include every kind")
    }

    fn identity(risk: f64, adaptability: f64) -> ManagerIdentity {
        ManagerIdentity {
            risk,
            adaptability,
            ..ManagerIdentity::NEUTRAL
        }
    }

    /// Given a manager who leans hard towards boldness, whatever his club's reputation
    /// When his touchline personality is derived
    /// Then he is a Visionary, who reaches for a bolder shape when behind.
    #[test]
    fn a_bold_manager_is_a_visionary_at_a_small_club() {
        assert_eq!(
            derive_personality(300, None, &identity(0.9, 0.5)),
            AiPersonality::Visionary
        );
    }

    /// Given a cautious manager at the grandest club in the world
    /// When his touchline personality is derived
    /// Then he is a Pragmatist: reputation no longer makes him gamble.
    #[test]
    fn a_cautious_manager_is_never_a_visionary_however_grand_his_club() {
        assert_eq!(
            derive_personality(950, None, &identity(0.1, 0.5)),
            AiPersonality::Pragmatist
        );
    }

    /// Given a manager who is both bold and adaptable
    /// When his touchline personality is derived
    /// Then the stronger disposition decides, and an exact tie goes to boldness.
    #[test]
    fn a_manager_who_is_both_bold_and_adaptable_acts_on_the_stronger_disposition() {
        assert_eq!(
            derive_personality(500, None, &identity(0.95, 0.80)),
            AiPersonality::Visionary
        );
        assert_eq!(
            derive_personality(500, None, &identity(0.80, 0.95)),
            AiPersonality::Reactive
        );
        assert_eq!(
            derive_personality(500, None, &identity(0.85, 0.85)),
            AiPersonality::Visionary
        );
    }

    /// Given managers a hair either side of the top and bottom quarters of the range
    /// When their touchline personality is derived
    /// Then the cutoffs fall at 0.75 and 0.25, as they do for the match plan.
    #[test]
    fn the_cutoffs_for_a_clear_disposition_are_the_top_and_bottom_quarter() {
        let at_a_grand_club =
            |risk, adaptability| derive_personality(950, None, &identity(risk, adaptability));

        assert_eq!(
            at_a_grand_club(0.26, 0.5),
            AiPersonality::Visionary,
            "reputation rule"
        );
        assert_eq!(at_a_grand_club(0.25, 0.5), AiPersonality::Pragmatist);
        assert_eq!(
            derive_personality(500, None, &identity(0.74, 0.5)),
            AiPersonality::Pragmatist
        );
        assert_eq!(
            derive_personality(500, None, &identity(0.75, 0.5)),
            AiPersonality::Visionary
        );
        assert_eq!(
            derive_personality(500, None, &identity(0.5, 0.74)),
            AiPersonality::Pragmatist
        );
        assert_eq!(
            derive_personality(500, None, &identity(0.5, 0.75)),
            AiPersonality::Reactive
        );
    }

    /// Given the player's own club, whose manager is the player
    /// When the touchline profile is built
    /// Then it is the neutral manager's, whatever identity the id would have drawn.
    #[test]
    fn the_players_own_club_gets_the_neutral_touchline_profile() {
        use domain::team::Team;
        let bold = manager_id_where(|m| m.risk > 0.8);
        let mut team = Team::new(
            "mine".to_string(),
            "Mine".to_string(),
            "MIN".to_string(),
            "England".to_string(),
            "London".to_string(),
            "Ground".to_string(),
            20_000,
        );
        team.manager_id = Some(bold);
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let mut user = Manager::new(
            "user".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        user.hire("mine".to_string());
        let game = Game::new(clock, user, vec![team], vec![], vec![], vec![]);

        let profile = ai_profile_for(&game, "mine", 500);

        assert!((profile.risk - 0.5).abs() < f64::EPSILON);
        assert_eq!(profile.personality, AiPersonality::Pragmatist);
    }

    /// Given a manager who changes plan readily and whose appetite for risk is average
    /// When his touchline personality is derived
    /// Then he is Reactive, and takes stock whenever the score changes.
    #[test]
    fn a_manager_who_adapts_readily_is_reactive() {
        assert_eq!(
            derive_personality(500, None, &identity(0.5, 0.9)),
            AiPersonality::Reactive
        );
    }

    /// Given the neutral manager, which is what a club with none and the player's own club get
    /// When his personality is derived
    /// Then the reputation rule decides, as it always did.
    #[test]
    fn the_neutral_manager_keeps_the_reputation_rule() {
        assert_eq!(
            derive_personality(850, None, &ManagerIdentity::NEUTRAL),
            AiPersonality::Visionary
        );
        assert_eq!(
            derive_personality(500, None, &ManagerIdentity::NEUTRAL),
            AiPersonality::Pragmatist
        );
    }

    /// Given two clubs of the same reputation whose managers differ in risk and adaptability
    /// When the profile of each touchline is built from the game
    /// Then each carries its own manager's appetite for risk, and the clubs differ.
    #[test]
    fn the_touchline_profile_is_built_from_the_clubs_own_manager() {
        use domain::team::Team;
        // Neither is adaptable enough to be Reactive, which would take precedence.
        let bold = manager_id_where(|m| m.risk > 0.8 && m.adaptability < 0.7);
        let cautious = manager_id_where(|m| m.risk < 0.2 && m.adaptability < 0.7);
        let team = |id: &str, manager: &str| {
            let mut team = Team::new(
                id.to_string(),
                id.to_string(),
                id.to_string(),
                "England".to_string(),
                "London".to_string(),
                "Ground".to_string(),
                20_000,
            );
            team.manager_id = Some(manager.to_string());
            team
        };
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let user = Manager::new(
            "user".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        let game = Game::new(
            clock,
            user,
            vec![team("bold-fc", &bold), team("careful-fc", &cautious)],
            vec![],
            vec![],
            vec![],
        );

        let bold_profile = ai_profile_for(&game, "bold-fc", 500);
        let careful_profile = ai_profile_for(&game, "careful-fc", 500);

        assert!(bold_profile.risk > 0.8, "{}", bold_profile.risk);
        assert!(careful_profile.risk < 0.2, "{}", careful_profile.risk);
        assert_eq!(bold_profile.personality, AiPersonality::Visionary);
        assert_eq!(careful_profile.personality, AiPersonality::Pragmatist);
    }

    #[test]
    fn create_live_match_refuses_completed_fixture_directly() {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let manager = Manager::new(
            "manager".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        let mut game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
        game.league = Some(League {
            id: "league".to_string(),
            fixtures: vec![Fixture {
                id: "already-played".to_string(),
                home_team_id: "home".to_string(),
                away_team_id: "away".to_string(),
                status: FixtureStatus::Completed,
                ..Fixture::default()
            }],
            ..League::default()
        });

        let error = create_live_match(&game, 0, MatchMode::Instant, false)
            .err()
            .expect("the core entry point must reject a completed fixture");
        assert_eq!(error, "be.error.liveMatch.fixtureNotScheduled");
    }
}

#[cfg(test)]
mod tie_rule_tests {
    use super::engine_decides_the_tie;
    use crate::league_phase::KnockoutLeg;

    fn leg(first_leg_goals: (u8, u8)) -> KnockoutLeg {
        KnockoutLeg {
            allows_extra_time: true,
            first_leg_goals,
            neutral_venue: false,
        }
    }

    /// Given a match that may not be a tie's deciding match, a single knockout match, a second leg
    ///       after a goalless first leg and a second leg after a first leg with goals,
    /// When the managed engine is asked whether to decide the tie,
    /// Then only the matches whose own score is the tie's score are decided by it.
    #[test]
    fn the_engine_decides_only_a_tie_its_own_score_settles() {
        assert!(
            !engine_decides_the_tie(false, None),
            "a league match may end level"
        );
        assert!(
            engine_decides_the_tie(true, None),
            "a single knockout match"
        );
        assert!(
            engine_decides_the_tie(true, Some(&leg((0, 0)))),
            "goalless first leg"
        );
        assert!(
            !engine_decides_the_tie(true, Some(&leg((2, 0)))),
            "the aggregate is not this match's score"
        );
        assert!(!engine_decides_the_tie(true, Some(&leg((0, 1)))));
    }
}
