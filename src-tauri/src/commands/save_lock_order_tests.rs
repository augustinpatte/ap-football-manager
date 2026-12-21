//! The lock order of the save path: the save manager first, then the application gate.
//!
//! Replay finalisation used to take the gate and then the save manager, while a manual save, a
//! close and an automatic save take them the other way round. Each test pauses a finalisation at
//! the moment before its replay is written (a barrier, not a sleep), runs a rival against it and
//! demands that both finish within a bound. On the old order the rival holds the save manager and
//! waits for the gate while the finalisation holds the gate and waits for the save manager.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::{Duration, Instant};

use db::save_manager::SaveManager;
use domain::league::FixtureStatus;
use ofm_core::state::StateManager;
use tempfile::TempDir;

use super::spatial_match::tests::game_with_spatial_fixture;
use super::spatial_match::{finish_spatial_replay_gated, seam, simulate_spatial_match_gated};
use crate::application::autosave::{after_completed_day, Outcome};
use crate::application::live_match::start_live_match_with_identity;
use crate::application::saving::{close_session, persist_active_game, CloseOutcome, CloseRequest};
use crate::SaveManagerState;

const COMPETITION: &str = "competition-m12-1";
const FIXTURE: &str = "fixture-m12-1";
/// Long enough for a loaded machine, short enough that a deadlock fails the test, not the run.
const BOUND: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug)]
enum Finalisation {
    /// The "watch live" path: the match is simulated and finalised in one command.
    Simulated,
    /// The 2D viewer path: a prepared replay is applied.
    Prepared,
}

#[derive(Clone, Copy, Debug)]
enum Rival {
    ManualSave,
    SaveAndClose,
    AutoSave,
}

struct Career {
    _directory: TempDir,
    directory_path: std::path::PathBuf,
    state: Arc<StateManager>,
    saves: Arc<SaveManagerState>,
    save_id: String,
}

fn career(finalisation: Finalisation) -> Career {
    let directory = TempDir::new().expect("dir");
    let game = game_with_spatial_fixture();
    let mut manager = SaveManager::init(directory.path()).expect("save manager");
    let save_id = manager.create_save(&game, "lock order").expect("save");
    let state = Arc::new(StateManager::new());
    state.set_save_id(save_id.clone());
    state.set_game(game.clone());
    start_live_match_with_identity(
        &state,
        0,
        "instant",
        false,
        Some(COMPETITION),
        Some(FIXTURE),
    )
    .expect("a live session");
    if matches!(finalisation, Finalisation::Prepared) {
        let prepared = state
            .get_game(|game| {
                ofm_core::spatial_runner::build_selected_fixture_replay(
                    game,
                    0,
                    COMPETITION,
                    FIXTURE,
                )
            })
            .expect("game")
            .expect("replay");
        state.set_spatial_replay(prepared);
    }
    Career {
        directory_path: directory.path().to_path_buf(),
        _directory: directory,
        state,
        saves: Arc::new(SaveManagerState(Mutex::new(manager))),
        save_id,
    }
}

/// What a rival did, as the tests below need it.
#[derive(Debug)]
enum Done {
    Saved,
    Closed,
    Refused,
}

fn run_rival(rival: Rival, state: &StateManager, saves: &SaveManagerState) -> Done {
    match rival {
        // The body of the `save_game` command.
        Rival::ManualSave => {
            let mut manager = saves.0.lock().expect("lock");
            match persist_active_game(state, &mut manager) {
                Ok(_) => Done::Saved,
                Err(_) => Done::Refused,
            }
        }
        // The body of the `close_session` command.
        Rival::SaveAndClose => {
            let mut manager = saves.0.lock().expect("lock");
            match close_session(state, &mut manager, CloseRequest::Save) {
                Ok(CloseOutcome::Closed) => Done::Closed,
                Ok(CloseOutcome::NeedsDecision) => Done::Refused,
                Err(_) => Done::Refused,
            }
        }
        Rival::AutoSave => match after_completed_day(state, &saves.0, true) {
            Outcome::Saved(_) => Done::Saved,
            _ => Done::Refused,
        },
    }
}

fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(1_500);
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        std::thread::yield_now();
    }
    condition()
}

fn finished<T>(label: &str, done: Receiver<T>) -> T {
    done.recv_timeout(BOUND)
        .unwrap_or_else(|_| panic!("{label} did not finish within {BOUND:?}: a lock cycle"))
}

/// Pauses the finalisation before its replay is written, starts `rival`, lets the finalisation go
/// on, and returns what the rival did once both are done. Panics if either is still stuck after
/// `BOUND`.
fn rival_meets_paused_finalisation(finalisation: Finalisation, rival: Rival) -> (Career, Done) {
    let career = career(finalisation);
    let (reached_tx, reached) = channel::<()>();
    let (release, release_rx) = channel::<()>();
    seam::set_before_the_replay_is_written(
        &career.state,
        Box::new(move || {
            reached_tx.send(()).expect("reached");
            let _ = release_rx.recv();
        }),
    );

    let (finalised_tx, finalised) = channel();
    let (state, saves) = (career.state.clone(), career.saves.clone());
    std::thread::spawn(move || {
        let result = match finalisation {
            Finalisation::Simulated => simulate_spatial_match_gated(&state, &saves),
            Finalisation::Prepared => finish_spatial_replay_gated(&state, &saves),
        };
        let _ = finalised_tx.send(result.map(|_| ()));
    });
    reached
        .recv_timeout(BOUND)
        .expect("the finalisation reached the replay write");

    let (rival_tx, rival_done) = channel();
    let (started_tx, started): (Sender<()>, Receiver<()>) = channel();
    let (state, saves) = (career.state.clone(), career.saves.clone());
    std::thread::spawn(move || {
        started_tx.send(()).expect("started");
        let _ = rival_tx.send(run_rival(rival, &state, &saves));
    });
    started.recv_timeout(BOUND).expect("the rival started");
    // Where the old order is wrong: the rival now holds the save manager and waits for the gate.
    // Under the right order the finalisation holds the save manager, so this is true at once.
    assert!(
        wait_until(|| matches!(career.saves.0.try_lock(), Err(TryLockError::WouldBlock))),
        "the save manager is held by one of them"
    );
    release.send(()).expect("release the finalisation");

    finished("the finalisation", finalised).expect("the finalisation succeeds");
    let done = finished("the rival", rival_done);
    (career, done)
}

