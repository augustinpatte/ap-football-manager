//! Scenario tests for the opponent report: only what was known before kickoff, and only what is
//! public.

use chrono::{TimeZone, Utc};
use domain::league::{
    CompactMatchEvent, CompactMatchReport, CompactTeamMatchStats, Fixture, FixtureCompetition,
    FixtureStatus, League, MatchResult,
};
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};

use super::*;
use crate::game::Game;

fn line(team: &str, day: u32, score: (u8, u8)) -> TeamMatchStatsRecord {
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
        goals_for: score.0,
        goals_against: score.1,
        possession_pct: 50,
        shots: 10,
        shots_on_target: 5,
        passes_completed: 80,
        passes_attempted: 100,
        tackles_won: 10,
        interceptions: 5,
        fouls_committed: 8,
        yellow_cards: 0,
        red_cards: 0,
    }
}

fn goal(side: &str, minute: u8) -> CompactMatchEvent {
    CompactMatchEvent {
        minute,
        event_type: "Goal".into(),
        side: side.into(),
        player_id: None,
        secondary_player_id: None,
        own_goal_by: None,
    }
}

fn played(id: &str, home: &str, events: Vec<CompactMatchEvent>) -> Fixture {
    let stats = CompactTeamMatchStats {
        possession_pct: 50,
        shots: 10,
        shots_on_target: 5,
        fouls: 8,
        corners: 3,
        yellow_cards: 0,
        red_cards: 0,
    };
    Fixture {
        id: id.into(),
        home_team_id: home.into(),
        away_team_id: "other".into(),
        competition: FixtureCompetition::League,
        status: FixtureStatus::Completed,
        result: Some(MatchResult {
            home_goals: 0,
            away_goals: 0,
            home_scorers: Vec::new(),
            away_scorers: Vec::new(),
            report: Some(CompactMatchReport {
                total_minutes: 90,
                extra_time_played: Some(false),
                home_stats: stats.clone(),
                away_stats: stats,
                events,
                player_ratings: Default::default(),
            }),
            home_penalties: None,
            away_penalties: None,
        }),
        ..Fixture::default()
    }
}

fn team(id: &str) -> domain::team::Team {
    domain::team::Team::new(
        id.into(),
        id.into(),
        id.into(),
        "England".into(),
        "City".into(),
        "Ground".into(),
        10_000,
    )
}

/// The manager ("mine") plays "them" at home on 20 September; today is the 15th.
fn game() -> Game {
    let mut game = crate::test_support::empty_game();
    game.clock = crate::clock::GameClock::new(Utc.with_ymd_and_hms(2026, 9, 15, 12, 0, 0).unwrap());
    game.manager.hire("mine".into());
    game.season_context.season_start = Some("2026-08-01".into());
    game.teams = vec![team("mine"), team("them")];
    let mut league = League {
        id: "L1".into(),
        season: 2026,
        ..League::default()
    };
    league.fixtures.push(Fixture {
        id: "next".into(),
        competition_id: "L1".into(),
        date: "2026-09-20".into(),
        home_team_id: "mine".into(),
        away_team_id: "them".into(),
        competition: FixtureCompetition::League,
        status: FixtureStatus::Scheduled,
        ..Fixture::default()
    });
    game.competitions = vec![league];
    game
}

fn scorer_line(player: &str, day: u32, goals: u8) -> PlayerMatchStatsRecord {
    PlayerMatchStatsRecord {
        fixture_id: format!("them-{day}"),
        season: 2026,
        matchday: day,
        date: format!("2026-09-{day:02}"),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        player_id: player.into(),
        team_id: "them".into(),
        opponent_team_id: "other".into(),
        home_team_id: "them".into(),
        away_team_id: "other".into(),
        home_goals: goals,
        away_goals: 0,
        minutes_played: 90,
        goals,
        assists: 0,
        shots: goals,
        shots_on_target: goals,
        passes_completed: 8,
        passes_attempted: 10,
        tackles_won: 0,
        interceptions: 0,
        fouls_committed: 0,
        yellow_cards: 0,
        red_cards: 0,
        rating: 7.5,
    }
}

fn report(
    game: &Game,
    lines: &[TeamMatchStatsRecord],
    players: &[PlayerMatchStatsRecord],
) -> OpponentReport {
    report_on(game, lines, players, &CompetitionIndex::default(), "them").expect("a report")
}

