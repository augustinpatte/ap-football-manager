//! The grievances the manager has answered are part of the save: a reload keeps them, so closing
//! and reopening the game does not hand back an answer that was already given.

use chrono::{TimeZone, Utc};
use db::save_manager::SaveManager;
use domain::dynamics::{ConcernLock, DynamicsState};
use domain::player::PlayerIssueCategory;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;

fn game() -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, 2, 22, 0, 0, 0).unwrap());
    let mut manager = domain::manager::Manager::new(
        "mgr".into(),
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
        "City".into(),
        "Ground".into(),
        10_000,
    );
    Game::new(clock, manager, vec![team], vec![], vec![], vec![])
}

/// Given a career whose manager answered two players' grievances,
/// When it is saved and loaded from the file,
/// Then both locks come back exactly, with their kind and day.
#[test]
fn answered_grievances_survive_a_save_and_a_reload() {
    let dir = tempfile::tempdir().unwrap();
    let mut saves = SaveManager::init(dir.path()).unwrap();
    let mut game = game();
    game.dynamics.follow("club");
    game.dynamics.lock_concern(ConcernLock {
        player_id: "cap".into(),
        category: PlayerIssueCategory::PlayingTime,
        answered_on: "2027-02-20".into(),
    });
    game.dynamics.lock_concern(ConcernLock {
        player_id: "vice".into(),
        category: PlayerIssueCategory::Contract,
        answered_on: "2027-01-03".into(),
    });
    game.dynamics.locks_since = "2027-01-02".into();
    let id = saves.create_save(&game, "locks").unwrap();

    let loaded = SaveManager::init(dir.path())
        .unwrap()
        .load_game(&id)
        .unwrap();

    assert_eq!(loaded.dynamics.concern_locks, game.dynamics.concern_locks);
    assert_eq!(loaded.dynamics.concern_locks.len(), 2);
    assert_eq!(
        loaded.dynamics.locks_since, "2027-01-02",
        "the day locks began is kept, or old answers would be read as legacy again"
    );
}

/// Given the stored dynamics of a save written before locks existed,
/// When they are read,
/// Then they load with no locks: an old save keeps loading.
#[test]
fn dynamics_from_before_locks_load_with_none() {
    let old = r#"{"clubId":"club","partnerships":[],"events":[],"concernReplies":[]}"#;

    let loaded: DynamicsState = serde_json::from_str(old).expect("an old save's dynamics load");

    assert!(loaded.concern_locks.is_empty());
    assert_eq!(loaded.club_id, "club");
}
