//! A career that has played under both match engines, and holds a line from before provenance:
//! what the Data Hub's player rows say of a player who appears in all three, through the real
//! recording path and a real save file.
//!
//! The gate world is played, not hand-built: the classic engine's report is recorded as a
//! classic match, the managed engine's as a managed one, and a third is rewritten as the line a
//! save from before provenance holds (no provenance, no tackles).

use domain::league::FixtureCompetition;
use domain::stats::{MatchCoverage, PassFamily, StatsState};
use ofm_core::analysis::players::{PlayerStatsQuery, analyse};
use ofm_core::analysis::{CompetitionIndex, CompetitionScope};
use ofm_core::game::Game;
use ofm_core::live_match_manager::{self, MatchMode};
use ofm_core::spatial_runner;
use season_harness::worlds::WorldSpec;

enum Engine {
    Classic,
    Managed,
}

fn record(game: &Game, index: usize, engine: &Engine) -> StatsState {
    let fixture = &game.league.as_ref().expect("a league").fixtures[index];
    let (home, away) = (fixture.home_team_id.clone(), fixture.away_team_id.clone());
    let (report, coverage) = match engine {
        Engine::Classic => {
            let mut session =
                live_match_manager::create_live_match(game, index, MatchMode::Instant, false)
                    .expect("a classic match");
            session.user_side = None;
            session.run_to_completion();
            (session.match_state.into_report(), MatchCoverage::CLASSIC)
        }
        Engine::Managed => (
            spatial_runner::build_fixture_report(game, index).expect("a managed match"),
            MatchCoverage::SPATIAL,
        ),
    };
    let mut played = game.clone();
    // The gate world's mirror league carries friendlies; these are league matches.
    if let Some(league) = played.league.as_mut() {
        league.fixtures[index].competition = FixtureCompetition::League;
    }
    let mut captured = StatsState::default();
    ofm_core::turn::apply_match_report_measured(
        &mut played,
        index,
        (&home, &away),
        &report,
        coverage,
        &mut |capture| captured.append(capture),
    );
    captured
}

/// Fixtures of the league that one club plays in, in calendar order.
fn fixtures_of(game: &Game, club: &str) -> Vec<usize> {
    game.league
        .as_ref()
        .expect("a league")
        .fixtures
        .iter()
        .enumerate()
        .filter(|(_, f)| f.home_team_id == club || f.away_team_id == club)
        .map(|(i, _)| i)
        .collect()
}

fn query(club: &str) -> PlayerStatsQuery {
    PlayerStatsQuery {
        team_id: club.to_string(),
        competition: CompetitionScope::League,
        ..PlayerStatsQuery::default()
    }
}

