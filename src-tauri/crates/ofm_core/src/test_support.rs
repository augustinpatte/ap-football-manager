//! Builders shared by `ofm_core`'s unit tests.
//!
//! `PlayerAttributes` has nineteen fields and no `Default` — deliberately, because an all-zero
//! player is a nonsense one and a test that builds it silently. So every test module that needs a
//! player has written its own `default_attrs()`, and there are thirteen of them in this crate,
//! each a copy of the same nineteen lines.
//!
//! This is that helper, once. New tests use it; the thirteen existing copies are reported under
//! epic #589 rather than migrated here, which would put a crate-wide sweep inside an unrelated fix.

use chrono::{TimeZone, Utc};
use domain::manager::Manager;
use domain::player::PlayerAttributes;

use crate::clock::GameClock;
use crate::game::Game;

/// A game with a manager and nothing else.
pub(crate) fn empty_game() -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 15, 12, 0, 0).unwrap());
    let manager = Manager::new(
        "mgr".to_string(),
        "Test".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    Game::new(clock, manager, vec![], vec![], vec![], vec![])
}

/// Every attribute at `value`. Enough for any test that needs a player who exists and is not
/// remarkable — squad selection, strength averages, carry-back.
pub(crate) fn uniform_attributes(value: u8) -> PlayerAttributes {
    PlayerAttributes {
        pace: value,
        stamina: value,
        strength: value,
        agility: value,
        passing: value,
        shooting: value,
        tackling: value,
        dribbling: value,
        defending: value,
        positioning: value,
        vision: value,
        decisions: value,
        composure: value,
        aggression: value,
        teamwork: value,
        leadership: value,
        handling: value,
        reflexes: value,
        aerial: value,
    }
}
