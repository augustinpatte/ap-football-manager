//! Serialize the application's save, clock and live-session lifecycle operations.
//!
//! The desktop application owns one active game. Keeping the gate here avoids
//! making the persistence crate know about a transient live-match session. The
//! gate also closes the gap between checking the session and writing a save or
//! starting a match; finish holds it until the complete result is applied.
//!
//! Same-process callers queue while another operation holds the lock. After
//! acquiring it, save/exit/advance/start refuse if a live session is still present;
//! finish may take the session and apply it. Successful career installation uses
//! the same lock and discards the previous career's transient session. Ordinary
//! same-career writes retain it; `StateManager::clear_game` discards it on clear.
//! Exit holds the lock through both persistence and clearing the active state.
//!
//! ## Lock order
//!
//! `SaveManagerState` (the save files) → this gate → the state locks (game, then match).
//!
//! Every command that writes a save takes the save manager first and the gate second: a manual
//! save, an exit, a close, a load, a new career, the automatic save and the checkpoints of a
//! long fast-forward. A path that already holds the gate must therefore never wait for the save
//! manager; it takes the save manager *before* the gate (replay finalisation does, in
//! `commands::spatial_match`) or it does not write. The opposite order let a save that held the
//! save manager and waited for the gate meet a finalisation that held the gate and waited for
//! the save manager. `commands::save_lock_order_tests` pauses a finalisation just before its
//! replay write and runs each rival against it; they fail on the opposite order.
use ofm_core::state::StateManager;
use std::sync::{Mutex, MutexGuard};

static OPERATION: Mutex<()> = Mutex::new(());

pub(crate) fn operation() -> MutexGuard<'static, ()> {
    OPERATION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn ensure_idle(state: &StateManager) -> Result<(), String> {
    if state.with_live_match(|_| ()).is_some() {
        Err("be.error.liveMatch.inProgress".to_string())
    } else {
        Ok(())
    }
}

pub(crate) fn idle_operation(state: &StateManager) -> Result<MutexGuard<'static, ()>, String> {
    let guard = operation();
    ensure_idle(state)?;
    Ok(guard)
}

/// Whether the live session is an interactive match that can be checkpointed into a save.
fn checkpointable(state: &StateManager) -> bool {
    state
        .with_interactive_match(|m| m.checkpoint().is_ok())
        .unwrap_or(false)
}

/// Like [`idle_operation`] for saving: an interactive match in progress does not block a save
/// (it is stored with the career); any other live match still does.
pub(crate) fn savable_operation(state: &StateManager) -> Result<MutexGuard<'static, ()>, String> {
    let guard = operation();
    if state.with_live_match(|_| ()).is_some() && !checkpointable(state) {
        return Err("be.error.liveMatch.inProgress".to_string());
    }
    Ok(guard)
}

/// Drops a live match that no save can hold, so that the career it was started from can be written.
/// Only the end of the application does this: anywhere else the player finishes the match.
pub(crate) fn give_up_unsavable_match(state: &StateManager) {
    let _operation = operation();
    if state.with_live_match(|_| ()).is_some() && !checkpointable(state) {
        let _ = state.take_live_match();
    }
}
