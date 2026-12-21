//! RC30: a two-legged tie is decided on its aggregate by every engine and every entry point, and a
//! completed second leg can never leave the bracket stuck.
//!
//! The fixture is a real career slice: the champions-league play-off tie of a drawn edition, with
//! both clubs' squads in the game, the first leg recorded as the matrix row says, and the second leg
//! played by the production code (the managed adapter and the interactive session, or the classic
//! live match), its report applied by the real result writer and the bracket settled by it.
//!
//! "A" is the club that hosts the first leg (the unseeded side), "B" the club that hosts the return
//! leg (the seeded side). Scores are written in the order they were played: home – away.

use crate::clock::GameClock;
use crate::game::Game;
use crate::league_phase::tests::{drawn, play};
use crate::league_phase::{self, profiles};
use crate::live_match_manager::{self, MatchMode};
use crate::spatial_runner::{self, tests::squad, tests::team};
use crate::turn;
use chrono::{TimeZone, Utc};
use domain::league::{CompetitionFormat, FixtureCompetition, FixtureStatus, League, MatchResult};
use domain::league_phase::{KnockoutStage, KnockoutTie, TieDecision};
use domain::manager::Manager;
use engine::MatchReport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Engine {
    Managed,
    Classic,
}

const ENGINES: [Engine; 2] = [Engine::Managed, Engine::Classic];

/// The first playoff tie of a drawn edition, as a game whose two clubs have squads.
struct TieGame {
    game: Game,
    /// Index of the return leg in `game.league.fixtures`.
    second: usize,
    first: usize,
    a: String,
    b: String,
}

fn play_league_phase_out(league: &mut League) {
    while league
        .league_phase
        .as_ref()
        .is_some_and(|state| state.ties.is_empty())
    {
        let index = league
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
            .expect("the league phase has an unplayed fixture until the play-offs are drawn");
        play(league, index, None);
    }
}

fn game_around(league: League, a: &str, b: &str, seed: u64) -> Game {
    let mut manager = Manager::new(
        "manager".into(),
        "Test".into(),
        "Manager".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire(b.to_string());
    let mut players = squad(a);
    players.extend(squad(b));
    let mut game = Game::new(
        GameClock::new(Utc.with_ymd_and_hms(2027, 2, 20, 12, 0, 0).unwrap()),
        manager,
        vec![team(a, a), team(b, b)],
        players,
        vec![],
        vec![],
    );
    game.seed = seed;
    game.league = Some(league.clone());
    game.competitions = vec![league];
    game
}

/// Records a played result in the competition, in both places a career holds it (the legacy slot
/// and the competitions list): the interactive session reads the competition by its id.
fn record(game: &mut Game, index: usize, home: u8, away: u8) {
    for league in game.league.iter_mut().chain(game.competitions.iter_mut()) {
        let fixture = &mut league.fixtures[index];
        fixture.status = FixtureStatus::Completed;
        fixture.result = Some(MatchResult {
            home_goals: home,
            away_goals: away,
            ..Default::default()
        });
    }
}

/// The drawn edition at its first play-off tie, built once: playing 144 league-phase matches out is
/// the expensive part, and every scenario starts from the same bracket.
fn playoff_bracket() -> &'static (League, KnockoutTie) {
    static BRACKET: std::sync::OnceLock<(League, KnockoutTie)> = std::sync::OnceLock::new();
    BRACKET.get_or_init(|| {
        let mut league = drawn(profiles::champions_league_2026(), 40);
        play_league_phase_out(&mut league);
        let tie = league
            .league_phase
            .as_ref()
            .unwrap()
            .ties_of(KnockoutStage::Playoffs)
            .next()
            .cloned()
            .expect("the play-offs are drawn");
        (league, tie)
    })
}

/// The play-off tie with its first leg recorded `first_leg` (A's goals, B's goals), or left unplayed.
fn tie_game(seed: u64, first_leg: Option<(u8, u8)>) -> TieGame {
    let (league, tie) = playoff_bracket();
    let position = |id: &str| league.fixtures.iter().position(|f| f.id == id).unwrap();
    let (first, second) = (position(&tie.fixture_ids[0]), position(&tie.fixture_ids[1]));
    let (a, b) = (tie.unseeded_team_id.clone(), tie.seeded_team_id.clone());
    assert_eq!(
        league.fixtures[first].home_team_id, a,
        "A hosts the first leg"
    );
    assert_eq!(
        league.fixtures[second].home_team_id, b,
        "B hosts the return leg"
    );
    let mut game = game_around(league.clone(), &a, &b, seed);
    if let Some((a_goals, b_goals)) = first_leg {
        record(&mut game, first, a_goals, b_goals);
    }
    TieGame {
        game,
        second,
        first,
        a,
        b,
    }
}

/// What the second leg's report must show: its own score and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    /// The goals of the whole match, extra time included, shootout excluded.
    goals: (u8, u8),
    extra_time: bool,
    penalties: Option<(u8, u8)>,
}

fn outcome(report: &MatchReport) -> Outcome {
    Outcome {
        goals: (report.home_goals, report.away_goals),
        extra_time: report.extra_time_played,
        penalties: report.home_penalties.zip(report.away_penalties),
    }
}