/// Given their matches of the 1st to the 5th, and one dated on the fixture's day and after it
/// When the report is read before the match
/// Then only the matches before kickoff are in the form, the season figures and the date.
#[test]
fn nothing_from_kickoff_onwards_is_read() {
    let mut lines: Vec<_> = (1..=5).map(|d| line("them", d, (1, 0))).collect();
    lines.push(line("them", 20, (9, 9)));
    lines.push(line("them", 27, (9, 9)));
    let report = report(&game(), &lines, &[]);
    assert_eq!(report.fixture.as_ref().unwrap().fixture_id, "next");
    assert_eq!(report.as_of, "2026-09-20");
    assert_eq!(report.season.played, 5);
    assert_eq!(report.season.goals_for, 5);
    assert_eq!(report.form.len(), 5);
    assert_eq!(report.form[0].date, "2026-09-05", "newest first");
}

/// Given their last matches' timelines with goals before and after the 75th minute, on both sides
/// Then late goals count from the 75th only, for and against them, over the matches with a
///   timeline, and three late goals conceded become a suggestion.
#[test]
fn late_goals_are_counted_from_the_timelines() {
    let mut game = game();
    game.competitions[0].fixtures.extend([
        played(
            "them-1",
            "them",
            vec![goal("Away", 76), goal("Away", 90), goal("Home", 74)],
        ),
        played("them-2", "them", vec![goal("Away", 75), goal("Home", 88)]),
    ]);
    let lines: Vec<_> = (1..=5).map(|d| line("them", d, (1, 1))).collect();
    let report = report(&game, &lines, &[]);
    assert_eq!(
        (
            report.late_goals_for,
            report.late_goals_against,
            report.timelines
        ),
        (1, 3, 2)
    );
    assert!(
        report
            .suggestions
            .iter()
            .any(|s| s.key == "pressLate" && s.params["count"] == "3" && s.sample == Some(2))
    );
}

/// Given one of their players who scored most of their goals and another who left the club
/// Then the scorer is named with what he did for them, the one who left is not, and an injury is
///   marked rather than hidden.
#[test]
fn dangers_are_those_still_there_and_injuries_show() {
    let mut game = game();
    let mut striker = crate::world::test_fixtures::player_at("striker", "them", "2030-06-30");
    striker.match_name = "Striker".into();
    let mut gone = crate::world::test_fixtures::player_at("gone", "elsewhere", "2030-06-30");
    gone.match_name = "Gone".into();
    game.players = vec![striker, gone];
    let lines: Vec<_> = (1..=5).map(|d| line("them", d, (1, 0))).collect();
    let players: Vec<_> = (1..=5)
        .flat_map(|d| [scorer_line("striker", d, 1), scorer_line("gone", d, 2)])
        .collect();
    let report = report(&game, &lines, &players);
    let names: Vec<&str> = report
        .dangers
        .iter()
        .map(|d| d.player.name.as_str())
        .collect();
    assert_eq!(names, ["Striker"]);
    assert!(!report.dangers[0].injured);
    assert!(report.suggestions.iter().any(|s| s.key == "watchScorer"));
}

/// Given an opponent with almost no recorded match
/// Then the report says little is recorded instead of advising from it.
#[test]
fn with_little_recorded_it_says_so() {
    let report = report(&game(), &[line("them", 1, (5, 0))], &[]);
    let keys: Vec<&str> = report.suggestions.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, ["littleRecorded"]);
    assert_eq!(report.suggestions[0].sample, None, "the count is said once");
}

/// Given six clubs of their league, them with the worst defence
/// Then it is named among their weaknesses, ranked among those six, and a suggestion rests on it;
///   clubs of another league do not move the rank.
#[test]
fn weaknesses_are_read_against_their_own_league() {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(line("them", day, (1, 3)));
        for club in ["b", "c", "d", "e", "f"] {
            lines.push(line(club, day, (1, 1)));
        }
        for club in ["x", "y"] {
            let mut far = line(club, day, (0, 9));
            far.competition_id = "L2".into();
            lines.push(far);
        }
    }
    let report = report(&game(), &lines, &[]);
    assert!(
        report
            .weaknesses
            .contains(&"goalsAgainstPerMatch".to_string())
    );
    let rank = report
        .ranks
        .iter()
        .find(|r| r.metric == "goalsAgainstPerMatch")
        .unwrap();
    assert_eq!((rank.rank, rank.of), (6, 6));
    assert!(
        report
            .suggestions
            .iter()
            .any(|s| s.key == "attackWeakDefence")
    );
    assert!(report.suggestions.len() <= 4);
}

