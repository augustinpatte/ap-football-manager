//! Scenario tests for the match analysis: it agrees with the stored result, says what was not
//! recorded, and keeps observations, readings and suggestions apart.

use domain::league::{
    CompactMatchEvent, CompactMatchReport, CompactTeamMatchStats, Fixture, FixtureCompetition,
    FixtureStatus, GoalEvent, League, MatchResult,
};
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};

use super::*;
use crate::game::Game;

fn event(minute: u8, kind: &str, side: &str, player: &str) -> CompactMatchEvent {
    CompactMatchEvent {
        minute,
        event_type: kind.into(),
        side: side.into(),
        player_id: Some(player.into()),
        secondary_player_id: None,
        own_goal_by: None,
    }
}

fn team_stats(shots: u16, on: u16, possession: u8) -> CompactTeamMatchStats {
    CompactTeamMatchStats {
        possession_pct: possession,
        shots,
        shots_on_target: on,
        fouls: 9,
        corners: 4,
        yellow_cards: 0,
        red_cards: 0,
    }
}

fn line(team: &str, day: u32, goals: (u8, u8), shots: (u16, u16)) -> TeamMatchStatsRecord {
    TeamMatchStatsRecord {
        coverage: Default::default(),
        fixture_id: if day == 20 {
            "match".into()
        } else {
            format!("{team}-{day}")
        },
        season: 2026,
        matchday: day,
        date: format!("2026-09-{day:02}"),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        team_id: team.into(),
        opponent_team_id: "x".into(),
        home_team_id: if day == 20 {
            "mine".into()
        } else {
            team.into()
        },
        away_team_id: if day == 20 { "them".into() } else { "x".into() },
        goals_for: goals.0,
        goals_against: goals.1,
        possession_pct: 50,
        shots: shots.0,
        shots_on_target: shots.1,
        passes_completed: 80,
        passes_attempted: 100,
        tackles_won: 10,
        interceptions: 5,
        fouls_committed: 9,
        yellow_cards: 0,
        red_cards: 0,
    }
}

/// "mine" lost 1–3 at home to "them" on the 20th: ten shots on target of eighteen against three of
/// five, a red card for mine at 60 and two goals against after it, the last in the 89th minute.
fn game(with_report: bool) -> (Game, Vec<TeamMatchStatsRecord>) {
    let mut game = crate::test_support::empty_game();
    game.manager.hire("mine".into());
    let events = vec![
        event(10, "Goal", "Away", "t9"),
        event(30, "Goal", "Home", "m9"),
        event(60, "RedCard", "Home", "m4"),
        event(70, "Goal", "Away", "t9"),
        event(89, "Goal", "Away", "t7"),
    ];
    let scorers = |side: &str| {
        events
            .iter()
            .filter(|e| e.side == side && e.event_type == "Goal")
            .map(|e| GoalEvent {
                player_id: e.player_id.clone().unwrap(),
                minute: e.minute,
            })
            .collect::<Vec<_>>()
    };
    let result = MatchResult {
        home_goals: 1,
        away_goals: 3,
        home_scorers: scorers("Home"),
        away_scorers: scorers("Away"),
        report: with_report.then(|| CompactMatchReport {
            total_minutes: 93,
            extra_time_played: Some(false),
            home_stats: team_stats(18, 10, 62),
            away_stats: team_stats(5, 3, 38),
            events,
            player_ratings: Default::default(),
        }),
        home_penalties: None,
        away_penalties: None,
    };
    let mut league = League {
        id: "L1".into(),
        season: 2026,
        ..League::default()
    };
    league.fixtures.push(Fixture {
        id: "match".into(),
        competition_id: "L1".into(),
        date: "2026-09-20".into(),
        home_team_id: "mine".into(),
        away_team_id: "them".into(),
        competition: FixtureCompetition::League,
        status: FixtureStatus::Completed,
        result: Some(result),
        ..Fixture::default()
    });
    game.competitions = vec![league];
    let mut lines: Vec<TeamMatchStatsRecord> =
        (1..=6).map(|d| line("mine", d, (3, 0), (10, 6))).collect();
    let mut home = line("mine", 20, (1, 3), (18, 10));
    home.possession_pct = 62;
    let mut away = line("them", 20, (3, 1), (5, 3));
    away.possession_pct = 38;
    lines.push(home);
    lines.push(away);
    (game, lines)
}

fn keys(review: &MatchReview, kind: InsightKind) -> Vec<&str> {
    review
        .insights
        .iter()
        .filter(|i| i.kind == kind)
        .map(|i| i.key.as_str())
        .collect()
}

/// Given a match stored as 1–3 with its timeline
/// Then the analysis says 1–3, its goal moments add up to it on each side, and nothing disagrees
///   with the result.
#[test]
fn the_analysis_agrees_with_the_stored_result() {
    let (game, lines) = game(true);
    let review = review_of(&game, &lines, &[], "match").unwrap();
    assert_eq!((review.home.goals, review.away.goals), (1, 3));
    let goals = |home: bool| {
        review
            .moments
            .iter()
            .filter(|m| m.home == home && is_goal(&m.event))
            .count()
    };
    assert_eq!((goals(true), goals(false)), (1, 3));
    assert_eq!(review.timeline, Timeline::Full);
    assert_eq!(review.manager_home, Some(true));
}

