//! Scenario tests for the players' table: whose matches are whose, what is measured, who is
//! compared with whom.

use domain::league::FixtureCompetition;
use domain::player::Position;
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};

use super::*;
use crate::game::Game;

/// One player's line in a match of "club" (or `team`) against "other", 90 minutes, rated 7, with
/// two shots, one on target, 8 of 10 passes, three tackles and one interception.
fn line(player: &str, team: &str, day: u32) -> PlayerMatchStatsRecord {
    PlayerMatchStatsRecord {
        fixture_id: format!("{team}-{day}"),
        season: 2026,
        matchday: day,
        date: format!("2026-09-{day:02}"),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        player_id: player.into(),
        team_id: team.into(),
        opponent_team_id: "other".into(),
        home_team_id: team.into(),
        away_team_id: "other".into(),
        home_goals: 1,
        away_goals: 0,
        minutes_played: 90,
        goals: 0,
        assists: 0,
        shots: 2,
        shots_on_target: 1,
        passes_completed: 8,
        passes_attempted: 10,
        tackles_won: 3,
        interceptions: 1,
        fouls_committed: 0,
        yellow_cards: 0,
        red_cards: 0,
        rating: 7.0,
    }
}

/// The team line of the same match, measured unless `dormant`.
fn team_line(team: &str, day: u32, dormant: bool) -> TeamMatchStatsRecord {
    let detail = |v: u16| if dormant { 0 } else { v };
    TeamMatchStatsRecord {
        coverage: Default::default(),
        fixture_id: format!("{team}-{day}"),
        season: 2026,
        matchday: day,
        date: format!("2026-09-{day:02}"),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        team_id: team.into(),
        opponent_team_id: "other".into(),
        home_team_id: team.into(),
        away_team_id: "other".into(),
        goals_for: 1,
        goals_against: 0,
        possession_pct: if dormant { 0 } else { 55 },
        shots: detail(10),
        shots_on_target: detail(5),
        passes_completed: detail(300),
        passes_attempted: detail(400),
        tackles_won: detail(12),
        interceptions: detail(6),
        fouls_committed: detail(9),
        yellow_cards: 0,
        red_cards: 0,
    }
}

fn player(id: &str, position: Position) -> domain::player::Player {
    let mut p = crate::world::test_fixtures::player_at(id, "club", "2030-06-30");
    p.match_name = id.into();
    p.natural_position = position;
    p
}

fn game_with(players: Vec<domain::player::Player>) -> Game {
    let mut game = crate::test_support::empty_game();
    game.players = players;
    game
}

fn ask(team: &str) -> PlayerStatsQuery {
    PlayerStatsQuery {
        team_id: team.into(),
        competition: CompetitionScope::League,
        ..PlayerStatsQuery::default()
    }
}

fn run(
    game: &Game,
    players: &[PlayerMatchStatsRecord],
    teams: &[TeamMatchStatsRecord],
    query: &PlayerStatsQuery,
) -> PlayerStatistics {
    analyse(game, players, teams, &CompetitionIndex::default(), query).expect("an answer")
}

/// Given a player who scored for "old" before moving to "club", and one match for "club" since
/// When each club's table is read
/// Then each holds only the goals scored for it, whatever club he is at now.
#[test]
fn a_transfer_moves_no_figure() {
    let game = game_with(vec![player("mover", Position::Striker)]);
    let mut before = line("mover", "old", 1);
    before.goals = 4;
    let mut after = line("mover", "club", 2);
    after.goals = 1;
    let players = [before, after];
    let teams = [team_line("old", 1, false), team_line("club", 2, false)];
    let here = run(&game, &players, &teams, &ask("club"));
    assert_eq!((here.rows[0].goals, here.rows[0].appearances), (1, 1));
    assert_eq!(here.rows[0].team_ids, ["club"]);
    let there = run(&game, &players, &teams, &ask("old"));
    assert_eq!((there.rows[0].goals, there.rows[0].appearances), (4, 1));
    let competition = run(
        &game,
        &players,
        &teams,
        &PlayerStatsQuery {
            population: Population::Competition,
            ..ask("club")
        },
    );
    assert_eq!(competition.rows[0].goals, 5);
    assert_eq!(competition.rows[0].team_ids, ["old", "club"]);
}