fn report_of(engine: Engine, game: &Game, index: usize) -> MatchReport {
    match engine {
        Engine::Managed => spatial_runner::build_fixture_report(game, index)
            .unwrap_or_else(|error| panic!("the managed engine plays it: {error:?}")),
        Engine::Classic => {
            let mut played = game.clone();
            live_match_manager::play_unwatched_fixture(&mut played, index)
                .expect("the classic engine plays it")
                .report
        }
    }
}

/// The same match with no tie around it: a league fixture, which never goes to extra time. Its
/// score is the regulation score of the tie's return leg (the engines draw the match from the same
/// seed, and extra time only follows regulation).
fn plain_league_copy(game: &Game, index: usize) -> Game {
    let mut plain = game.clone();
    for league in plain.league.iter_mut().chain(plain.competitions.iter_mut()) {
        league.league_phase = None;
        league.rules.format = CompetitionFormat::default();
        league.knockout_rounds.clear();
        league.fixtures[index].competition = FixtureCompetition::League;
    }
    plain
}

fn regulation_of(engine: Engine, game: &Game, index: usize) -> (u8, u8) {
    let plain = plain_league_copy(game, index);
    let report = report_of(engine, &plain, index);
    assert!(
        !report.extra_time_played,
        "a league fixture has no extra time"
    );
    (report.home_goals, report.away_goals)
}

/// How many seeds the regulation tables cover. Rare scorelines (a 3-0) need a few hundred.
const SEEDS: u64 = 400;

/// The return leg's score after 90 minutes for seeds `1..=SEEDS`, for one engine, computed once and
/// in parallel: every row and every search reads it instead of replaying the match.
fn regulation_table(engine: Engine) -> &'static Vec<(u8, u8)> {
    static MANAGED: std::sync::OnceLock<Vec<(u8, u8)>> = std::sync::OnceLock::new();
    static CLASSIC: std::sync::OnceLock<Vec<(u8, u8)>> = std::sync::OnceLock::new();
    let cell = match engine {
        Engine::Managed => &MANAGED,
        Engine::Classic => &CLASSIC,
    };
    cell.get_or_init(|| {
        let workers = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(8) as u64;
        let mut table = vec![(0u8, 0u8); SEEDS as usize];
        std::thread::scope(|scope| {
            for (worker, chunk) in table
                .chunks_mut(SEEDS.div_ceil(workers) as usize)
                .enumerate()
            {
                let first = worker as u64 * SEEDS.div_ceil(workers);
                scope.spawn(move || {
                    for (offset, slot) in chunk.iter_mut().enumerate() {
                        let tie = tie_game(first + offset as u64 + 1, Some((0, 0)));
                        *slot = regulation_of(engine, &tie.game, tie.second);
                    }
                });
            }
        });
        table
    })
}

/// A seed whose return leg ends `regulation` after 90 minutes (the first one, deterministic).
fn seed_with_regulation(engine: Engine, regulation: (u8, u8)) -> u64 {
    regulation_table(engine)
        .iter()
        .position(|&score| score == regulation)
        .map(|index| index as u64 + 1)
        .unwrap_or_else(|| panic!("{engine:?}: no seed in 1..={SEEDS} gives {regulation:?} at 90"))
}

/// The club the rule says advances: more goals over both legs, then the shootout.
fn expected_winner(tie: &TieGame, first_leg: (u8, u8), outcome: &Outcome) -> String {
    // The return leg's home side is B.
    let a_goals = u16::from(first_leg.0) + u16::from(outcome.goals.1);
    let b_goals = u16::from(first_leg.1) + u16::from(outcome.goals.0);
    if a_goals != b_goals {
        return if a_goals > b_goals { &tie.a } else { &tie.b }.clone();
    }
    let (b_pens, a_pens) = outcome
        .penalties
        .expect("an aggregate that is level at the end of the match has a shootout");
    assert_ne!(a_pens, b_pens, "a shootout has a winner");
    if a_pens > b_pens { &tie.a } else { &tie.b }.clone()
}

/// Applies `report` the way the match-day code does (the managed engine's coverage differs from the
/// classic one's) and returns the tie's resolution.
fn finalise(engine: Engine, tie: &mut TieGame, report: &MatchReport) {
    let (home, away) = {
        let fixture = &tie.game.league.as_ref().unwrap().fixtures[tie.second];
        (fixture.home_team_id.clone(), fixture.away_team_id.clone())
    };
    match engine {
        Engine::Managed => turn::apply_match_report_measured(
            &mut tie.game,
            tie.second,
            (&home, &away),
            report,
            domain::stats::MatchCoverage::SPATIAL,
            &mut |_| {},
        ),
        Engine::Classic => {
            turn::apply_match_report(&mut tie.game, tie.second, &home, &away, report)
        }
    }
}

fn playoff_tie(game: &Game) -> KnockoutTie {
    game.league
        .as_ref()
        .unwrap()
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::Playoffs)
        .next()
        .cloned()
        .unwrap()
}

/// One matrix row: the first leg, and the return leg's score after 90 minutes.
struct Row {
    name: &'static str,
    /// A's goals, B's goals in the first leg.
    first_leg: (u8, u8),
    /// B's goals, A's goals in the return leg after 90 minutes.
    regulation: (u8, u8),
    extra_time: bool,
}