/// Given the report as sent to the screen
/// Then it carries no rating of ability, potential or attribute of anyone.
#[test]
fn nothing_hidden_is_sent() {
    let mut game = game();
    let mut striker = crate::world::test_fixtures::player_at("striker", "them", "2030-06-30");
    striker.match_name = "Striker".into();
    game.players = vec![striker];
    let players = [scorer_line("striker", 1, 1)];
    let report = report(&game, &[line("them", 1, (1, 0))], &players);
    let sent = serde_json::to_string(&report).unwrap();
    for hidden in ["\"ovr\"", "potential", "attributes", "morale", "condition"] {
        assert!(!sent.contains(hidden), "{hidden} in {sent}");
    }
}

/// Given an opponent whose league opened before the manager's season did
/// Then its early matches are part of its season figures.
#[test]
fn an_opponent_s_season_is_its_own_competition_s() {
    let mut game = game();
    game.season_context.season_start = Some("2026-09-04".into());
    let lines: Vec<_> = (1..=5).map(|d| line("them", d, (1, 0))).collect();
    let report = report(&game, &lines, &[]);
    assert_eq!(report.season.played, 5);
}

/// Given peers and a scorer with matches on the day of the fixture, after it and last season
/// When the report is read before the match
/// Then neither their league ranks nor their dangerous players move by a single figure.
#[test]
fn ranks_and_dangers_hold_nothing_from_kickoff_on_or_from_last_season() {
    let mut game = game();
    let mut striker = crate::world::test_fixtures::player_at("striker", "them", "2030-06-30");
    striker.match_name = "Striker".into();
    let mut late = crate::world::test_fixtures::player_at("late", "them", "2030-06-30");
    late.match_name = "Late".into();
    game.players = vec![striker, late];
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(line("them", day, (2, 1)));
        for club in ["b", "c", "d", "e", "f"] {
            lines.push(line(club, day, (1, 1)));
        }
    }
    let players: Vec<_> = (1..=5).map(|d| scorer_line("striker", d, 1)).collect();
    let before = report(&game, &lines, &players);

    let mut more = lines.clone();
    let mut more_players = players.clone();
    for day in [20, 27] {
        for club in ["b", "c", "d", "e", "f"] {
            more.push(line(club, day, (9, 0)));
        }
        more_players.push(scorer_line("late", day, 7));
    }
    // Last season's edition of the same league: its matches are not this season's.
    for day in 1..=5 {
        let mut old = line("b", day, (9, 0));
        old.season = 2025;
        old.date = format!("2025-09-{day:02}");
        more.push(old);
        let mut old = line("them", day, (0, 9));
        old.season = 2025;
        old.date = format!("2025-09-{day:02}");
        old.fixture_id = format!("old-{day}");
        more.push(old);
        let mut scored = scorer_line("late", day, 7);
        scored.season = 2025;
        scored.date = format!("2025-09-{day:02}");
        more_players.push(scored);
    }
    let after = report(&game, &more, &more_players);

    assert_eq!(after.ranks, before.ranks);
    assert!(!before.ranks.is_empty());
    assert_eq!(after.dangers, before.dangers);
    assert_eq!(after.season, before.season);
    assert_eq!(after.dangers.len(), 1);
}

/// Given an opponent weak away from home, met at their end of a fixture that is on neutral ground
/// Then the report says the ground is neutral and draws nothing from either side's home record.
#[test]
fn a_neutral_final_reads_no_venue_record() {
    let mut game = game();
    let lines: Vec<_> = (1..=5)
        .map(|d| {
            let mut l = line("them", d, (0, 2));
            l.home_team_id = "other".into();
            l.away_team_id = "them".into();
            l
        })
        .collect();
    let at_their_end = report(&game, &lines, &[]);
    assert!(!at_their_end.fixture.as_ref().unwrap().neutral);
    assert!(at_their_end.suggestions.iter().any(|s| s.key == "weakAway"));

    game.competitions[0].league_phase = Some(domain::league_phase::LeaguePhaseState {
        ties: vec![domain::league_phase::KnockoutTie {
            id: "final".into(),
            stage: domain::league_phase::KnockoutStage::Final,
            slot: 0,
            path: 1,
            seeded_team_id: "mine".into(),
            unseeded_team_id: "them".into(),
            fixture_ids: vec!["next".into()],
            resolution: None,
        }],
        ..Default::default()
    });
    let neutral = report(&game, &lines, &[]);
    assert!(neutral.fixture.as_ref().unwrap().neutral);
    assert!(!neutral.suggestions.iter().any(|s| s.key == "weakAway"));
}
