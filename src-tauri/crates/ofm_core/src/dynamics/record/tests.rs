use std::collections::HashMap;

use chrono::{TimeZone, Utc};
use domain::league::{Fixture, FixtureCompetition, FixtureStatus, League};
use domain::manager::Manager;
use domain::player::{Player, Position};
use engine::{EventType, MatchEvent, MatchReport, PlayerMatchStats, Side, TeamStats, Zone};

use super::*;
use crate::clock::GameClock;
use crate::dynamics::familiarity::appearances_for;
use crate::test_support::uniform_attributes;

fn game(competition: FixtureCompetition) -> Game {
    let mut manager = Manager::new(
        "m".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("home".into());
    let players: Vec<Player> = ["home", "away"]
        .iter()
        .flat_map(|club| {
            (0..3).map(move |i| {
                let mut p = Player::new(
                    format!("{club}-{i}"),
                    "P".into(),
                    "P".into(),
                    "1998-01-01".into(),
                    "England".into(),
                    Position::CentralMidfielder,
                    uniform_attributes(60),
                );
                p.team_id = Some((*club).to_string());
                p
            })
        })
        .collect();
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, 2, 20, 12, 0, 0).unwrap());
    let mut game = Game::new(clock, manager, vec![], players, vec![], vec![]);
    game.league = Some(League {
        id: "league".into(),
        fixtures: vec![Fixture {
            id: "fx".into(),
            competition,
            home_team_id: "home".into(),
            away_team_id: "away".into(),
            status: FixtureStatus::Completed,
            ..Fixture::default()
        }],
        ..League::default()
    });
    game
}

/// home-0 and home-1 start, home-2 comes on for home-1; away-0 starts, away-1 sits.
fn report() -> MatchReport {
    let played = |minutes| PlayerMatchStats {
        minutes_played: minutes,
        ..PlayerMatchStats::default()
    };
    let mut stats = HashMap::new();
    stats.insert("home-0".to_string(), played(90));
    stats.insert("home-1".to_string(), played(60));
    stats.insert("home-2".to_string(), played(30));
    stats.insert("away-0".to_string(), played(90));
    MatchReport {
        events: vec![
            MatchEvent::new(60, EventType::Substitution, Side::Home, Zone::Midfield)
                .with_player("home-2")
                .with_secondary("home-1"),
        ],
        home_stats: TeamStats::default(),
        away_stats: TeamStats::default(),
        player_stats: stats,
        home_goals: 1,
        away_goals: 0,
        goals: vec![],
        home_possession: 50.0,
        total_minutes: 90,
        home_penalties: None,
        away_penalties: None,
        extra_time_played: false,
    }
}

fn record(game: &mut Game) {
    record_match(
        game,
        "fx",
        ("home", &[0, 1, 2]),
        ("away", &[3, 4, 5]),
        &report(),
    );
}

/// Given a competitive match
/// Then everyone who played gains an appearance for his club, and the manager's starters, not the
/// substitute, gain a start together.
#[test]
fn a_competitive_match_counts_appearances_and_starts_together() {
    let mut game = game(FixtureCompetition::League);
    record(&mut game);
    let appearances: Vec<u16> = game
        .players
        .iter()
        .map(|p| appearances_for(p, p.team_id.as_deref().unwrap()))
        .collect();
    assert_eq!(appearances, vec![1, 1, 1, 1, 0, 0]);
    assert_eq!(game.dynamics.club_id, "home");
    let pairs: Vec<(&str, &str, u16)> = game
        .dynamics
        .partnerships
        .iter()
        .map(|p| (p.first.as_str(), p.second.as_str(), p.starts))
        .collect();
    assert_eq!(pairs, vec![("home-0", "home-1", 1)]);
}

/// Given a friendly
/// Then nothing is counted.
#[test]
fn a_friendly_is_no_evidence() {
    let mut game = game(FixtureCompetition::Friendly);
    record(&mut game);
    assert!(
        game.players
            .iter()
            .all(|p| p.morale_core.familiarity.is_none())
    );
    assert!(game.dynamics.partnerships.is_empty());
}