const ROWS: [Row; 5] = [
    Row {
        name: "first 2-0, return 2-0: aggregate 2-2",
        first_leg: (2, 0),
        regulation: (2, 0),
        extra_time: true,
    },
    Row {
        name: "first 0-2, return 0-2: the mirror, aggregate 2-2",
        first_leg: (0, 2),
        regulation: (0, 2),
        extra_time: true,
    },
    Row {
        name: "first 1-1, return 0-0: aggregate 1-1",
        first_leg: (1, 1),
        regulation: (0, 0),
        extra_time: true,
    },
    Row {
        name: "first 2-0, return 1-1: A advances on aggregate 3-1",
        first_leg: (2, 0),
        regulation: (1, 1),
        extra_time: false,
    },
    Row {
        name: "first 2-0, return 3-0: B advances on aggregate 3-2",
        first_leg: (2, 0),
        regulation: (3, 0),
        extra_time: false,
    },
];

/// Given the matrix's first legs and return legs, in each engine,
/// When the return leg is played by the production code and its report applied and settled,
/// Then extra time is played exactly when the aggregate is level after 90 minutes, a tie still level
///      has a decisive shootout, a decided tie has none, the match's own score never carries the first
///      leg's goals, and the tie is resolved for the club the rule names.
#[test]
fn a_return_leg_is_decided_on_the_aggregate_in_both_engines() {
    for engine in ENGINES {
        for row in &ROWS {
            let seed = seed_with_regulation(engine, row.regulation);
            let mut tie = tie_game(seed, Some(row.first_leg));
            let report = report_of(engine, &tie.game, tie.second);
            let result = outcome(&report);
            let label = format!("{engine:?} / {} (seed {seed})", row.name);

            assert_eq!(result.extra_time, row.extra_time, "{label}");
            if row.extra_time {
                assert!(report.total_minutes > 90, "{label}: extra time was played");
                // The first leg's goals are not this match's: the score never starts above what
                // happened on the pitch, and a second-leg draw 0-0 stays 0-0 in regulation.
                assert!(
                    result.goals.0 >= row.regulation.0 && result.goals.1 >= row.regulation.1,
                    "{label}: extra time only adds goals ({:?} after {:?})",
                    result.goals,
                    row.regulation
                );
            } else {
                assert_eq!(
                    result.goals, row.regulation,
                    "{label}: no extra time, no new goals"
                );
                assert_eq!(
                    result.penalties, None,
                    "{label}: a decided tie has no shootout"
                );
            }
            let aggregate_level = u16::from(row.first_leg.0) + u16::from(result.goals.1)
                == u16::from(row.first_leg.1) + u16::from(result.goals.0);
            assert_eq!(
                result.penalties.is_some(),
                aggregate_level,
                "{label}: a shootout exactly when the tie is still level"
            );

            finalise(engine, &mut tie, &report);
            let resolution = playoff_tie(&tie.game)
                .resolution
                .unwrap_or_else(|| panic!("{label}: the tie was not resolved"));
            assert_eq!(
                resolution.winner_id,
                expected_winner(&tie, row.first_leg, &result),
                "{label}"
            );
            assert_eq!(
                resolution.decision,
                match (result.penalties.is_some(), result.extra_time) {
                    (true, _) => TieDecision::Penalties,
                    (false, true) => TieDecision::ExtraTime,
                    (false, false) => TieDecision::Aggregate,
                },
                "{label}"
            );
        }
    }
}

/// Given a first leg and a seed whose return leg is level on the aggregate at 90 minutes,
/// When the return leg is played through to its end by each engine for many seeds,
/// Then every tie is resolved, so the bracket can never stop on a level aggregate, and both
///      directions occur: the shootout winner lost the return leg on its own score, and the club
///      that won the return leg lost the shootout. Neither is a mistake of the settlement.
#[test]
fn a_level_aggregate_always_reaches_a_winner_even_against_the_return_leg() {
    for engine in ENGINES {
        let (mut won_leg_lost_tie, mut lost_leg_won_tie, mut shootouts) = (0, 0, 0);
        for seed in 1..=60u64 {
            // The first leg is chosen so that the aggregate is level after this seed's 90 minutes.
            let (b_goals, a_goals) = regulation_table(engine)[seed as usize - 1];
            let first_leg = if b_goals >= a_goals {
                (b_goals - a_goals, 0)
            } else {
                (0, a_goals - b_goals)
            };
            let mut tie = tie_game(seed, Some(first_leg));
            let report = report_of(engine, &tie.game, tie.second);
            let result = outcome(&report);
            assert!(
                result.extra_time,
                "{engine:?} seed {seed}: level at 90, so extra time"
            );
            finalise(engine, &mut tie, &report);
            let resolution = playoff_tie(&tie.game).resolution.unwrap_or_else(|| {
                panic!("{engine:?} seed {seed}: a finished tie was not resolved")
            });
            assert_eq!(
                resolution.winner_id,
                expected_winner(&tie, first_leg, &result),
                "{engine:?} seed {seed}"
            );
            if result.penalties.is_some() {
                shootouts += 1;
                let b_won_leg = result.goals.0 > result.goals.1;
                let a_won_leg = result.goals.1 > result.goals.0;
                if resolution.winner_id == tie.a && b_won_leg {
                    won_leg_lost_tie += 1;
                }
                if resolution.winner_id == tie.b && a_won_leg {
                    lost_leg_won_tie += 1;
                }
            }
        }
        eprintln!(
            "{engine:?}: 60 level aggregates, {shootouts} shootouts; B won the leg and lost the tie \
             {won_leg_lost_tie} times, A won the leg and lost the tie {lost_leg_won_tie} times"
        );
        assert!(
            won_leg_lost_tie > 0 && lost_leg_won_tie > 0,
            "{engine:?}: both directions of 'won the leg, lost the shootout' must be exercised"
        );
    }
}

