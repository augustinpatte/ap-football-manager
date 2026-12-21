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
                    let mut report = |outcome: fast_forward::CheckpointOutcome| match outcome {
                        fast_forward::CheckpointOutcome::Saved(stamp) => {
                            let _ = app.emit(super::autosave::AUTOSAVE_SAVED_EVENT, stamp);
                        }
                        fast_forward::CheckpointOutcome::Failed(key) => {
                            let _ = app.emit(super::autosave::AUTOSAVE_FAILED_EVENT, key);
                        }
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
