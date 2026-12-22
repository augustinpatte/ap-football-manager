//! Auto-Save at the Tauri surface: reads the player's setting, runs the application's save and
//! tells the screen when a save failed. The decision lives in `application::autosave`.

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter};

use crate::application::autosave::{after_completed_day, Outcome};
use crate::SaveManagerState;
use ofm_core::state::StateManager;

const ENCODE_FAILED: &str = "be.error.gamePersistence.loadFailed";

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
        autosave(app, state, saves);
    }
    result
}

/// [`then_autosave`] for the answers that carry the whole game: they are encoded for the screen
/// while the career is being written, instead of after it.
///
/// The two do not touch each other: the answer is the command's own copy, already made. The screen
/// still hears back only once the file holds the day.
pub fn encoded_with_autosave<T: Serialize + Send>(
    app: &AppHandle,
    state: &StateManager,
    saves: &SaveManagerState,
    result: Result<T, String>,
) -> Result<Response, String> {
    encoded_beside(result, || autosave(app, state, saves))
}

fn encoded_beside<T: Serialize + Send>(
    result: Result<T, String>,
    save: impl FnOnce(),
) -> Result<Response, String> {
    let answer = result?;
    std::thread::scope(|scope| {
        let encoding = scope.spawn(move || serde_json::to_string(&answer));
        save();
        encoding.join()
    })
    .map_err(|_| ENCODE_FAILED.to_string())?
    .map(Response::new)
    .map_err(|error| {
        log::error!("[autosave] the day's answer could not be encoded: {error}");
        ENCODE_FAILED.to_string()
    })
}

fn autosave(app: &AppHandle, state: &StateManager, saves: &SaveManagerState) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use tauri::ipc::{InvokeResponseBody, IpcResponse};

    fn text(response: Response) -> String {
        match response.body().expect("a body") {
            InvokeResponseBody::Json(text) => text,
            InvokeResponseBody::Raw(_) => panic!("the screen parses JSON"),
        }
    }

    /// Given a day that was played
    /// When its answer is encoded beside the save
    /// Then the screen receives exactly the JSON the plain command sent, and the save ran.
    #[test]
    fn the_answer_is_the_same_json_and_the_save_has_run() {
        let answer = serde_json::json!({ "action": "advanced", "results": [1, 2] });
        let saved = Cell::new(false);
        let response = encoded_beside(Ok(&answer), || saved.set(true)).expect("an answer");
        assert_eq!(text(response), answer.to_string());
        assert!(saved.get());
    }

    /// Given a day that was refused
    /// When the command answers
    /// Then the refusal is passed on as it is and nothing is saved.
    #[test]
    fn a_refused_day_is_not_saved() {
        let saved = Cell::new(false);
        let refused = encoded_beside::<()>(Err("be.error.x".into()), || saved.set(true));
        assert_eq!(refused.err().as_deref(), Some("be.error.x"));
        assert!(!saved.get());
    }
}