/// Given a retired player and one the game no longer holds at all
/// Then the retiree keeps his name and position and is marked, and the other is listed without a
///   name rather than dropped.
#[test]
fn people_who_left_the_game_keep_their_matches() {
    let mut game = game_with(Vec::new());
    game.retired_players.push(
        serde_json::from_value(serde_json::json!({
            "id": "old-hand", "match_name": "Old Hand", "full_name": "Old Hand",
            "date_of_birth": "1990-01-01", "nationality": "EN", "natural_position": "Defender",
            "weak_foot": 2, "ovr": 70, "potential": 70, "career": [], "movements": [],
            "retired_on": "2027-05-30", "retired_season": 2026,
            "attributes": crate::test_support::uniform_attributes(60)
        }))
        .expect("a retiree"),
    );
    let players = [line("old-hand", "club", 1), line("ghost", "club", 1)];
    let answer = run(
        &game,
        &players,
        &[team_line("club", 1, false)],
        &ask("club"),
    );
    let by_id = |id: &str| answer.rows.iter().find(|r| r.player_id == id).unwrap();
    assert_eq!(by_id("old-hand").name, "Old Hand");
    assert!(by_id("old-hand").retired);
    assert_eq!(by_id("old-hand").position, Some(PositionGroup::Defender));
    assert_eq!(by_id("ghost").name, "");
}

/// Given a match the dormant world played (nothing measured) and a measured one
/// Then the measured figures are over the measured minutes only, and a player with no measured
///   match has no detail at all, not zeros.
#[test]
fn unmeasured_minutes_dilute_nothing() {
    let game = game_with(vec![
        player("both", Position::CenterBack),
        player("dormant", Position::CenterBack),
    ]);
    let mut lines = vec![line("both", "club", 1)];
    let mut unmeasured = line("both", "club", 2);
    unmeasured.tackles_won = 0;
    unmeasured.shots = 0;
    lines.push(unmeasured);
    lines.push(line("dormant", "club", 2));
    let teams = [team_line("club", 1, false), team_line("club", 2, true)];
    let answer = run(&game, &lines, &teams, &ask("club"));
    let by_id = |id: &str| answer.rows.iter().find(|r| r.player_id == id).unwrap();
    assert_eq!(
        (by_id("both").minutes, by_id("both").detail_minutes),
        (180, 90)
    );
    assert_eq!(by_id("both").tackles_won, Some(3));
    assert_eq!(by_id("dormant").detail_minutes, 0);
    assert!(by_id("dormant").tackles_won.is_none() && by_id("dormant").pass_accuracy.is_none());
    assert_eq!((answer.matches, answer.measured_matches), (2, 1));
}

/// Given a match by the managed 2D engine, which counts no tackle and no per-player pass, after a
/// classic one
/// Then those figures are over the classic match alone, while shots are over both: an engine's
///   missing counter is not a player who never tried.
#[test]
fn a_counter_an_engine_does_not_keep_dilutes_nothing() {
    let game = game_with(vec![player("both", Position::CenterBack)]);
    let mut managed = line("both", "club", 2);
    managed.tackles_won = 0;
    managed.passes_attempted = 0;
    managed.passes_completed = 0;
    let lines = [line("both", "club", 1), managed];
    let mut managed_team = team_line("club", 2, false);
    managed_team.tackles_won = 0;
    let answer = run(
        &game,
        &lines,
        &[team_line("club", 1, false), managed_team],
        &ask("club"),
    );
    let row = &answer.rows[0];
    assert_eq!((row.detail_minutes, row.tackle_minutes), (180, 90));
    assert_eq!(row.tackles_won, Some(3));
    assert_eq!(row.shots, Some(4));
    assert_eq!(row.passes_attempted, Some(10));
}

/// Given a player with less than the per-90 minimum and one with more
/// Then only the second has rates.
#[test]
fn a_short_spell_has_no_rate() {
    let game = game_with(vec![
        player("cameo", Position::Striker),
        player("regular", Position::Striker),
    ]);
    let mut cameo = line("cameo", "club", 1);
    cameo.minutes_played = 10;
    cameo.goals = 1;
    let mut lines = vec![cameo];
    for day in 1..=3 {
        let mut l = line("regular", "club", day);
        l.goals = 1;
        lines.push(l);
    }
    let teams: Vec<_> = (1..=3).map(|d| team_line("club", d, false)).collect();
    let answer = run(&game, &lines, &teams, &ask("club"));
    let by_id = |id: &str| answer.rows.iter().find(|r| r.player_id == id).unwrap();
    assert_eq!(by_id("cameo").goals_per_90, None);
    assert_eq!(by_id("regular").goals_per_90, Some(1.0));
}

/// Twelve forwards of L1 with six matches each, forward `n` scoring `n` goals in the first; a
/// goalkeeper; and twelve forwards of another league who all score far more.
fn two_leagues_of_forwards() -> (Game, Vec<PlayerMatchStatsRecord>, Vec<TeamMatchStatsRecord>) {
    let mut people = vec![player("keeper", Position::Goalkeeper)];
    let mut lines = Vec::new();
    for n in 0..12u8 {
        people.push(player(&format!("f{n:02}"), Position::Striker));
        people.push(player(&format!("x{n:02}"), Position::Striker));
        for day in 1..=6 {
            let mut ours = line(&format!("f{n:02}"), "club", day);
            ours.goals = if day == 1 { n } else { 0 };
            lines.push(ours);
            let mut theirs = line(&format!("x{n:02}"), "far", day);
            theirs.competition_id = "L2".into();
            theirs.goals = 9;
            lines.push(theirs);
        }
    }
    for day in 1..=6 {
        lines.push(line("keeper", "club", day));
    }
    let teams = (1..=6)
        .flat_map(|d| [team_line("club", d, false), team_line("far", d, false)])
        .collect();
    (game_with(people), lines, teams)
}

