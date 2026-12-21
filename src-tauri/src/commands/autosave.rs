//! Auto-Save at the Tauri surface: reads the player's setting, runs the application's save and
//! tells the screen when a save failed. The decision lives in `application::autosave`.

use tauri::{AppHandle, Emitter};

use crate::application::autosave::{after_completed_day, Outcome};
use crate::SaveManagerState;
use ofm_core::state::StateManager;

/// Carries the translation key of why an automatic save did not write.
pub const AUTOSAVE_FAILED_EVENT: &str = "autosave-failed";

/// Announced after an automatic save has written the career, so the screen can say "Saved".
pub const AUTOSAVE_SAVED_EVENT: &str = "autosave-saved";

/// Passes `result` through; when it is a success, saves the career if Auto-Save is on and the day is
/// complete. A failed save is logged and announced, never turned into a failure of the day that
/// already happened.
pub fn then_autosave<T>(
    app: &AppHandle,
    state: &StateManager,
    saves: &SaveManagerState,
    result: Result<T, String>,
) -> Result<T, String> {
    if result.is_ok() {
        let enabled = super::settings::auto_save_enabled(app);
        match after_completed_day(state, &saves.0, enabled) {
            Outcome::Failed(key) => {
                log::warn!("[autosave] the career could not be saved: {key}");
                let _ = app.emit(AUTOSAVE_FAILED_EVENT, key);
            }
            Outcome::Saved(stamp) => {
                let _ = app.emit(AUTOSAVE_SAVED_EVENT, stamp);
            }
            Outcome::Off | Outcome::NoCareer | Outcome::MatchPending | Outcome::NoNewDay => {}
        }
    }
    result
}
