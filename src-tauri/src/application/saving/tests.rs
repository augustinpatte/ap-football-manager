use super::{exit_to_menu, persist_active_game, test_seam};
use chrono::{TimeZone, Utc};
use db::save_manager::SaveManager;
use domain::manager::Manager;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::state::StateManager;
use std::sync::Arc;

struct Fixture {
    state: Arc<StateManager>,
    saves: SaveManager,
    save_id: String,
    dir: std::path::PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        test_seam::clear_after_the_snapshot(&self.state);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn fixture() -> Fixture {
    let dir = std::env::temp_dir().join(format!("ofm-saving-stamp-{}", crate::test_temp::unique()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut saves = SaveManager::init(&dir).expect("save manager");
    let mut manager = Manager::new(
        "manager-1".into(),
        "Test".into(),
        "Manager".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("team-1".into());
    let team = Team::new(
        "team-1".into(),
        "User FC".into(),
        "USR".into(),
        "England".into(),
        "London".into(),
        "User Ground".into(),
        25_000,
    );
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
    let game = Game::new(clock, manager, vec![team], vec![], vec![], vec![]);
    let save_id = saves.create_save(&game, "Stamp").expect("save");
    let state = Arc::new(StateManager::new());
    state.set_game(game);
    state.set_save_id(save_id.clone());
    Fixture {
        state,
        saves,
        save_id,
        dir,
    }
}

fn finance(state: &StateManager) -> i64 {
    state.get_game(|g| g.teams[0].finance).expect("a live game")
}

fn live_stamp(state: &StateManager) -> (u64, u64) {
    state
        .get_game(|g| (g.career_token, g.state_revision))
        .expect("a live game")
}

fn write_after_the_snapshot(state: &Arc<StateManager>, cash: i64) {
    let writer = Arc::clone(state);
    test_seam::set_after_the_snapshot(
        state,
        Box::new(move || {
            writer
                .update_game(|g| g.teams[0].finance += cash)
                .expect("a later write");
        }),
    );
}

/// Given a quiet career,
/// When it is saved,
/// Then the save names the career and revision it wrote, and that is the revision the career is
///   still at: bookkeeping after the write (the journal ids it flushed) is not a change the
///   player made, so it does not advance the revision past the file.
#[test]
fn a_save_names_the_revision_it_wrote_and_leaves_the_revision_where_it_was() {
    let mut f = fixture();
    let before = live_stamp(&f.state);

    let stamp = persist_active_game(&f.state, &mut f.saves).expect("saved");

    assert_eq!((stamp.career_token, stamp.state_revision), before);
    assert_eq!(live_stamp(&f.state), before, "a save is not a change");
}

/// Given a write that lands after the snapshot was taken and before the file is written,
/// When the career is saved,
/// Then the save names the earlier revision (what is in the file), and the live revision is
///   later, so nothing may call the later write saved.
#[test]
fn a_write_during_the_save_is_not_named_by_it() {
    let mut f = fixture();
    let at_snapshot = live_stamp(&f.state).1;
    let base = finance(&f.state);
    write_after_the_snapshot(&f.state, 500);

    let stamp = persist_active_game(&f.state, &mut f.saves).expect("saved");

    assert_eq!(stamp.state_revision, at_snapshot);
    assert!(live_stamp(&f.state).1 > stamp.state_revision);
    let on_disk = f.saves.load_game(&f.save_id).expect("the file loads");
    assert_eq!(
        on_disk.teams[0].finance, base,
        "the later write is not in the file"
    );
}

/// Given a write that lands while the exit's save is being written,
/// When the player exits to the menu,
/// Then the career is not cleared (the write would be lost without a word), the refusal is a
///   translation key, and the session stays open so the player can save again.
#[test]
fn an_exit_does_not_discard_a_write_the_save_did_not_carry() {
    let mut f = fixture();
    let base = finance(&f.state);
    write_after_the_snapshot(&f.state, 500);

    let refused = exit_to_menu(&f.state, &mut f.saves).expect_err("the exit must be refused");

    assert_eq!(refused, "be.error.saveSupersededByLaterChange");
    assert_eq!(finance(&f.state), base + 500);
    assert_eq!(f.state.get_save_id().as_deref(), Some(f.save_id.as_str()));

    // Retried with nothing in flight, the exit saves everything and leaves.
    test_seam::clear_after_the_snapshot(&f.state);
    assert_eq!(exit_to_menu(&f.state, &mut f.saves), Ok(true));
    assert!(f.state.get_game(|_| ()).is_none());
    let on_disk = f.saves.load_game(&f.save_id).expect("the file loads");
    assert_eq!(
        on_disk.teams[0].finance,
        base + 500,
        "the retry saved the write"
    );
}

/// Given a quiet career,
/// When the player exits to the menu,
/// Then it is saved, cleared, and the file holds the career.
#[test]
fn a_quiet_exit_saves_and_clears() {
    let mut f = fixture();
    let base = finance(&f.state);
    f.state
        .update_game(|g| g.teams[0].finance += 7)
        .expect("a write");

    assert_eq!(exit_to_menu(&f.state, &mut f.saves), Ok(true));

    assert!(f.state.get_game(|_| ()).is_none());
    assert_eq!(
        f.saves.load_game(&f.save_id).expect("loads").teams[0].finance,
        base + 7
    );
}

/// Given another exit that clears the career while this one's file is being written,
/// When this exit finds the career already gone,
/// Then it is not an error: there is nothing left to keep or to retry, and the file holds what it
///      wrote.
#[test]
fn an_exit_that_finds_the_career_already_gone_is_not_refused() {
    let mut f = fixture();
    let clearer = Arc::clone(&f.state);
    test_seam::set_after_the_snapshot(&f.state, Box::new(move || clearer.clear_game()));

    assert_eq!(exit_to_menu(&f.state, &mut f.saves), Ok(true));

    assert!(f.state.get_game(|_| ()).is_none());
    assert!(f.saves.load_game(&f.save_id).is_ok());
}