/// Given a second leg whose first leg was never played,
/// When each production entry point is asked to kick it off,
/// Then every one refuses with the same key, and nothing in the game changes.
#[test]
fn a_return_leg_without_a_played_first_leg_is_never_kicked_off() {
    let tie = tie_game(7, None);
    let before = serde_json::to_string(&tie.game).unwrap();

    let managed = live_match_manager::adapt_spatial_fixture(&tie.game, tie.second)
        .map(|_| ())
        .expect_err("the managed adapter refuses");
    assert_eq!(managed, league_phase::FIRST_LEG_UNPLAYED_ERROR);
    let classic =
        live_match_manager::create_live_match(&tie.game, tie.second, MatchMode::Live, true)
            .map(|_| ())
            .expect_err("the classic session refuses");
    assert_eq!(classic, league_phase::FIRST_LEG_UNPLAYED_ERROR);
    let mut kicked = tie.game.clone();
    let before_kick_off = serde_json::to_string(&kicked).unwrap();
    let error =
        live_match_manager::kick_off_live_match(&mut kicked, tie.second, MatchMode::Live, true)
            .map(|_| ())
            .expect_err("the kick-off (which tops squads up) refuses");
    assert_eq!(error, league_phase::FIRST_LEG_UNPLAYED_ERROR);
    assert_eq!(
        serde_json::to_string(&kicked).unwrap(),
        before_kick_off,
        "a refused kick-off changes nothing, not even the squad top-up"
    );
    let unwatched = live_match_manager::play_unwatched_fixture(&mut kicked, tie.second)
        .map(|_| ())
        .expect_err("the delegated path refuses");
    assert_eq!(unwatched, league_phase::FIRST_LEG_UNPLAYED_ERROR);
    let interactive = crate::interactive_match::InteractiveMatch::start(
        &tie.game,
        crate::interactive_match::FixtureIdentity {
            fixture_index: tie.second,
            competition_id: tie.game.league.as_ref().unwrap().id.clone(),
            fixture_id: tie.game.league.as_ref().unwrap().fixtures[tie.second]
                .id
                .clone(),
        },
        "session",
    )
    .err()
    .expect("the interactive session refuses");
    assert!(format!("{interactive:?}").contains(league_phase::FIRST_LEG_UNPLAYED_ERROR));
    assert_eq!(serde_json::to_string(&tie.game).unwrap(), before);
}

/// Given a first-leg fixture recorded between the wrong clubs (or not completed),
/// Then the aggregate is not trusted: the return leg is refused rather than played on it.
#[test]
fn a_first_leg_that_is_not_the_other_half_of_the_tie_is_not_trusted() {
    let mut swapped = tie_game(7, Some((2, 0)));
    {
        let league = swapped.game.league.as_mut().unwrap();
        let first = &mut league.fixtures[swapped.first];
        std::mem::swap(&mut first.home_team_id, &mut first.away_team_id);
    }
    assert_eq!(
        live_match_manager::adapt_spatial_fixture(&swapped.game, swapped.second)
            .err()
            .as_deref(),
        Some(league_phase::FIRST_LEG_UNPLAYED_ERROR),
        "orientation is checked against the return leg's own sides"
    );
    let mut open = tie_game(7, Some((2, 0)));
    open.game.league.as_mut().unwrap().fixtures[open.first].status = FixtureStatus::Scheduled;
    assert!(live_match_manager::adapt_spatial_fixture(&open.game, open.second).is_err());
}

/// Given a first leg with goals,
/// Then the engine is handed those goals as the tie's prior score (oriented to the return leg's own
///      home and away), through the contract the pinned engine deserialises, and a first leg, a
///      single match and a goalless first leg send nothing, so their input is what it always was.
#[test]
fn the_prior_leg_reaches_the_engine_oriented_to_the_return_leg() {
    let prior = |first_leg: (u8, u8)| {
        let tie = tie_game(3, Some(first_leg));
        let adapted = live_match_manager::adapt_spatial_fixture(&tie.game, tie.second).unwrap();
        // Through JSON into the engine's own type: a pin that does not know the field drops it.
        let json = serde_json::to_string(&adapted.input).unwrap();
        let engine_input = apfm_match_lab::MatchInput::from_json(&json).unwrap();
        (
            adapted.input.config.competition.clone(),
            engine_input.config.competition,
        )
    };
    let (_, engine_side) = prior((2, 0));
    // The return leg's home side is B: B scored 0 in the first leg, A (its away side) scored 2.
    assert_eq!(engine_side.unwrap().prior_leg_goals, Some((0, 2)));
    let (contract, engine_side) = prior((0, 0));
    assert_eq!(
        contract.unwrap().prior_leg_goals,
        None,
        "a goalless first leg is a single match"
    );
    assert_eq!(engine_side.unwrap().prior_leg_goals, None);
    let first_leg_input = {
        let tie = tie_game(3, None);
        live_match_manager::adapt_spatial_fixture(&tie.game, tie.first).unwrap()
    };
    assert!(
        !first_leg_input.input.config.allow_extra_time,
        "a first leg never goes to extra time"
    );
    assert!(first_leg_input.input.config.competition.is_none());
}