/// Given a second yellow in the timeline that the reported totals do not count as a red card
/// Then the table counts the dismissal it reports beside it, once per player.
#[test]
fn a_second_yellow_is_a_dismissal_in_the_figures_too() {
    let (mut game, mut lines) = game(true);
    let report = game.competitions[0].fixtures[0]
        .result
        .as_mut()
        .and_then(|r| r.report.as_mut())
        .unwrap();
    report.events = vec![
        event(24, "YellowCard", "Away", "t4"),
        event(37, "SecondYellow", "Away", "t4"),
        event(37, "RedCard", "Away", "t4"),
    ];
    report.away_stats.red_cards = 0;
    for line in &mut lines {
        line.red_cards = 0;
    }

    let review = review_of(&game, &lines, &[], "match").unwrap();

    assert_eq!(review.away.red_cards, Some(1));
    assert_eq!(review.home.red_cards, Some(0));
}

/// Given the side with far more shots on target lost, after a red card with goals following it
/// Then the shot count is read against the result, the order of the card and the goals is stated as
///   order and not cause, and the manager is offered at most three optional things.
#[test]
fn readings_are_cautious_and_suggestions_are_the_manager_s_only() {
    let (game, lines) = game(true);
    let review = review_of(&game, &lines, &[], "match").unwrap();
    let red = review.insights.iter().find(|i| i.key == "redCard").unwrap();
    assert_eq!(
        (red.kind, red.params["after"].as_str()),
        (InsightKind::Observation, "2")
    );
    let readings = keys(&review, InsightKind::Interpretation);
    assert!(readings.contains(&"againstShotCount") && readings.contains(&"orderNotCause"));
    let offered = keys(&review, InsightKind::Suggestion);
    assert_eq!(offered, ["discipline", "reviewFinishing", "doNotOverreact"]);
}

/// Given six earlier matches converting half their shots on target into three goals each
/// Then one of eighteen is said to be below the usual, over those six matches, and not below a
///   usual taken from this match or a later one.
#[test]
fn the_usual_is_the_matches_before_this_one() {
    let (game, mut lines) = game(true);
    lines.push(line("mine", 27, (0, 0), (40, 0)));
    let review = review_of(&game, &lines, &[], "match").unwrap();
    let below = review
        .insights
        .iter()
        .find(|i| i.key == "conversionBelow")
        .unwrap();
    assert_eq!(below.sample, Some(6));
    assert_eq!(review.home.usual_shots, Some(10.0));
}

/// Given the same match with no stored report and no recorded line
/// Then only the goals and their scorers are shown, figures are absent rather than zero, and the
///   analysis says the match was not measured.
#[test]
fn what_was_not_recorded_is_said_not_invented() {
    let (game, _) = game(false);
    let review = review_of(&game, &[], &[], "match").unwrap();
    assert_eq!(review.timeline, Timeline::GoalsOnly);
    assert_eq!(review.moments.len(), 4);
    assert!(!review.measured && review.home.shots.is_none() && review.away.possession.is_none());
    assert!(review.home.yellow_cards.is_none());
    assert_eq!(keys(&review, InsightKind::Observation)[0], "notMeasured");
}

/// Given marks of the players, one of them with two goals
/// Then the two-goal scorer and the best mark of a side are observed.
#[test]
fn standout_performances_are_observed() {
    let (game, lines) = game(true);
    let mark = |player: &str, team: &str, goals: u8, rating: f32| PlayerMatchStatsRecord {
        fixture_id: "match".into(),
        season: 2026,
        matchday: 20,
        date: "2026-09-20".into(),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        player_id: player.into(),
        team_id: team.into(),
        opponent_team_id: "x".into(),
        home_team_id: "mine".into(),
        away_team_id: "them".into(),
        home_goals: 1,
        away_goals: 3,
        minutes_played: 90,
        goals,
        assists: 0,
        shots: 0,
        shots_on_target: 0,
        passes_completed: 0,
        passes_attempted: 0,
        tackles_won: 0,
        interceptions: 0,
        fouls_committed: 0,
        yellow_cards: 0,
        red_cards: 0,
        rating,
    };
    let marks = [mark("t9", "them", 2, 8.6), mark("m9", "mine", 1, 6.9)];
    let review = review_of(&game, &lines, &marks, "match").unwrap();
    let observed = keys(&review, InsightKind::Observation);
    assert!(observed.contains(&"brace") && observed.contains(&"standout"));
    assert_eq!(review.marks[0].player_id, "t9");
    assert!(!review.marks[0].home);
}

