//! Scenario tests for the comparison: everyone as far as the club may read him, and no further.

use chrono::{TimeZone, Utc};
use domain::league::{FixtureCompetition, League, StandingEntry};
use domain::stats::PlayerMatchStatsRecord;

use super::*;
use crate::game::Game;

/// Hidden values chosen to be unmistakable if they ever appeared.
fn player(id: &str, club: &str) -> domain::player::Player {
    let mut p = crate::world::test_fixtures::player_at(id, club, "2030-06-30");
    p.match_name = id.into();
    p.attributes = crate::test_support::uniform_attributes(93);
    p.ovr = 87;
    p.potential = 97;
    p.date_of_birth = "2004-01-01".into();
    p
}

fn game() -> Game {
    let mut game = crate::test_support::empty_game();
    game.clock = crate::clock::GameClock::new(Utc.with_ymd_and_hms(2026, 9, 15, 12, 0, 0).unwrap());
    game.manager.hire("mine".into());
    let mut league = League {
        id: "L1".into(),
        season: 2026,
        ..League::default()
    };
    league.standings = vec![StandingEntry::new("mine".into())];
    league.participant_ids = vec!["mine".into()];
    game.competitions = vec![league];
    game.players = vec![player("own", "mine"), player("stranger", "far")];
    game
}

fn ids(of: &[&str]) -> Vec<String> {
    of.iter().map(|s| s.to_string()).collect()
}

/// Given the club's own player and a player nobody at the club has seen
/// When they are compared
/// Then the own one reads exactly with his attributes, the stranger as a public standing with no
///   attribute, report or ceiling, and nowhere is anyone's hidden ceiling.
#[test]
fn a_stranger_gives_away_nothing_hidden() {
    let answer = compare(&game(), &[], &[], &ids(&["own", "stranger"]));
    let (own, stranger) = (&answer[0], &answer[1]);
    assert_eq!(own.familiarity, Familiarity::Own);
    assert_eq!(own.rating, Some(RatingView::Exact { ovr: 87 }));
    assert_eq!(own.attributes.as_ref().unwrap().values["pace"], 93);
    assert_eq!(stranger.familiarity, Familiarity::Unknown);
    assert!(matches!(stranger.rating, Some(RatingView::Standing { .. })));
    assert!(stranger.attributes.is_none() && stranger.report.is_none());
    assert!(stranger.assessed_ceiling.is_none() && stranger.readings.is_empty());
    let sent = serde_json::to_string(&answer).unwrap();
    assert!(!sent.contains("97"), "the hidden ceiling is in {sent}");
    let strangers = serde_json::to_string(stranger).unwrap();
    for hidden in ["87", "93"] {
        assert!(!strangers.contains(hidden), "{hidden} is in {strangers}");
    }
}

/// Given the stranger after a scout's report that gave his attributes
/// Then they are the scout's reading, labelled with its day and out of date if from before the
///   season, never the player's own.
#[test]
fn a_scout_s_reading_is_labelled_as_one() {
    let mut game = game();
    game.season_context.season_start = Some("2026-08-01".into());
    game.scouted_players.push(crate::game::ScoutedPlayer {
        player_id: "stranger".into(),
        scouted_on: "2025-04-01".into(),
        attributes: crate::test_support::uniform_attributes(61),
    });
    let answer = compare(&game, &[], &[], &ids(&["stranger"]));
    let shown = answer[0].attributes.as_ref().unwrap();
    assert_eq!(shown.source, AttributeSource::Scout);
    assert_eq!(shown.values["pace"], 61);
    assert!(shown.out_of_date);
}

fn line(player: &str, date: &str, goals: u8) -> PlayerMatchStatsRecord {
    PlayerMatchStatsRecord {
        fixture_id: date.into(),
        season: 2026,
        matchday: 1,
        date: date.into(),
        competition: FixtureCompetition::League,
        competition_id: "L1".into(),
        player_id: player.into(),
        team_id: "far".into(),
        opponent_team_id: "x".into(),
        home_team_id: "far".into(),
        away_team_id: "x".into(),
        home_goals: goals,
        away_goals: 0,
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
        rating: 7.0,
    }
}

