//! One small dressing room for the dynamics tests.

use chrono::{TimeZone, Utc};
use domain::manager::Manager;
use domain::player::{Player, PlayerMovementEntry, PlayerMovementKind, Position};
use domain::team::Team;

use super::familiarity::record_appearance;
use crate::clock::GameClock;
use crate::game::Game;
use crate::test_support::uniform_attributes;

pub(super) fn player(id: &str, morale: u8) -> Player {
    let mut player = Player::new(
        id.into(),
        id.to_uppercase(),
        id.to_uppercase(),
        "2000-01-01".into(),
        "England".into(),
        Position::CentralMidfielder,
        uniform_attributes(60),
    );
    player.team_id = Some("club".into());
    player.morale = morale;
    player
}

pub(super) fn arrived(mut player: Player, on: &str) -> Player {
    let entry = PlayerMovementEntry {
        date: on.into(),
        kind: PlayerMovementKind::PermanentTransfer,
        from_team_id: Some("old".into()),
        from_team_name: None,
        to_team_id: Some("club".into()),
        to_team_name: None,
        fee: None,
        loan_end_date: None,
        contract: None,
        release_reason: None,
    };
    player.record_movement(entry).expect("an arrival");
    player
}

pub(super) fn played(mut player: Player, matches: u16) -> Player {
    for _ in 0..matches {
        record_appearance(&mut player, "club");
    }
    player
}

/// The manager's club "club" on 2027-02-22 (a Monday) with `players`.
pub(super) fn game(players: Vec<Player>) -> Game {
    let mut manager = Manager::new(
        "m".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("club".into());
    let team = Team::new(
        "club".into(),
        "Club".into(),
        "CLB".into(),
        "England".into(),
        "Town".into(),
        "Ground".into(),
        10_000,
    );
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, 2, 22, 12, 0, 0).unwrap());
    let mut game = Game::new(clock, manager, vec![team], players, vec![], vec![]);
    game.dynamics.tracking_since = "2026-07-01".into();
    game
}