/// Given a league fixture drawn at 90 minutes (not a tie),
/// Then it is never extended, and a drawn single-leg final is, at a neutral venue.
#[test]
fn only_a_tie_goes_to_extra_time_and_a_final_is_at_a_neutral_venue() {
    // A league match: no tie around it.
    let tie = tie_game(11, Some((0, 0)));
    let mut plain = tie.game.clone();
    for league in plain.league.iter_mut().chain(plain.competitions.iter_mut()) {
        league.league_phase = None;
        league.rules.format = CompetitionFormat::default();
        league.knockout_rounds.clear();
        league.fixtures[tie.second].competition = FixtureCompetition::League;
    }
    for engine in ENGINES {
        let seed_draw = (1..=200u64)
            .find(|&seed| {
                let mut game = plain.clone();
                game.seed = seed;
                let report = report_of(engine, &game, tie.second);
                report.home_goals == report.away_goals
            })
            .expect("a league match is drawn for some seed");
        let mut game = plain.clone();
        game.seed = seed_draw;
        let report = report_of(engine, &game, tie.second);
        assert!(
            !report.extra_time_played && report.home_penalties.is_none(),
            "{engine:?}"
        );
    }

    // The final: one match, neutral, level at 90 means extra time and then a shootout.
    let mut league = drawn(profiles::champions_league_2026(), 40);
    while league
        .league_phase
        .as_ref()
        .is_some_and(|state| state.ties_of(KnockoutStage::Final).next().is_none())
    {
        let index = league
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
            .expect("the edition reaches its final");
        play(&mut league, index, None);
    }
    let final_tie = league
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::Final)
        .next()
        .cloned()
        .unwrap();
    let index = league
        .fixtures
        .iter()
        .position(|fixture| fixture.id == final_tie.fixture_ids[0])
        .unwrap();
    let (home, away) = (
        league.fixtures[index].home_team_id.clone(),
        league.fixtures[index].away_team_id.clone(),
    );
    assert!(league_phase::is_neutral_venue(
        &league,
        &league.fixtures[index].id
    ));
    for engine in ENGINES {
        let found = (1..=400u64).find_map(|seed| {
            let game = game_around(league.clone(), &away, &home, seed);
            let report = report_of(engine, &game, index);
            (report.extra_time_played && report.home_penalties.is_some()).then_some((seed, report))
        });
        let (seed, report) =
            found.unwrap_or_else(|| panic!("{engine:?}: no final reached penalties"));
        assert_eq!(
            report.home_goals, report.away_goals,
            "{engine:?} seed {seed}"
        );
        assert_ne!(report.home_penalties, report.away_penalties);
    }
    let game = game_around(league.clone(), &away, &home, 1);
    let adapted = live_match_manager::adapt_spatial_fixture(&game, index).unwrap();
    assert_eq!(
        adapted.input.config.home_advantage, 0.0,
        "a final has no home ground"
    );
    assert!(adapted.input.config.allow_extra_time);
    assert!(
        adapted
            .input
            .config
            .competition
            .is_some_and(|rules| rules.shootout)
    );
}

/// Given the shootout-decided return leg,
/// When the report is applied again (a retry, a reopened report), and the rest of the round is played,
/// Then the tie keeps its single resolution, the next round is drawn once with the winner in it,
///      and no fixture is finalised twice.
#[test]
fn a_decided_tie_is_finalised_once_and_feeds_the_next_round_exactly_once() {
    let engine = Engine::Managed;
    let (seed, first_leg) = (1..=60u64)
        .find_map(|seed| {
            let (b, a) = regulation_table(engine)[seed as usize - 1];
            let first_leg = if b >= a { (b - a, 0) } else { (0, a - b) };
            let tie = tie_game(seed, Some(first_leg));
            let report = report_of(engine, &tie.game, tie.second);
            report.home_penalties.is_some().then_some((seed, first_leg))
        })
        .expect("a level aggregate reaches a shootout for some seed");
    let mut tie = tie_game(seed, Some(first_leg));
    let report = report_of(engine, &tie.game, tie.second);
    finalise(engine, &mut tie, &report);
    let resolved = playoff_tie(&tie.game).resolution.clone().unwrap();
    let fixture_after_first_apply =
        serde_json::to_string(&tie.game.league.as_ref().unwrap().fixtures[tie.second]).unwrap();

    // A retry of the same report changes nothing, and in particular applies none of its consequences
    // (statistics, wear, standings, messages) a second time.
    let whole_game = serde_json::to_string(&tie.game).unwrap();
    finalise(engine, &mut tie, &report);
    assert_eq!(
        serde_json::to_string(&tie.game).unwrap(),
        whole_game,
        "a retry must leave the whole game as it was"
    );
    assert_eq!(playoff_tie(&tie.game).resolution.unwrap(), resolved);
    assert_eq!(
        serde_json::to_string(&tie.game.league.as_ref().unwrap().fixtures[tie.second]).unwrap(),
        fixture_after_first_apply
    );

    // The rest of the play-offs, then the round of 16 appears once.
    let league = tie.game.league.as_mut().unwrap();
    while league
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::RoundOf16)
        .next()
        .is_none()
    {
        let index = league
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
            .expect("the round of 16 is drawn when the play-offs end");
        play(league, index, None);
    }
    let state = league.league_phase.as_ref().unwrap();
    let round_of_16: Vec<&KnockoutTie> = state.ties_of(KnockoutStage::RoundOf16).collect();
    assert_eq!(round_of_16.len(), 8);
    let mut fixture_ids: Vec<&String> = round_of_16.iter().flat_map(|t| &t.fixture_ids).collect();
    let count = fixture_ids.len();
    fixture_ids.sort();
    fixture_ids.dedup();
    assert_eq!(
        fixture_ids.len(),
        count,
        "no next-round fixture id is repeated"
    );
    let advancing: Vec<&str> = round_of_16
        .iter()
        .flat_map(|t| [t.seeded_team_id.as_str(), t.unseeded_team_id.as_str()])
        .collect();
    assert!(
        advancing.contains(&resolved.winner_id.as_str()),
        "the winner advances"
    );
    let loser = if resolved.winner_id == tie.a {
        &tie.b
    } else {
        &tie.a
    };
    assert!(!advancing.contains(&loser.as_str()), "the loser does not");
    let fixtures_before = league.fixtures.len();
    league_phase::settle(league);
    league_phase::settle(league);
    assert_eq!(
        league.fixtures.len(),
        fixtures_before,
        "settling again draws nothing new"
    );
}

