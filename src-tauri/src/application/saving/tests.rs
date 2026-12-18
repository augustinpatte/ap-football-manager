use super::{
    close_session, exit_to_menu, persist_active_game, test_seam, CloseOutcome, CloseRequest,
};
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

// ---- the close boundary: the backend, not a screen's cache, decides what may be closed over

/// A write that lands once, after the first snapshot: the in-flight mutation whose answer has not
/// reached the screen when the player closes.
fn write_once_after_the_snapshot(state: &Arc<StateManager>, cash: i64) {
    let writer = Arc::clone(state);
    let fired = std::sync::atomic::AtomicBool::new(false);
    test_seam::set_after_the_snapshot(
        state,
        Box::new(move || {
            if !fired.swap(true, std::sync::atomic::Ordering::SeqCst) {
                writer
                    .update_game(|g| g.teams[0].finance += cash)
                    .expect("a later write");
            }
        }),
    );
}

fn saved_fixture() -> Fixture {
    let mut f = fixture();
    persist_active_game(&f.state, &mut f.saves).expect("an opening save");
    f
}

/// Given a career the file holds, and then a write the screen has not yet heard of,
/// When the window is asked to close if everything is saved,
/// Then the backend refuses (the career is still there, with the write) and asks for a decision.
#[test]
fn a_clean_looking_screen_cannot_close_over_a_write_the_file_does_not_hold() {
    let mut f = saved_fixture();
    let base = finance(&f.state);
    f.state
        .update_game(|g| g.teams[0].finance += 40)
        .expect("a write the screen has not seen");

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::IfSaved);

    assert_eq!(outcome, Ok(CloseOutcome::NeedsDecision));
    assert_eq!(finance(&f.state), base + 40, "the career is untouched");
    assert!(f.state.has_unsaved_changes());
}

/// Given a career the file holds exactly,
/// When the window is asked to close if everything is saved,
/// Then the session is gone, and a write that arrives late finds no career to land in.
#[test]
fn closing_a_saved_career_surrenders_the_session_to_no_late_writer() {
    let mut f = saved_fixture();

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::IfSaved);

    assert_eq!(outcome, Ok(CloseOutcome::Closed));
    assert!(f.state.get_game(|_| ()).is_none());
    assert!(f.state.get_save_id().is_none());
    assert!(
        f.state.update_game(|g| g.teams[0].finance += 1).is_none(),
        "a late write is refused, not written into a session nobody will save"
    );
}

/// Given a write that lands after the close's first snapshot, while the file is being written,
/// When the player saves and closes,
/// Then the first pass is not mistaken for the whole career: a second pass saves the write, and
///   the file (read back from SQLite) holds it before the session is surrendered.
#[test]
fn save_and_close_keeps_a_write_that_outran_the_first_snapshot() {
    let mut f = saved_fixture();
    let base = finance(&f.state);
    write_once_after_the_snapshot(&f.state, 500);

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::Save);

    assert_eq!(outcome, Ok(CloseOutcome::Closed));
    assert!(f.state.get_game(|_| ()).is_none());
    assert_eq!(
        f.saves.load_game(&f.save_id).expect("loads").teams[0].finance,
        base + 500
    );
}

/// Given a writer that outruns every save,
/// When the player saves and closes,
/// Then the close is refused with a translation key and the career stays open with the writes it
///   has, rather than closing over any of them.
#[test]
fn save_and_close_gives_up_without_closing_when_every_save_is_outrun() {
    let mut f = saved_fixture();
    let base = finance(&f.state);
    write_after_the_snapshot(&f.state, 5);

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::Save);

    assert_eq!(
        outcome,
        Err("be.error.saveSupersededByLaterChange".to_string())
    );
    assert!(
        finance(&f.state) > base,
        "the career is still open, with its writes"
    );
    assert!(f.state.get_save_id().is_some());
}

/// Given a save that cannot be written,
/// When the player saves and closes,
/// Then the close fails and the career stays open, so nothing is lost and the player can retry.
#[test]
fn save_and_close_does_not_close_when_the_file_cannot_be_written() {
    let mut f = saved_fixture();
    f.state
        .update_game(|g| g.teams[0].finance += 3)
        .expect("a write");
    std::fs::remove_dir_all(&f.dir).expect("the save folder goes away");

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::Save);

    assert!(outcome.is_err(), "a failed save is not a close");
    assert!(f.state.get_game(|_| ()).is_some());
    assert!(f.state.get_save_id().is_some());
}

/// Given unsaved changes,
/// When the player explicitly quits without saving,
/// Then the session closes and the file keeps what it last held.
#[test]
fn discard_closes_and_leaves_the_file_as_it_was() {
    let mut f = saved_fixture();
    let base = finance(&f.state);
    f.state
        .update_game(|g| g.teams[0].finance += 9)
        .expect("a write");

    let outcome = close_session(&f.state, &mut f.saves, CloseRequest::Discard);

    assert_eq!(outcome, Ok(CloseOutcome::Closed));
    assert_eq!(
        f.saves.load_game(&f.save_id).expect("loads").teams[0].finance,
        base
    );
}