/// Given a retired player, a repeated id, an unknown id and more players than fit
/// Then the retiree is compared on his record alone, each id appears once, the unknown one is left
///   out, the order asked is kept and no more than four come back.
#[test]
fn retirees_repeats_unknowns_and_the_limit() {
    let mut game = game();
    for extra in ["b", "c", "d"] {
        game.players.push(player(extra, "far"));
    }
    game.season_context.season_start = Some("2026-08-01".into());
    game.retired_players.push(
        serde_json::from_value(serde_json::json!({
            "id": "old", "match_name": "Old", "full_name": "Old",
            "date_of_birth": "1990-01-01", "nationality": "EN", "natural_position": "Forward",
            "weak_foot": 2, "ovr": 88, "potential": 97, "career": [], "movements": [],
            "retired_on": "2026-05-30", "retired_season": 2025,
            "attributes": crate::test_support::uniform_attributes(93)
        }))
        .unwrap(),
    );
    let mut last_season = line("stranger", "2026-05-01", 9);
    last_season.season = 2025;
    let lines = [line("stranger", "2026-09-01", 2), last_season];
    let answer = compare(
        &game,
        &lines,
        &[],
        &ids(&["old", "stranger", "stranger", "nobody", "b", "c", "d"]),
    );
    let got: Vec<&str> = answer.iter().map(|p| p.player_id.as_str()).collect();
    assert_eq!(got, ["old", "stranger", "b"]);
    assert!(answer[0].retired && answer[0].rating.is_none() && answer[0].attributes.is_none());
    assert_eq!(
        answer[1].season.as_ref().unwrap().goals,
        2,
        "this season only"
    );
}

/// Given a league that opened months before the manager's own, and last season's edition of it
/// When a player of that league is compared
/// Then this season's figures hold every match of its current edition, the early ones included,
///   and none of the last one's.
#[test]
fn this_season_is_each_competition_s_current_edition() {
    let mut game = game();
    game.season_context.season_start = Some("2026-08-01".into());
    game.competitions.push(League {
        id: "BR".into(),
        season: 2026,
        ..League::default()
    });
    let mut early = line("stranger", "2026-02-10", 1);
    early.competition_id = "BR".into();
    let mut last = line("stranger", "2025-09-10", 5);
    last.competition_id = "BR".into();
    last.season = 2025;
    let answer = compare(&game, &[early, last], &[], &ids(&["stranger"]));
    assert_eq!(answer[0].season.as_ref().unwrap().goals, 1);
}

/// Given a player the club once owned, kept readings and all, who now plays elsewhere
/// Then his readings stay, and the academy's assessed ceiling of him is shown to nobody: only the
///   club's own player carries it.
#[test]
fn an_assessed_ceiling_is_only_the_club_s_own_player_s() {
    let mut game = game();
    let sample = |ceiling| domain::development_history::DevelopmentSample {
        date: "2026-08-01".into(),
        kind: domain::development_history::SampleKind::Monthly,
        club_id: "mine".into(),
        on_loan: false,
        youth: true,
        ovr: 55,
        technical: 50,
        mental: 50,
        physical: 50,
        attributes: vec![50; 19],
        season_minutes: 0,
        season_appearances: 0,
        season_injured_days: 0,
        market_value: 1,
        assessed_ceiling: Some(ceiling),
    };
    game.development.record("own", sample((71, 76)));
    game.development.record("stranger", sample((81, 89)));
    let answer = compare(&game, &[], &[], &ids(&["own", "stranger"]));
    assert_eq!(answer[0].assessed_ceiling, Some((71, 76)));
    assert_eq!(answer[1].assessed_ceiling, None);
    assert_eq!(
        answer[1].readings.len(),
        1,
        "what was read while he was ours stays"
    );
}

/// Given friendlies, and matches of a competition no longer in play dated before and after the
///   manager's season began
/// Then friendlies are not counted, and a match naming no live competition is this season's only
///   from the day the season started.
#[test]
fn friendlies_and_older_unplaced_matches_are_not_this_season_s() {
    let mut game = game();
    game.season_context.season_start = Some("2026-08-01".into());
    let mut friendly = line("stranger", "2026-09-02", 4);
    friendly.competition = FixtureCompetition::Friendly;
    let mut gone_before = line("stranger", "2026-07-30", 8);
    gone_before.competition_id = "gone".into();
    let mut gone_after = line("stranger", "2026-08-02", 1);
    gone_after.competition_id = "gone".into();
    let answer = compare(
        &game,
        &[friendly, gone_before, gone_after],
        &[],
        &ids(&["stranger"]),
    );
    assert_eq!(answer[0].season.as_ref().unwrap().goals, 1);
}