/// Given a saved competition whose completed return leg is level on aggregate with no shootout,
///       as the managed engine used to leave a second leg after a first leg with goals,
/// Then the tie is reported as stalled, with its identity, and is not given a winner nobody played for.
#[test]
fn a_stalled_tie_from_an_older_save_is_reported_and_never_invented() {
    let mut tie = tie_game(5, Some((2, 0)));
    // The old managed engine played the return leg to 90 with no extra time: B won it 2-0.
    record(&mut tie.game, tie.second, 2, 0);
    league_phase::settle(tie.game.league.as_mut().unwrap());
    let league = tie.game.league.as_ref().unwrap();
    assert!(
        playoff_tie(&tie.game).resolution.is_none(),
        "no winner is invented"
    );
    let stalled = league_phase::stalled_ties(league);
    assert_eq!(stalled.len(), 1);
    assert_eq!(stalled[0].tie_id, playoff_tie(&tie.game).id);
    assert_eq!(stalled[0].fixture_id, league.fixtures[tie.second].id);
    // The deciding match recorded while the first leg never was: nothing can settle it either.
    let mut orphan = tie_game(5, None);
    let deciding = orphan.second;
    record(&mut orphan.game, deciding, 1, 0);
    league_phase::settle(orphan.game.league.as_mut().unwrap());
    assert_eq!(
        league_phase::stalled_ties(orphan.game.league.as_ref().unwrap()).len(),
        1
    );
    // A tie that is only waiting for its return leg is not stalled.
    let waiting = tie_game(5, Some((2, 0)));
    assert!(league_phase::stalled_ties(waiting.game.league.as_ref().unwrap()).is_empty());
}

/// Given a return leg that is level on aggregate after 90 minutes, played by the interactive session,
/// When a checkpoint taken at half-time, and one taken inside extra time, is restored before the rest
///      is played,
/// Then each finishes with exactly the report of the uninterrupted match: the prior score travels
///      in the checkpoint, so the tie is still decided on the aggregate after a save and a reload.
#[test]
fn a_return_leg_resumed_from_a_checkpoint_is_the_match_that_was_not_interrupted() {
    use crate::interactive_match::{
        AdvanceRequest, AdvanceTarget, FixtureIdentity, InteractiveMatch, StopReason,
    };
    fn finish(m: &mut InteractiveMatch) {
        loop {
            let out = m
                .advance(AdvanceRequest {
                    target: AdvanceTarget::ToEnd,
                    stop_at_key_events: false,
                })
                .expect("advances");
            if out.stop == StopReason::Finished {
                return;
            }
            assert_ne!(out.stop, StopReason::Paused);
        }
    }
    /// Plays to `minute`, crossing the half-time and extra-time breaks the session stops at, and
    /// returns where the match stands: the nominal minutes of the period it is in.
    fn until(m: &mut InteractiveMatch, minute: u32) -> u32 {
        for _ in 0..8 {
            let out = m
                .advance(AdvanceRequest {
                    target: AdvanceTarget::ToMinute(minute),
                    stop_at_key_events: false,
                })
                .expect("advances");
            match out.stop {
                StopReason::PeriodBreak => continue,
                StopReason::Reached | StopReason::Finished => {
                    return out.view.clock.period_base_ms / 60_000;
                }
                other => panic!("unexpected stop {other:?}"),
            }
        }
        panic!("minute {minute} was not reached");
    }
    let (mut extra_time, mut shootouts) = (0, 0);
    for seed in 1..=12u64 {
        let probe = tie_game(seed, Some((0, 0)));
        let league = probe.game.league.as_ref().unwrap();
        let identity = FixtureIdentity {
            fixture_index: probe.second,
            competition_id: league.id.clone(),
            fixture_id: league.fixtures[probe.second].id.clone(),
        };
        // The interactive session has computer managers the one-shot run has not, so its own
        // regulation score is read from it: the same fixture as a league match, which never goes on.
        let plain = plain_league_copy(&probe.game, probe.second);
        let mut regulation = InteractiveMatch::start(&plain, identity.clone(), "session").unwrap();
        finish(&mut regulation);
        let (b, a) = {
            let report = regulation.complete().unwrap();
            (report.home_goals, report.away_goals)
        };
        let first_leg = if b >= a { (b - a, 0) } else { (0, a - b) };
        let tie = tie_game(seed, Some(first_leg));
        let start = || InteractiveMatch::start(&tie.game, identity.clone(), "session").unwrap();

        let mut straight = start();
        finish(&mut straight);
        let expected = serde_json::to_value(straight.complete().unwrap()).unwrap();
        let report = straight.complete().unwrap().clone();
        assert!(
            report.extra_time_played,
            "seed {seed}: level on aggregate at 90"
        );
        extra_time += 1;
        shootouts += usize::from(report.home_penalties.is_some());

        // 46' is half-time or just after it (a long first half is still in stoppage); 100' is inside the
        // first period of extra time, whose nominal minutes begin at 90.
        for (minute, period_base_at_least) in [(46, 0), (100, 90)] {
            let mut resumed = start();
            let base = until(&mut resumed, minute);
            assert!(
                base >= period_base_at_least,
                "seed {seed}: the checkpoint at minute {minute} must be in a period that began at or \
                 after minute {period_base_at_least} (it is in one that began at {base})"
            );
            let mut resumed = InteractiveMatch::restore(resumed.checkpoint().expect("checkpoint"))
                .expect("restores");
            finish(&mut resumed);
            assert_eq!(
                serde_json::to_value(resumed.complete().unwrap()).unwrap(),
                expected,
                "seed {seed}: resumed at minute {minute} is not the match that was not interrupted"
            );
        }
    }
    assert!(
        extra_time > 0 && shootouts > 0,
        "the seeds must reach extra time and a shootout"
    );
}

