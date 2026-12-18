//! Stops the application closing over a career the file does not hold.
//!
//! Closing can start from the window's red button, from Cmd+Q or from the dock's Quit; none of them
//! passes through a screen, so the guard lives here, where every one of them arrives. It asks the
//! state (not the renderer) whether the file holds the running career, and when it does not, it
//! keeps the application open and tells the screen to ask the player. The answer comes back
//! through the `close_session` command, which decides again under the state's locks.

use ofm_core::state::StateManager;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};

/// The event the screen listens for: the file does not hold the latest state, ask the player.
pub const DECISION_NEEDED_EVENT: &str = "close-needs-decision";

/// Whether a close that arrives now must wait for the player.
fn must_wait(state: &StateManager) -> bool {
    state.has_unsaved_changes()
}

pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    let Some(state) = app.try_state::<Arc<StateManager>>() else {
        return;
    };
    if must_wait(&state) {
        api.prevent_close();
        let _ = window.emit(DECISION_NEEDED_EVENT, ());
    }
}

/// The application-level quit (Cmd+Q, the dock menu): it can arrive without any window asking to
/// close. A code means the application itself asked to exit and was already decided.
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    let RunEvent::ExitRequested { api, code, .. } = event else {
        return;
    };
    if code.is_some() {
        return;
    }
    let Some(state) = app.try_state::<Arc<StateManager>>() else {
        return;
    };
    if must_wait(&state) {
        api.prevent_exit();
        let _ = app.emit(DECISION_NEEDED_EVENT, ());
    }
}