/// Given the two leagues
/// When a forward's percentiles are read
/// Then he is compared with the forwards of his own league only, with the number of them, and the
///   goalkeeper is compared with nobody and on nothing a forward is.
#[test]
fn percentiles_are_read_among_the_same_position_and_competition() {
    let (game, players, teams) = two_leagues_of_forwards();
    let answer = run(&game, &players, &teams, &ask("club"));
    let by_id = |id: &str| answer.rows.iter().find(|r| r.player_id == id).unwrap();
    let goals = |id: &str| {
        by_id(id)
            .percentiles
            .iter()
            .find(|p| p.metric == "goalsPer90")
            .map(|p| (p.percentile, p.peers))
    };
    assert_eq!(goals("f11"), Some((96, 12)));
    assert_eq!(goals("f00"), Some((4, 12)));
    assert!(
        by_id("keeper").percentiles.is_empty(),
        "one goalkeeper is no cohort"
    );
    assert_eq!(answer.cohort.unwrap().competition_id.as_deref(), Some("L1"));
}

/// Given the same table
/// When it is filtered by position and name, sorted and paged
/// Then the total counts every match of the filter, the page is in order, and a missing figure
///   sorts last in both directions.
#[test]
fn filtering_sorting_and_paging() {
    let (game, players, teams) = two_leagues_of_forwards();
    let forwards = PlayerStatsQuery {
        position: Some(PositionGroup::Forward),
        sort: SortKey::Goals,
        limit: 3,
        ..ask("club")
    };
    let answer = run(&game, &players, &teams, &forwards);
    let ids: Vec<&str> = answer.rows.iter().map(|r| r.player_id.as_str()).collect();
    assert_eq!((answer.total, ids), (12, vec!["f11", "f10", "f09"]));
    let next = run(
        &game,
        &players,
        &teams,
        &PlayerStatsQuery {
            offset: 3,
            ..forwards.clone()
        },
    );
    assert_eq!(next.rows[0].player_id, "f08");
    let searched = run(
        &game,
        &players,
        &teams,
        &PlayerStatsQuery {
            search: "F0".into(),
            ascending: true,
            ..forwards
        },
    );
    assert_eq!(
        (searched.total, searched.rows[0].player_id.as_str()),
        (10, "f00")
    );
}

/// Given a player with no rating at all among rated ones
/// Then by rating he is last whichever way the column is turned.
#[test]
fn a_missing_figure_is_never_first() {
    let game = game_with(vec![
        player("rated", Position::Striker),
        player("unrated", Position::Striker),
    ]);
    let mut unrated = line("unrated", "club", 1);
    unrated.rating = 0.0;
    let players = [line("rated", "club", 1), unrated];
    let teams = [team_line("club", 1, false)];
    for ascending in [false, true] {
        let answer = run(
            &game,
            &players,
            &teams,
            &PlayerStatsQuery {
                sort: SortKey::Rating,
                ascending,
                ..ask("club")
            },
        );
        assert_eq!(answer.rows[1].player_id, "unrated", "ascending {ascending}");
    }
}

/// Given the latest season has no line of the club but an earlier one does
/// Then the club's latest season is the default, and the seasons are listed.
#[test]
fn the_default_season_is_the_club_s_own_latest() {
    let game = game_with(vec![player("p", Position::Striker)]);
    let mut old = line("p", "club", 1);
    old.season = 2024;
    let mut elsewhere = line("p", "other", 2);
    elsewhere.season = 2026;
    let answer = run(&game, &[old, elsewhere], &[], &ask("club"));
    assert_eq!(answer.season, 2024);
    assert_eq!(answer.seasons_available, [2024]);
}

/// Given a competition on another calendar, already a season ahead of the club's own
/// When its players are asked for
/// Then its own season is read, not the club's, and the table is not empty.
#[test]
fn a_competition_ahead_of_the_club_s_calendar_is_read_in_its_own_season() {
    let game = game_with(vec![
        player("p", Position::Striker),
        player("q", Position::Striker),
    ]);
    let ours = line("p", "club", 1);
    let mut theirs = line("q", "far", 2);
    theirs.competition_id = "BR".into();
    theirs.season = 2027;
    let answer = run(
        &game,
        &[ours, theirs],
        &[],
        &PlayerStatsQuery {
            population: Population::Competition,
            competition_id: Some("BR".into()),
            ..ask("club")
        },
    );
    assert_eq!(answer.season, 2027);
    assert_eq!(answer.rows.len(), 1);
}
