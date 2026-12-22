//! Auto-Save: the setting that saves the career after every completed in-game day.
//!
//! The write is the manual one (`saving::persist_active_game`): same gate, same snapshot, same
//! flush of the dirty journal, same marker, so the close guard knows the file is current and a
//! backup or recovery behaves exactly as after a SAVE. This module only decides *whether* to write.
//!
//! A day is complete when the command that advanced it has returned and no match is waiting to be
//! played for it. A live or watched match that has just been set up is not a completed day: it is
//! saved when it is finished (or by hand, as a managed match in progress always could be).

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use db::save_manager::SaveManager;
use ofm_core::state::StateManager;

use super::saving::{
    close_session, persist_active_game_if_due, CloseOutcome, CloseRequest, SavedStamp,
};
use crate::SAVE_MANAGER_UNAVAILABLE_ERROR;

/// The translation key `persist_active_game` refuses with while a non-interactive match is live.
const LIVE_MATCH_IN_PROGRESS: &str = "be.error.liveMatch.inProgress";

/// What an automatic save did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The setting is off: nothing was written.
    Off,
    /// There is no career in memory to save.
    NoCareer,
    /// A match is still to be played: the day is not complete, nothing was written.
    MatchPending,
    /// The command completed no day (a blocker stopped it, or it was refused): the file already
    /// holds every completed day, so nothing was written.
    NoNewDay,
    Saved(SavedStamp),
    /// The write failed, with the backend's translation key. The day itself stands; the career
    /// file is still at the previous save.
    Failed(String),
}

/// Saves the career if `enabled` and the day just played is complete.
pub fn after_completed_day(
    state: &StateManager,
    saves: &Mutex<SaveManager>,
    enabled: bool,
) -> Outcome {
    after_completed_day_checked_by(state, saves, enabled, &|| {})
}

/// [`after_completed_day`], with `between_check_and_write` run once the cheap eligibility checks
/// have passed and before the save manager is taken: the one window in which a manual save, a close
/// or a career replacement can overtake the automatic write. Production passes a no-op; a test
/// runs the overtaking operation there, which is the only way to prove the write re-checks under
/// the gate instead of trusting the check made before it.
fn after_completed_day_checked_by(
    state: &StateManager,
    saves: &Mutex<SaveManager>,
    enabled: bool,
    between_check_and_write: &dyn Fn(),
) -> Outcome {
    if !enabled {
        return Outcome::Off;
    }
    let Some(career_token) = state.get_game(|game| game.career_token) else {
        return Outcome::NoCareer;
    };
    if state.with_live_match(|_| ()).is_some() {
        return Outcome::MatchPending;
    }
    if !state.day_completed_since_save() {
        return Outcome::NoNewDay;
    }
    between_check_and_write();
    let mut manager = match saves.lock() {
        Ok(manager) => manager,
        Err(_) => return Outcome::Failed(SAVE_MANAGER_UNAVAILABLE_ERROR.to_string()),
    };
    // The checks above ran before the save manager and the gate were taken; the write re-checks both
    // under them (see `persist_active_game_if_due`).
    match persist_active_game_if_due(state, &mut manager, career_token) {
        Ok(Some(stamp)) => Outcome::Saved(stamp),
        Ok(None) => Outcome::NoNewDay,
        Err(key) if key == LIVE_MATCH_IN_PROGRESS => Outcome::MatchPending,
        Err(key) => Outcome::Failed(key),
    }
}

/// How long the end of the application waits for a write already under way. An ordinary day's save
/// takes a fraction of a second; a stuck one must not keep the system waiting for ever.
const TERMINATION_PATIENCE: Duration = Duration::from_secs(5);
const TERMINATION_POLL: Duration = Duration::from_millis(20);