/// Given a career that was closed,
/// When another close arrives (a second Cmd+Q, a repeated click),
/// Then every kind of close reports Closed and nothing is written or destroyed.
#[test]
fn a_repeated_close_is_harmless() {
    let mut f = saved_fixture();
    assert_eq!(
        close_session(&f.state, &mut f.saves, CloseRequest::Save),
        Ok(CloseOutcome::Closed)
    );

    for request in [
        CloseRequest::Save,
        CloseRequest::IfSaved,
        CloseRequest::Discard,
    ] {
        assert_eq!(
            close_session(&f.state, &mut f.saves, request),
            Ok(CloseOutcome::Closed)
        );
    }
    assert!(f.saves.load_game(&f.save_id).is_ok());
}

/// Given stats lines appended after the save (they carry no game revision of their own),
/// When the window is asked to close if everything is saved,
/// Then the backend sees them as unsaved.
#[test]
fn stats_appended_after_a_save_are_unsaved_changes() {
    let mut f = saved_fixture();
    assert!(!f.state.has_unsaved_changes());
    f.state
        .append_stats_state(domain::stats::StatsState::default());

    assert!(f.state.has_unsaved_changes());
    assert_eq!(
        close_session(&f.state, &mut f.saves, CloseRequest::IfSaved),
        Ok(CloseOutcome::NeedsDecision)
    );
}

/// Given a career that was never written to its file,
/// When the window is asked to close if everything is saved,
/// Then it is not closed: the backend never assumes a career it has no record of writing is saved.
#[test]
fn a_career_with_no_record_of_a_save_is_not_closed_over() {
    let mut f = fixture();

    assert_eq!(
        close_session(&f.state, &mut f.saves, CloseRequest::IfSaved),
        Ok(CloseOutcome::NeedsDecision)
    );
    assert!(f.state.get_game(|_| ()).is_some());
}

/// Given a different career installed between the file being written and the session being
///   cleared,
/// When the first career's marker is offered to clear,
/// Then the other career is not cleared.
#[test]
fn a_marker_of_another_career_clears_nothing() {
    let f = saved_fixture();
    let written = f
        .state
        .get_game(|g| f.state.marker_for(g, None))
        .expect("a game");
    let mut other = f.state.get_game(|g| g.clone()).expect("a game");
    other.career_token += 1;
    f.state.set_game(other);

    assert!(!f.state.clear_game_if_marked(&written));
    assert!(f.state.get_game(|_| ()).is_some());
}

// ---- a career that was just created or opened is what its file holds

/// Given a career installed with the id of the save that was just written for it,
/// When the backend is asked whether the file holds it,
/// Then it does (a quit straight after creating a career asks nothing), and one installed with no
///   save at all is not called saved.
#[test]
fn a_career_installed_with_its_save_is_saved_and_one_without_is_not() {
    use crate::application::career::install_career;
    let f = saved_fixture();
    let game = f.state.get_game(|g| g.clone()).expect("a game");
    let installed = StateManager::new();

    install_career(
        &installed,
        game.clone(),
        domain::stats::StatsState::default(),
        Some(f.save_id.clone()),
    );
    assert!(!installed.has_unsaved_changes());

    let unsaved = StateManager::new();
    install_career(&unsaved, game, domain::stats::StatsState::default(), None);
    assert!(unsaved.has_unsaved_changes());
}

/// Given a saved career opened the way Load Game opens it,
/// When the player closes without touching anything,
/// Then the close needs no decision, and the opened career closes at once.
#[test]
fn an_opened_career_that_was_not_touched_closes_without_a_question() {
    use crate::application::career::load_saved_career;
    let mut f = saved_fixture();
    let opened = Arc::new(StateManager::new());

    load_saved_career(&opened, &mut f.saves, &f.save_id, None).expect("opens");

    assert!(!opened.has_unsaved_changes());
    assert_eq!(
        close_session(&opened, &mut f.saves, CloseRequest::IfSaved),
        Ok(CloseOutcome::Closed)
    );
}

/// Given an unsaved change on top of an opened career, then it is a change: opening is not a
/// blanket "saved".
#[test]
fn a_change_after_opening_a_career_is_unsaved() {
    use crate::application::career::load_saved_career;
    let mut f = saved_fixture();
    let opened = Arc::new(StateManager::new());
    load_saved_career(&opened, &mut f.saves, &f.save_id, None).expect("opens");

    opened
        .update_game(|g| g.teams[0].finance += 1)
        .expect("a write");

    assert!(opened.has_unsaved_changes());
}