/// Given a return leg whose own club has too few players to field a side,
/// When the first leg was never recorded, and again when it was,
/// Then the kick-off with its squad top-up changes the game only in the second case: the refusal
///      comes before the top-up, so a refused kick-off has not signed anyone.
#[test]
fn a_refused_kick_off_does_not_top_the_squad_up() {
    let shorten = |tie: &mut TieGame| {
        let b = tie.b.clone();
        let mut dropped = 0;
        tie.game.players.retain(|player| {
            let drop = player.team_id.as_deref() == Some(b.as_str()) && dropped < 8;
            dropped += usize::from(drop);
            !drop
        });
    };
    let mut refused = tie_game(3, None);
    shorten(&mut refused);
    let before = serde_json::to_string(&refused.game).unwrap();
    let error = live_match_manager::kick_off_live_match(
        &mut refused.game,
        refused.second,
        MatchMode::Live,
        true,
    );
    assert_eq!(
        error.map(|_| ()),
        Err(league_phase::FIRST_LEG_UNPLAYED_ERROR.to_string())
    );
    assert_eq!(
        serde_json::to_string(&refused.game).unwrap(),
        before,
        "nothing was signed"
    );

    let mut allowed = tie_game(3, Some((1, 0)));
    shorten(&mut allowed);
    let before = serde_json::to_string(&allowed.game).unwrap();
    let outcome = live_match_manager::kick_off_live_match(
        &mut allowed.game,
        allowed.second,
        MatchMode::Live,
        true,
    );
    assert!(outcome.is_ok(), "a played first leg kicks off");
    assert_ne!(
        serde_json::to_string(&allowed.game).unwrap(),
        before,
        "control: with a short squad the kick-off does top it up, so the refusal test above can tell"
    );
}

/// Removes every `key` from `value`, wherever it nests, and says how many it removed.
fn strip_key(value: &mut serde_json::Value, key: &str) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let removed = usize::from(map.remove(key).is_some());
            removed
                + map
                    .values_mut()
                    .map(|inner| strip_key(inner, key))
                    .sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(|i| strip_key(i, key)).sum(),
        _ => 0,
    }
}

/// A return leg started in the interactive session and played to the break after the first half,
/// stored the way a save stores it.
fn stored_return_leg(first_leg: (u8, u8)) -> (TieGame, String) {
    use crate::interactive_match::{
        AdvanceRequest, AdvanceTarget, FixtureIdentity, InteractiveMatch, saved,
    };
    let tie = tie_game(5, Some(first_leg));
    let league = tie.game.league.as_ref().unwrap();
    let identity = FixtureIdentity {
        fixture_index: tie.second,
        competition_id: league.id.clone(),
        fixture_id: league.fixtures[tie.second].id.clone(),
    };
    let mut live = InteractiveMatch::start(&tie.game, identity, "session").unwrap();
    live.advance(AdvanceRequest {
        target: AdvanceTarget::ToMinute(46),
        stop_at_key_events: false,
    })
    .expect("plays to half-time");
    let baselines = saved::RoundBaselines {
        round_matchday: 0,
        round_previous_standings: Vec::new(),
        league_round_context: None,
    };
    let text = saved::encode(&live, baselines).expect("encodes");
    (tie, text)
}