/// The system is ending the application (Dock Quit, logout, shutdown) and nothing can be asked:
/// macOS announces it only once it is decided. With Auto-Save on, what the file does not hold yet
/// is written by the same save-and-close the player's own "save and quit" takes; with it off, the
/// file stays as the player last saved it.
///
/// A managed match in progress is stored with the career. A match of any other kind cannot be: it
/// is given up and the career is written as it stood at the kick-off, so the player finds the day
/// of the match with everything done before it, and plays it again.
///
/// A save under way is waited for, and a long run is asked to stop at its next day: ending the
/// process in the middle of either would lose the day being written.
pub fn before_termination(
    state: &StateManager,
    saves: &Mutex<SaveManager>,
    enabled: bool,
) -> Result<(), String> {
    before_termination_within(state, saves, enabled, TERMINATION_PATIENCE)
}

fn before_termination_within(
    state: &StateManager,
    saves: &Mutex<SaveManager>,
    enabled: bool,
    patience: Duration,
) -> Result<(), String> {
    if !enabled {
        return Ok(());
    }
    super::fast_forward::request_cancel();
    let mut manager =
        lock_within(saves, patience).ok_or_else(|| SAVE_MANAGER_UNAVAILABLE_ERROR.to_string())?;
    if close_session(state, &mut manager, CloseRequest::IfSaved)? == CloseOutcome::Closed {
        return Ok(());
    }
    super::live_session::give_up_unsavable_match(state);
    close_session(state, &mut manager, CloseRequest::Save).map(|_| ())
}

