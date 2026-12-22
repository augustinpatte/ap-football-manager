//! Advance the career to a chosen date. The work is `application::fast_forward`; this is the
//! Tauri surface: a command that runs it off the webview thread and reports progress as events.

use std::sync::Arc;

use tauri::{AppHandle, Emitter, State};

use super::autosave::then_autosave;
use crate::SaveManagerState;

use crate::application::fast_forward::{self, FastForwardResponse};
use ofm_core::fast_forward::FastForwardRequest;
use ofm_core::state::StateManager;

/// Event carrying an `ofm_core::fast_forward::FastForwardProgress` while a run is in progress.
pub const FAST_FORWARD_PROGRESS_EVENT: &str = "fast-forward-progress";

pub fn fast_forward_to_date_internal(
    state: &StateManager,
    request: &FastForwardRequest,
    emit_progress: &mut dyn FnMut(&ofm_core::fast_forward::FastForwardProgress),
) -> Result<FastForwardResponse, String> {
    fast_forward::fast_forward(state, request, emit_progress)
}

/// How often a long run writes the career while it plays: a crash, or a quit from the Dock that the
/// application cannot intercept, loses at most this much play. A save takes 0.15 to 0.2 s on the
/// shipped 440-club world (27 MB) and about a second on the largest careers, so one every half
/// minute costs under one to three per cent of the run (RC31 `perf_baseline`: `autosave_cost`).
#[cfg(not(test))]
const CHECKPOINT_EVERY: std::time::Duration = std::time::Duration::from_secs(30);
#[cfg(test)]
const CHECKPOINT_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);

/// The event and payload a checkpoint outcome is announced with: the same two events a single-day
/// Auto-Save uses, so the screen needs no second listener. A saved checkpoint carries its stamp as
/// the screen reads it (`career_token`, `state_revision`); a failure carries the translation key.
fn checkpoint_event(outcome: fast_forward::CheckpointOutcome) -> (&'static str, serde_json::Value) {
    match outcome {
        fast_forward::CheckpointOutcome::Saved(stamp) => (
            super::autosave::AUTOSAVE_SAVED_EVENT,
            serde_json::json!({
                "career_token": stamp.career_token,
                "state_revision": stamp.state_revision,
            }),
        ),
        fast_forward::CheckpointOutcome::Failed(key) => (
            super::autosave::AUTOSAVE_FAILED_EVENT,
            serde_json::Value::String(key),
        ),
    }
}

/// Play every day up to `request.target_date`, as far as the policy allows. Runs on a blocking
/// worker so the days never freeze the webview, and tells it where the run stands through
/// [`FAST_FORWARD_PROGRESS_EVENT`].
#[tauri::command]
pub async fn fast_forward_to_date(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    saves: State<'_, Arc<SaveManagerState>>,
    request: FastForwardRequest,
) -> Result<FastForwardResponse, String> {
    let state = state.inner().clone();
    let saves = saves.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut announce = |progress: &ofm_core::fast_forward::FastForwardProgress| {
            let _ = app.emit(FAST_FORWARD_PROGRESS_EVENT, progress);
        };
        // With Auto-Save on, the career is also written while the run plays (see `CHECKPOINT_EVERY`),
        // under the lock order every save follows: the save manager first, then the run's gate.
        // One more save at the end, whatever stopped the run: the latest completed day.
        let played = if super::settings::auto_save_enabled(&app) {
            match saves.0.lock() {
                Ok(mut manager) => {
                    // A checkpoint that landed or failed is told to the screen as it happens,
                    // not at the end of a run that may last minutes.
                    let mut report = |outcome: fast_forward::CheckpointOutcome| {
                        let (event, payload) = checkpoint_event(outcome);
                        let _ = app.emit(event, payload);
                    };
                    fast_forward::fast_forward_with_checkpoints(
                        &state,
                        &request,
                        &mut announce,
                        Some(fast_forward::Checkpoints {
                            manager: &mut manager,
                            every: CHECKPOINT_EVERY,
                            on_outcome: &mut report,
                        }),
                    )
                }
                Err(_) => fast_forward_to_date_internal(&state, &request, &mut announce),
            }
        } else {
            fast_forward_to_date_internal(&state, &request, &mut announce)
        };
        then_autosave(&app, &state, &saves, played)
    })
    .await
    .map_err(|err| format!("be.error.taskJoinFailed: {err}"))?
}

/// Ask the running fast-forward to stop at the next day boundary. `false` when none is running.
#[tauri::command]
pub fn cancel_fast_forward() -> bool {
    fast_forward::request_cancel()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::saving::SavedStamp;

    /// Given a checkpoint of a long run landed at a known stamp
    /// When it is turned into the event the screen hears
    /// Then it is the "saved" event with exactly the stamp keys `onAutoSaved` guards on.
    #[test]
    fn a_saved_checkpoint_is_announced_with_the_stamp_the_screen_reads() {
        let stamp = SavedStamp {
            career_token: 7,
            state_revision: 42,
        };
        let (event, payload) = checkpoint_event(fast_forward::CheckpointOutcome::Saved(stamp));
        assert_eq!(event, "autosave-saved");
        assert_eq!(
            payload,
            serde_json::json!({ "career_token": 7, "state_revision": 42 })
        );
        // The adapter's payload is what the stamp serialises to anywhere else.
        assert_eq!(
            payload,
            serde_json::to_value(stamp).expect("a stamp serialises")
        );
    }

    /// Given a checkpoint failed with a translation key
    /// When it is turned into the event the screen hears
    /// Then it is the "failed" event whose payload is the bare key.
    #[test]
    fn a_failed_checkpoint_is_announced_as_its_translation_key() {
        let (event, payload) = checkpoint_event(fast_forward::CheckpointOutcome::Failed(
            "be.error.saveFailed".to_string(),
        ));
        assert_eq!(event, "autosave-failed");
        assert_eq!(payload, serde_json::json!("be.error.saveFailed"));
    }
}