/// Given a return leg stored at half-time by a build that did not decide ties on the aggregate (its
///      checkpoint has no earlier-leg score), over a first leg of 2-0 for either club,
/// When it is checked against the career's bracket,
/// Then it still decodes and replays (the engine's own guards pass, which is the gap), and it is
///      refused: resuming it would finish a level tie with no winner.
///
/// Provenance: the payload is this build's own encoder output for the return leg with the one field
/// the earlier engine pin (ca04f05d) never wrote removed (`TieRules::prior_leg_goals` is skipped when
/// absent), so it is the byte layout those builds stored.
#[test]
fn a_return_leg_stored_without_the_aggregate_is_refused_whichever_club_won_the_first_leg() {
    use crate::interactive_match::saved::{self, RestoreProblem};
    for first_leg in [(2, 0), (0, 2)] {
        let (tie, text) = stored_return_leg(first_leg);
        let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
        // Held twice: in the controller's input and in the engine session's.
        assert_eq!(strip_key(&mut value, "prior_leg_goals"), 2, "{first_leg:?}");
        let (_, legacy) = saved::decode(&value.to_string())
            .expect("the engine alone cannot tell the checkpoint is out of date");
        assert_eq!(
            saved::check_against_career(&legacy, &tie.game),
            Err(RestoreProblem::RulesChanged),
            "first leg {first_leg:?}"
        );
    }
}

/// Given a return leg stored by this build over a first leg of 2-0, in either orientation,
/// When it is checked against the same bracket,
/// Then it is accepted; checked against a bracket whose first leg is another score, the other way
///      round, or unrecorded, it is refused.
#[test]
fn a_current_return_leg_is_accepted_only_by_the_bracket_it_was_started_in() {
    use crate::interactive_match::saved::{self, RestoreProblem};
    for first_leg in [(2, 0), (0, 2)] {
        let (tie, text) = stored_return_leg(first_leg);
        let (_, current) = saved::decode(&text).expect("decodes");
        assert_eq!(saved::check_against_career(&current, &tie.game), Ok(()));
        let mirrored = (first_leg.1, first_leg.0);
        for (other, expected) in [
            (Some((3, 0)), Err(RestoreProblem::RulesChanged)),
            (Some(mirrored), Err(RestoreProblem::RulesChanged)),
            (Some((0, 0)), Err(RestoreProblem::RulesChanged)),
            (None, Err(RestoreProblem::Unusable)),
        ] {
            let elsewhere = tie_game(5, other);
            assert_eq!(
                saved::check_against_career(&current, &elsewhere.game),
                expected,
                "stored over {first_leg:?}, bracket has {other:?}"
            );
        }
    }
}

/// Given a return leg over a goalless first leg stored by a build that sent no aggregate,
/// When it is checked against the bracket,
/// Then it is accepted: with nothing to add, the old rules and the aggregate rules are the same
///      match; and its resumed report is the report of the match that was not interrupted.
#[test]
fn a_legacy_return_leg_over_a_goalless_first_leg_still_resumes() {
    use crate::interactive_match::{AdvanceRequest, AdvanceTarget, StopReason, saved};
    let (tie, text) = stored_return_leg((0, 0));
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        strip_key(&mut value, "prior_leg_goals"),
        0,
        "a goalless first leg is never sent, so this is what an old build stored"
    );
    let (_, mut resumed) = saved::decode(&text).expect("decodes");
    assert_eq!(saved::check_against_career(&resumed, &tie.game), Ok(()));
    loop {
        let out = resumed
            .advance(AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            })
            .expect("advances");
        if out.stop == StopReason::Finished {
            break;
        }
    }
    let straight = report_of(Engine::Managed, &tie.game, tie.second);
    assert_eq!(
        (
            resumed.complete().unwrap().home_goals,
            resumed.complete().unwrap().away_goals
        ),
        (straight.home_goals, straight.away_goals)
    );
}

/// Given a report of a return leg that is level on the aggregate,
/// When the report has a winning shootout, none, or a shootout that ends level,
/// Then only the first decides the tie; a report that leaves the tie won on goals needs no shootout.
#[test]
fn only_a_decided_report_passes_the_tie_check() {
    use crate::competition_flow::report_decides_its_tie;
    let (tie, report) = (1..40u64)
        .find_map(|seed| {
            let tie = tie_game(seed, Some((0, 0)));
            let report = report_of(Engine::Managed, &tie.game, tie.second);
            report.home_penalties.is_some().then_some((tie, report))
        })
        .expect("a seed goes to a shootout");
    let league = tie.game.league.as_ref().unwrap();
    let fixture = &league.fixtures[tie.second].id;
    assert!(report_decides_its_tie(league, fixture, &report));

    let mut without = report.clone();
    (without.home_penalties, without.away_penalties) = (None, None);
    assert!(!report_decides_its_tie(league, fixture, &without));

    let mut level = report.clone();
    (level.home_penalties, level.away_penalties) = (Some(4), Some(4));
    assert!(!report_decides_its_tie(league, fixture, &level));

    let mut half = report.clone();
    half.away_penalties = None;
    assert!(!report_decides_its_tie(league, fixture, &half));

    // The same match over a first leg that A won by two goals is not level: no shootout is asked.
    let ahead = tie_game(
        (1..40u64)
            .find(|seed| {
                let t = tie_game(*seed, Some((0, 0)));
                report_of(Engine::Managed, &t.game, t.second)
                    .home_penalties
                    .is_some()
            })
            .unwrap(),
        Some((0, 9)),
    );
    let report = {
        let mut r = without.clone();
        r.home_goals = 0;
        r.away_goals = 0;
        r
    };
    let league = ahead.game.league.as_ref().unwrap();
    assert!(report_decides_its_tie(
        league,
        &league.fixtures[ahead.second].id,
        &report
    ));
}