fn lock_within(
    saves: &Mutex<SaveManager>,
    patience: Duration,
) -> Option<MutexGuard<'_, SaveManager>> {
    let deadline = Instant::now() + patience;
    loop {
        match saves.try_lock() {
            Ok(manager) => return Some(manager),
            Err(TryLockError::Poisoned(_)) => return None,
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(TERMINATION_POLL),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a day played and saved, then an unsaved change, with Auto-Save on
    /// When the system ends the application
    /// Then the file holds the change, and the career is surrendered.
    #[test]
    fn what_changed_since_the_last_day_is_saved_when_the_system_ends_the_application() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state.update_game(|game| game.manager.satisfaction = 3);

        assert_eq!(before_termination(&state, &saves, true), Ok(()));

        assert!(state.get_game(|_| ()).is_none());
        let reloaded = reload(&saves, &save_id);
        assert_eq!(reloaded.get_game(|game| game.manager.satisfaction), Some(3));
    }

    /// Given the same unsaved change with Auto-Save off
    /// When the system ends the application
    /// Then the file is byte for byte the player's last save.
    #[test]
    fn without_auto_save_the_file_stays_as_the_player_left_it() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let file = directory.path().join(format!("{save_id}.db"));
        let kept = std::fs::read(&file).expect("the save");
        state.update_game(|game| game.manager.satisfaction = 3);

        assert_eq!(before_termination(&state, &saves, false), Ok(()));

        assert_eq!(std::fs::read(&file).expect("the save"), kept);
    }

    /// Given a day whose save is still being written
    /// When the system ends the application
    /// Then the write is waited for, and what changed after it is saved too.
    #[test]
    fn a_save_under_way_is_waited_for() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state.update_game(|game| game.manager.satisfaction = 3);
        std::thread::scope(|scope| {
            let writing = saves.lock().unwrap();
            let ending = scope.spawn(|| before_termination(&state, &saves, true));
            std::thread::sleep(Duration::from_millis(150));
            assert!(!ending.is_finished(), "it must wait for the write");
            drop(writing);
            assert_eq!(ending.join().unwrap(), Ok(()));
        });
        let reloaded = reload(&saves, &save_id);
        assert_eq!(reloaded.get_game(|game| game.manager.satisfaction), Some(3));
    }

    /// Given a save manager that is never given back
    /// When the system ends the application
    /// Then the wait ends and the failure is told, with the career left in memory.
    #[test]
    fn a_save_that_never_ends_does_not_hold_the_system() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, _) = career(&directory);
        let stuck = saves.lock().unwrap();
        std::thread::scope(|scope| {
            let ending = scope.spawn(|| {
                before_termination_within(&state, &saves, true, Duration::from_millis(50))
            });
            assert!(ending.join().unwrap().is_err());
        });
        drop(stuck);
        assert!(state.get_game(|_| ()).is_some());
    }

    /// Given a change made on match day, and a watched match that has kicked off and not finished
    /// When the system ends the application
    /// Then the change is in the file, the match is still to be played, and playing it after a
    ///   reload counts it once for each club.
    #[test]
    fn an_unsavable_match_is_given_up_and_the_career_before_it_is_saved() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state.update_game(|game| game.manager.satisfaction = 3);
        advance_time_with_blocker_policy(&state, "live", BlockerPolicy::Skip).expect("kick-off");
        assert!(state.with_live_match(|_| ()).is_some());

        assert_eq!(before_termination(&state, &saves, true), Ok(()));

        let resumed = reload(&saves, &save_id);
        assert_eq!(resumed.get_game(|game| game.manager.satisfaction), Some(3));
        assert_eq!(fixture_status(&resumed), FixtureStatus::Scheduled);
        advance_time_with_blocker_policy(&resumed, "delegate", BlockerPolicy::Skip).expect("day");
        assert_eq!(played(&resumed), vec![1, 1]);
    }

    /// Given a career the player closed without saving
    /// When the application then ends
    /// Then nothing is written: the discarded change stays discarded.
    #[test]
    fn a_discarded_change_is_not_written_on_the_way_out() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let kept = reload(&saves, &save_id).get_game(|game| game.manager.satisfaction);
        state.update_game(|game| game.manager.satisfaction = 3);
        close_session(&state, &mut saves.lock().unwrap(), CloseRequest::Discard).expect("closed");

        assert_eq!(before_termination(&state, &saves, true), Ok(()));

        assert_eq!(
            reload(&saves, &save_id).get_game(|game| game.manager.satisfaction),
            kept
        );
    }

    use crate::application::live_match::{finish_live_match, start_live_match_with_identity};
    use crate::application::time_advancement::{advance_time_with_blocker_policy, BlockerPolicy};
    use crate::commands::spatial_match::tests::game_with_spatial_fixture;
    use domain::league::FixtureStatus;
    use tempfile::TempDir;

    const COMPETITION: &str = "competition-m12-1";
    const FIXTURE: &str = "fixture-m12-1";

    /// A career saved once (as a new game is) and open in a state, with the manager's club at home.
    fn career(directory: &TempDir) -> (StateManager, Mutex<SaveManager>, String) {
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "autosave").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        // A career that has just been created is what its file holds.
        state.note_current_state_saved();
        (state, Mutex::new(saves), save_id)
    }

    fn reload(saves: &Mutex<SaveManager>, save_id: &str) -> StateManager {
        let state = StateManager::new();
        let mut manager = saves.lock().unwrap();
        crate::application::career::load_saved_career(&state, &mut manager, save_id, None)
            .expect("load");
        state
    }

    fn date(state: &StateManager) -> String {
        state
            .get_game(|g| g.clock.current_date.format("%Y-%m-%d").to_string())
            .unwrap()
    }

    fn fixture_status(state: &StateManager) -> FixtureStatus {
        state
            .get_game(|g| g.competitions[0].fixtures[0].status.clone())
            .unwrap()
    }

    /// Games each club has played, from the competition's own table.
    fn played(state: &StateManager) -> Vec<u32> {
        state
            .get_game(|g| {
                g.competitions[0]
                    .standings
                    .iter()
                    .map(|row| row.played)
                    .collect()
            })
            .unwrap()
    }

    /// Given Auto-Save is on and a delegated match day is played
    /// When the day completes and the career is reloaded
    /// Then the file holds the completed day: the date moved on, the match is played, and each club
    ///   has played exactly one game (no effect applied twice).
    #[test]
    fn a_delegated_match_day_is_saved_once_when_auto_save_is_on() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);

        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let outcome = after_completed_day(&state, &saves, true);

        assert!(matches!(outcome, Outcome::Saved(_)), "{outcome:?}");
        let resumed = reload(&saves, &save_id);
        assert_ne!(date(&resumed), before);
        assert_eq!(date(&resumed), date(&state));
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
        assert_eq!(played(&resumed), vec![1, 1]);
    }

    /// Given Auto-Save is off and the same day is played
    /// When the day completes
    /// Then nothing is written: reloading gives the career as it was saved before the day.
    #[test]
    fn nothing_is_written_when_auto_save_is_off() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);

        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");

        assert_eq!(after_completed_day(&state, &saves, false), Outcome::Off);
        let resumed = reload(&saves, &save_id);
        assert_eq!(date(&resumed), before);
        assert_eq!(fixture_status(&resumed), FixtureStatus::Scheduled);
    }

    /// Given Auto-Save is on and the career cannot be written (no save to write to)
    /// When the day completes
    /// Then the failure is returned with its key, the day stands in memory, and a later manual save
    ///   once the problem is fixed writes it.
    #[test]
    fn a_failed_automatic_save_is_reported_and_leaves_the_day_standing() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state.set_save_id("a-save-that-does-not-exist".into());
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");

        let outcome = after_completed_day(&state, &saves, true);

        let Outcome::Failed(key) = outcome else {
            panic!("expected a failure, got {outcome:?}");
        };
        assert!(key.starts_with("be.error."), "{key}");
        assert_eq!(fixture_status(&state), FixtureStatus::Completed);
        assert_eq!(
            fixture_status(&reload(&saves, &save_id)),
            FixtureStatus::Scheduled,
            "the file is still at the last save"
        );
        state.set_save_id(save_id.clone());
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        assert_eq!(
            fixture_status(&reload(&saves, &save_id)),
            FixtureStatus::Completed
        );
    }

    /// Given a live match has been set up for the day
    /// When Auto-Save is asked after the advance
    /// Then nothing is written (the day is not complete); once the match is finished it is.
    #[test]
    fn a_day_waiting_for_its_match_is_saved_only_once_the_match_is_finished() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);
        start_live_match_with_identity(&state, 0, "live", false, Some(COMPETITION), Some(FIXTURE))
            .expect("a live session");

        assert_eq!(
            after_completed_day(&state, &saves, true),
            Outcome::MatchPending
        );
        assert_eq!(date(&reload(&saves, &save_id)), before);

        finish_live_match(&state).expect("the match finishes");
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        let resumed = reload(&saves, &save_id);
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
        assert_eq!(played(&resumed), vec![1, 1]);
    }

    /// Given several quiet days are skipped in one command
    /// When Auto-Save runs once after it
    /// Then the file holds the latest completed day, not the first.
    #[test]
    fn a_multi_day_skip_is_saved_at_its_latest_completed_day() {
        use crate::commands::time::skip_to_match_day_internal;
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state
            .update_game(|game| {
                for league in game.league.iter_mut().chain(game.competitions.iter_mut()) {
                    league.fixtures[0].date = "2025-06-20".into();
                }
            })
            .unwrap();
        let before = date(&state);

        skip_to_match_day_internal(&state, true).expect("skips");
        let outcome = after_completed_day(&state, &saves, true);

        assert!(matches!(outcome, Outcome::Saved(_)), "{outcome:?}");
        let resumed = reload(&saves, &save_id);
        assert_ne!(date(&resumed), before);
        assert_eq!(date(&resumed), date(&state));
        assert_eq!(fixture_status(&resumed), FixtureStatus::Scheduled);
    }

    /// Given Auto-Save wrote a day
    /// When the career is reloaded, played one more day and saved by hand
    /// Then each club has played exactly two games: reloading an automatic save applies nothing twice.
    #[test]
    fn a_reloaded_automatic_save_plays_on_without_repeating_a_day() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        after_completed_day(&state, &saves, true);

        let resumed = reload(&saves, &save_id);
        let after_first = date(&resumed);
        advance_time_with_blocker_policy(&resumed, "delegate", BlockerPolicy::Skip)
            .expect("the next day");

        assert_ne!(date(&resumed), after_first);
        assert_eq!(played(&resumed), vec![1, 1], "the next day had no match");
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
    }

    /// Counts the writes the save path makes for `state`.
    fn count_writes(state: &StateManager) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let writes = std::sync::Arc::new(AtomicUsize::new(0));
        let counter = writes.clone();
        crate::application::saving::test_seam::set_after_the_snapshot(
            state,
            Box::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        writes
    }

    /// Given a command answered `Ok` but completed no day (a blocker stopped it, so the game was
    /// touched only by the refused request)
    /// When Auto-Save is asked
    /// Then nothing is written, and the state is not reported as saved by a stale marker.
    #[test]
    fn a_command_that_completed_no_day_writes_nothing() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, _save_id) = career(&directory);
        let writes = count_writes(&state);

        // A refused advance still takes the write lock, which advances the revision.
        state.update_game(|_| ()).expect("a write");
        let outcome = after_completed_day(&state, &saves, true);

        assert_eq!(outcome, Outcome::NoNewDay);
        assert_eq!(writes.load(Ordering::SeqCst), 0, "no write was made");
    }

    /// Given Auto-Save wrote day one
    /// When a second command completes no further day
    /// Then the second asks for no write; and once a day does complete it is written.
    #[test]
    fn a_second_command_on_the_same_day_is_not_written_again() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let writes = count_writes(&state);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        assert_eq!(writes.load(Ordering::SeqCst), 1);

        state.update_game(|_| ()).expect("a refused request");
        assert_eq!(after_completed_day(&state, &saves, true), Outcome::NoNewDay);
        assert_eq!(writes.load(Ordering::SeqCst), 1, "still one write");

        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        assert_eq!(writes.load(Ordering::SeqCst), 2);
        assert_eq!(date(&reload(&saves, &save_id)), date(&state));
    }

    /// Given a career was just loaded
    /// When a command that completed no day is followed by Auto-Save
    /// Then nothing is written: loading a file is not a reason to write it back.
    #[test]
    fn a_just_loaded_career_is_not_written_back_without_a_new_day() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        after_completed_day(&state, &saves, true);
        let resumed = reload(&saves, &save_id);
        let writes = count_writes(&resumed);

        resumed.update_game(|_| ()).expect("a refused request");

        assert_eq!(
            after_completed_day(&resumed, &saves, true),
            Outcome::NoNewDay
        );
        assert_eq!(writes.load(Ordering::SeqCst), 0);
    }

    /// Given a day was played in career A and the player opened career B before the automatic save
    /// ran (the command had returned, the save had not started)
    /// When Auto-Save is asked
    /// Then nothing is written: B holds no new day, and A's file is not touched by B's session.
    #[test]
    fn opening_another_career_before_the_automatic_save_writes_nothing() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, first_id) = career(&directory);
        let before = date(&reload(&saves, &first_id));
        let second_id = {
            let mut manager = saves.lock().unwrap();
            manager
                .create_save(&game_with_spatial_fixture(), "second")
                .expect("second save")
        };
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        {
            let mut manager = saves.lock().unwrap();
            crate::application::career::load_saved_career(&state, &mut manager, &second_id, None)
                .expect("the second career opens");
        }
        let writes = count_writes(&state);

        let outcome = after_completed_day(&state, &saves, true);

        assert_eq!(outcome, Outcome::NoNewDay);
        assert_eq!(writes.load(Ordering::SeqCst), 0);
        assert_eq!(
            date(&reload(&saves, &first_id)),
            before,
            "A's file is untouched"
        );
        assert_eq!(state.get_save_id().as_deref(), Some(second_id.as_str()));
    }

    /// Given Auto-Save decided to write a completed day, and a manual save of the same day landed
    /// before the automatic one took the save manager and the gate
    /// When the automatic write runs
    /// Then it finds nothing left to write under the gate and writes nothing: no duplicate, and no
    ///   acknowledgement of a save it did not make.
    #[test]
    fn a_manual_save_that_lands_first_leaves_the_automatic_one_nothing_to_write() {
        use crate::application::saving::persist_active_game_if_due;
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, _save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let token = state.get_game(|g| g.career_token).unwrap();
        let mut manager = saves.lock().unwrap();
        crate::application::saving::persist_active_game(&state, &mut manager).expect("manual save");
        let writes = count_writes(&state);

        let outcome = persist_active_game_if_due(&state, &mut manager, token).expect("no error");

        assert_eq!(outcome, None);
        assert_eq!(writes.load(Ordering::SeqCst), 0, "no second write");
    }

    /// Given a completed day is unsaved but the career that played it is no longer the open one
    /// When the automatic write runs for the old career's token
    /// Then nothing is written: a write is never made on behalf of another career.
    #[test]
    fn an_automatic_write_for_a_replaced_career_writes_nothing() {
        use crate::application::saving::persist_active_game_if_due;
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, _save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let token = state.get_game(|g| g.career_token).unwrap();
        let writes = count_writes(&state);
        let mut manager = saves.lock().unwrap();

        let outcome =
            persist_active_game_if_due(&state, &mut manager, token + 1).expect("no error");

        assert_eq!(outcome, None);
        assert_eq!(writes.load(Ordering::SeqCst), 0);
    }

    /// Given Auto-Save passed its eligibility checks for a completed day, and a manual save of that
    /// day lands before the automatic write takes the save manager
    /// When `after_completed_day` carries on
    /// Then it reports no new day and writes nothing: the production path itself re-checks under the
    ///   gate (reverting it to the unconditional write makes this fail with a second `Saved`).
    #[test]
    fn the_production_path_writes_nothing_when_a_manual_save_overtakes_it() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let writes = count_writes(&state);

        let outcome = after_completed_day_checked_by(&state, &saves, true, &|| {
            let mut manager = saves.lock().unwrap();
            crate::application::saving::persist_active_game(&state, &mut manager)
                .expect("the manual save");
        });

        assert_eq!(outcome, Outcome::NoNewDay);
        assert_eq!(writes.load(Ordering::SeqCst), 1, "the manual save only");
        assert_eq!(date(&reload(&saves, &save_id)), date(&state));
    }

    /// Given Auto-Save passed its eligibility checks for a completed day in career A, and career B is
    /// opened before the automatic write takes the save manager
    /// When `after_completed_day` carries on
    /// Then it writes nothing: B's session never overwrites A's file or claims A's day.
    #[test]
    fn the_production_path_writes_nothing_when_the_career_is_replaced_under_it() {
        use std::sync::atomic::Ordering;
        let directory = TempDir::new().expect("dir");
        let (state, saves, first_id) = career(&directory);
        let first_file_date = date(&reload(&saves, &first_id));
        let second_id = saves
            .lock()
            .unwrap()
            .create_save(&game_with_spatial_fixture(), "second")
            .expect("second save");
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let writes = count_writes(&state);

        let outcome = after_completed_day_checked_by(&state, &saves, true, &|| {
            let mut manager = saves.lock().unwrap();
            crate::application::career::load_saved_career(&state, &mut manager, &second_id, None)
                .expect("the second career opens");
        });

        assert_eq!(outcome, Outcome::NoNewDay);
        assert_eq!(writes.load(Ordering::SeqCst), 0);
        assert_eq!(date(&reload(&saves, &first_id)), first_file_date);
        assert_eq!(state.get_save_id().as_deref(), Some(second_id.as_str()));
    }
}