/// Given one club's player who played a classic match, a managed match and a match recorded
///       before provenance,
/// When the Data Hub reads his row, before and after a real save and reload,
/// Then he has three definitions with their own minutes and counts and no pooled passing; the
///      same figures are there after the reload; and swapping which engine is called which
///      swaps what is filed where.
#[test]
fn a_player_in_both_engines_and_an_old_line_keeps_three_separate_definitions() {
    let game = WorldSpec::gate(1).build().expect("the world builds");
    let club = game.league.as_ref().unwrap().fixtures[0]
        .home_team_id
        .clone();
    let fixtures = fixtures_of(&game, &club);
    assert!(fixtures.len() >= 3, "the club plays three matches");

    let mut stats = StatsState::default();
    stats.append(record(&game, fixtures[0], &Engine::Classic));
    stats.append(record(&game, fixtures[1], &Engine::Managed));
    let mut legacy = record(&game, fixtures[2], &Engine::Classic);
    for line in &mut legacy.team_matches {
        line.coverage = MatchCoverage::default();
        line.tackles_won = 0;
    }
    stats.append(legacy);

    let read = |game: &Game, stats: &StatsState| {
        analyse(
            game,
            &stats.player_matches,
            &stats.team_matches,
            &CompetitionIndex::default(),
            &query(&club),
        )
        .expect("the club has lines")
    };
    assert!(
        !stats.player_matches.is_empty() && !stats.team_matches.is_empty(),
        "the recording path wrote lines"
    );
    eprintln!(
        "lines: {} players, {} teams; first player line {:?}",
        stats.player_matches.len(),
        stats.team_matches.len(),
        stats.player_matches.first().map(|l| (
            &l.competition,
            &l.competition_id,
            l.season,
            &l.team_id
        ))
    );
    let table = read(&game, &stats);

    // The most-used player: in all three matches (first of the club's players to appear thrice).
    // A player in all three matches who passed in each (the classic engine logs only the passes
    // of a chain of play, so not every player has any).
    let row = table
        .rows
        .iter()
        .find(|r| {
            r.appearances >= 3
                && r.pass_split.len() == 3
                && r.pass_split.iter().all(|s| s.attempted > 0)
        })
        .expect("somebody played all three matches and passed in each definition");
    let families: Vec<&str> = row.pass_split.iter().map(|s| s.family.as_str()).collect();
    assert_eq!(families, ["chain", "spatial", "unknown"], "{row:?}");
    assert_eq!(
        (
            row.passes_completed,
            row.passes_attempted,
            row.pass_accuracy,
            row.pass_family.clone()
        ),
        (None, None, None, None),
        "no pooled passing across definitions"
    );
    // Each definition's attempts equal what the lines of exactly those matches hold.
    for split in &row.pass_split {
        let expected: u32 = stats
            .player_matches
            .iter()
            .filter(|l| l.player_id == row.player_id && l.team_id == club)
            .filter(|l| {
                let side = stats
                    .team_matches
                    .iter()
                    .find(|t| t.fixture_id == l.fixture_id && t.team_id == l.team_id)
                    .expect("a team line for every player line");
                side.coverage.pass_family().label() == split.family
            })
            .map(|l| u32::from(l.passes_attempted))
            .sum();
        assert_eq!(split.attempted, expected, "{} attempts", split.family);
    }
    let attempts: Vec<u32> = row.pass_split.iter().map(|s| s.attempted).collect();
    assert!(
        attempts.iter().all(|a| *a > 0),
        "every definition has passes: {attempts:?}"
    );
    assert!(
        attempts[0] != attempts[1],
        "the two engines count differently, so a mislabel could be seen: {attempts:?}"
    );
    // The managed engine has no tackle event and the old line holds none: only the classic
    // match's tackles are counted, over only its minutes.
    assert!(row.tackle_minutes > 0 && row.tackle_minutes < row.minutes);

    // Through a real save file and back: the same table.
    let dir = tempfile::tempdir().expect("a directory");
    let mut manager = db::save_manager::SaveManager::init(dir.path()).expect("a save manager");
    let id = manager
        .create_save_with_stats(&game, &stats, "mixed")
        .expect("the save is written");
    let reloaded = db::save_manager::SaveManager::init(dir.path())
        .expect("a save manager")
        .load_stats_state(&id)
        .expect("the stats come back");
    let again = read(&game, &reloaded);
    let before: Vec<_> = table
        .rows
        .iter()
        .map(|r| (&r.player_id, &r.pass_split))
        .collect();
    let after: Vec<_> = again
        .rows
        .iter()
        .map(|r| (&r.player_id, &r.pass_split))
        .collect();
    assert_eq!(before, after, "the reloaded career reads the same");
    assert_eq!(
        reloaded
            .team_matches
            .iter()
            .map(|l| l.coverage.pass_family())
            .collect::<Vec<_>>()
            .iter()
            .filter(|f| **f == PassFamily::Unknown)
            .count(),
        stats
            .team_matches
            .iter()
            .filter(|l| l.coverage.pass_family() == PassFamily::Unknown)
            .count(),
        "an old line stays unknown across a save: provenance is never guessed on the way"
    );
    // The fixture used a plain league, so the competition label is the league's.
    assert!(
        stats
            .team_matches
            .iter()
            .all(|l| l.competition == FixtureCompetition::League)
    );
}

/// Given the same three matches with the two engines swapped,
/// Then the definitions follow the engine that played each match, not the order they were
///      recorded in (the negative control of the split on a real recording path).
#[test]
fn swapping_the_engines_swaps_the_definitions_on_the_real_path() {
    let game = WorldSpec::gate(1).build().expect("the world builds");
    let club = game.league.as_ref().unwrap().fixtures[0]
        .home_team_id
        .clone();
    let fixtures = fixtures_of(&game, &club);
    let mut stats = StatsState::default();
    stats.append(record(&game, fixtures[0], &Engine::Managed));
    stats.append(record(&game, fixtures[1], &Engine::Classic));
    let table = analyse(
        &game,
        &stats.player_matches,
        &stats.team_matches,
        &CompetitionIndex::default(),
        &query(&club),
    )
    .expect("lines");
    let row = table
        .rows
        .iter()
        .find(|r| r.appearances >= 2)
        .expect("a regular");
    let first = stats
        .player_matches
        .iter()
        .find(|l| {
            l.player_id == row.player_id
                && l.fixture_id == game.league.as_ref().unwrap().fixtures[fixtures[0]].id
        })
        .map(|l| u32::from(l.passes_attempted))
        .expect("his line in the first match");
    let spatial = row
        .pass_split
        .iter()
        .find(|s| s.family == "spatial")
        .map(|s| s.attempted);
    assert_eq!(
        spatial,
        Some(first),
        "the first match was played by the managed engine here"
    );
}