fn stored_career(career: &Career) -> ofm_core::game::Game {
    SaveManager::init(&career.directory_path)
        .expect("fresh save manager")
        .load_game(&career.save_id)
        .expect("the saved career loads")
}

fn assert_replay_and_career_are_stored(career: &Career, expect_completed: bool) {
    let mut reader = SaveManager::init(&career.directory_path).expect("fresh save manager");
    assert!(
        reader
            .load_match_replay(&career.save_id, COMPETITION, FIXTURE)
            .expect("replay read")
            .is_some(),
        "the replay of the finished match is in the save"
    );
    if expect_completed {
        let game = stored_career(career);
        assert_eq!(
            game.competitions[0].fixtures[0].status,
            FixtureStatus::Completed,
            "the file holds the finished match, not the state before it"
        );
    }
}

/// Given a match is finalised and paused just before its replay is written
/// When a manual save is requested at that moment
/// Then neither deadlocks, and the file holds the finished match and its replay.
#[test]
fn a_manual_save_during_a_simulated_finalisation_neither_deadlocks_nor_loses_the_replay() {
    let (career, done) =
        rival_meets_paused_finalisation(Finalisation::Simulated, Rival::ManualSave);
    assert!(matches!(done, Done::Saved), "{done:?}");
    assert_replay_and_career_are_stored(&career, true);
}

/// Given a prepared replay is applied and paused just before its replay is written
/// When a manual save is requested at that moment
/// Then neither deadlocks, and the file holds the finished match and its replay.
#[test]
fn a_manual_save_during_a_prepared_replay_finalisation_neither_deadlocks_nor_loses_the_replay() {
    let (career, done) = rival_meets_paused_finalisation(Finalisation::Prepared, Rival::ManualSave);
    assert!(matches!(done, Done::Saved), "{done:?}");
    assert_replay_and_career_are_stored(&career, true);
}

/// Given a prepared replay is applied and paused just before its replay is written
/// When the player saves and closes at that moment
/// Then the close completes only after the file holds the finished match, and the replay is kept.
#[test]
fn a_save_and_close_during_a_finalisation_closes_over_the_finished_match() {
    let (career, done) =
        rival_meets_paused_finalisation(Finalisation::Prepared, Rival::SaveAndClose);
    assert!(matches!(done, Done::Closed), "{done:?}");
    assert!(
        career.state.get_game(|_| ()).is_none(),
        "the career was surrendered"
    );
    assert_replay_and_career_are_stored(&career, true);
}

/// Given a match is finalised and paused just before its replay is written
/// When an automatic save runs at that moment
/// Then neither deadlocks, and the file holds the finished match and its replay.
#[test]
fn an_automatic_save_during_a_finalisation_neither_deadlocks_nor_loses_the_replay() {
    let (career, done) = rival_meets_paused_finalisation(Finalisation::Simulated, Rival::AutoSave);
    // The finalisation has ended its match, so the day is complete and the save is written.
    assert!(matches!(done, Done::Saved), "{done:?}");
    assert_replay_and_career_are_stored(&career, true);
}

/// Given a finalisation is paused before its replay is written
/// When a second finalisation of the same session is requested
/// Then it is refused without a second result, and the first still stores its replay once.
#[test]
fn a_double_finish_during_the_replay_write_is_refused_and_stores_one_replay() {
    let career = career(Finalisation::Prepared);
    let (reached_tx, reached) = channel::<()>();
    let (release, release_rx) = channel::<()>();
    seam::set_before_the_replay_is_written(
        &career.state,
        Box::new(move || {
            reached_tx.send(()).expect("reached");
            let _ = release_rx.recv();
        }),
    );
    let (tx, first) = channel();
    let (state, saves) = (career.state.clone(), career.saves.clone());
    std::thread::spawn(move || {
        let _ = tx.send(finish_spatial_replay_gated(&state, &saves).map(|_| ()));
    });
    reached.recv_timeout(BOUND).expect("reached");
    let (tx, second) = channel();
    let (state, saves) = (career.state.clone(), career.saves.clone());
    std::thread::spawn(move || {
        let _ = tx.send(finish_spatial_replay_gated(&state, &saves).map(|_| ()));
    });
    release.send(()).expect("release");

    finished("the first finish", first).expect("the first finish succeeds");
    let refused = finished("the second finish", second).expect_err("the second is refused");
    assert!(
        refused == "be.error.noActiveLiveMatch" || refused == "be.error.spatialReplay.notPrepared",
        "{refused}"
    );
    assert_replay_and_career_are_stored(&career, false);
    assert_eq!(
        career
            .state
            .get_game(|g| g.competitions[0].standings[0].played),
        Some(1),
        "the match was applied once"
    );
}