/// Given a fixture not yet played, or one nothing holds
/// Then there is no analysis.
#[test]
fn nothing_is_analysed_before_it_is_played() {
    let (mut game, _) = game(true);
    game.competitions[0].fixtures[0].result = None;
    assert!(review_of(&game, &[], &[], "match").is_none());
    assert!(review_of(&game, &[], &[], "unknown").is_none());
}

/// Given, beside the six earlier matches, a friendly, a match of last season and one nobody
///   measured, each with shot counts that would move an average
/// Then the usual is still over the six.
#[test]
fn the_usual_counts_only_measured_competitive_matches_of_the_season() {
    let (game, mut lines) = game(true);
    let mut friendly = line("mine", 7, (0, 0), (40, 1));
    friendly.competition = FixtureCompetition::Friendly;
    friendly.fixture_id = "friendly".into();
    let mut last_season = line("mine", 8, (0, 0), (40, 1));
    last_season.season = 2025;
    last_season.fixture_id = "old".into();
    let mut unmeasured = line("mine", 9, (5, 0), (0, 0));
    unmeasured.fixture_id = "dormant".into();
    unmeasured.passes_attempted = 0;
    unmeasured.tackles_won = 0;
    unmeasured.interceptions = 0;
    unmeasured.fouls_committed = 0;
    lines.extend([friendly, last_season, unmeasured]);
    let review = review_of(&game, &lines, &[], "match").unwrap();
    assert_eq!(
        (review.home.usual_matches, review.home.usual_shots),
        (6, Some(10.0))
    );
    assert_eq!(review.home.usual_conversion, Some(0.3));
}

/// Given a match known only from its recorded lines (no fixture is held any more), the away
///   side's line read first
/// Then the score is still home first.
#[test]
fn a_match_known_only_from_its_lines_keeps_home_and_away() {
    let mut game = crate::test_support::empty_game();
    game.manager.hire("mine".into());
    let mut away = line("them", 20, (3, 1), (5, 3));
    away.fixture_id = "match".into();
    let mut home = line("mine", 20, (1, 3), (18, 10));
    home.fixture_id = "match".into();
    let review = review_of(&game, &[away, home], &[], "match").unwrap();
    assert_eq!(review.home.team_id, "mine");
    assert_eq!((review.home.goals, review.away.goals), (1, 3));
    assert_eq!(review.timeline, Timeline::None);
}

/// Given a friendly, which belongs to no competition of the world
/// When its analysis is read
/// Then it says it was a friendly, so that the page does not report a competition that is gone.
#[test]
fn a_friendly_is_analysed_as_a_friendly() {
    let (mut game, lines) = game(true);
    let fixture = &mut game.competitions[0].fixtures[0];
    fixture.competition = FixtureCompetition::Friendly;
    fixture.competition_id = String::new();
    let review = review_of(&game, &lines, &[], "match").unwrap();
    assert_eq!(review.competition, FixtureCompetition::Friendly);
}

/// Given a talk before this match recorded as reaching it, and one recorded before talks reached
/// any pitch
/// Then only the first is mentioned, with how it was taken, and nothing about the result.
#[test]
fn only_a_talk_that_reached_the_match_is_mentioned() {
    use domain::interactions::{
        InteractionKind, InteractionRecord, MatchEffect, Reaction, ReactionBand,
    };
    let (mut game, lines) = game(true);
    let competition = game.competitions[0].id.clone();
    let record = |kind: InteractionKind, effect| InteractionRecord {
        key: format!("{}:{competition}:match", kind.tag()),
        club_id: "mine".into(),
        kind,
        date: "2026-09-01".into(),
        trigger: String::new(),
        choices: vec![],
        skipped: false,
        reactions: [
            ReactionBand::Positive,
            ReactionBand::Positive,
            ReactionBand::Negative,
        ]
        .into_iter()
        .map(|band| Reaction {
            player_id: "m1".into(),
            player_name: "M1".into(),
            band,
        })
        .collect(),
        mood: 0,
        match_effect: effect,
    };
    game.interactions.record(record(
        InteractionKind::PreMatchTalk,
        Some(MatchEffect::WholeMatch),
    ));
    game.interactions
        .record(record(InteractionKind::HalfTimeTalk, None));

    let review = review_of(&game, &lines, &[], "match").unwrap();

    let first = &review.insights[0];
    assert_eq!(first.key, "talkBefore");
    assert_eq!(
        (
            first.params["positive"].as_str(),
            first.params["negative"].as_str()
        ),
        ("2", "1")
    );
    assert!(!review.insights.iter().any(|i| i.key == "talkAtHalfTime"));
}

/// Given a side for which the engine counted no tackle
/// Then its tackles are not measured, and the other side's are given.
#[test]
fn a_side_without_counted_tackles_reads_as_not_measured() {
    let (game, mut lines) = game(true);
    lines
        .iter_mut()
        .find(|l| l.fixture_id == "match" && l.team_id == "mine")
        .expect("our line")
        .tackles_won = 0;

    let review = review_of(&game, &lines, &[], "match").expect("a review");

    assert_eq!(review.home.tackles_won, None);
    assert_eq!(review.away.tackles_won, Some(10));
}
