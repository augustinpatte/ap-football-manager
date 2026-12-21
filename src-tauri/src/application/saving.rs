use db::save_manager::SaveManager;
use ofm_core::state::{SavedMarker, StateManager};
use std::collections::HashSet;
use std::sync::MutexGuard;

/// Keep exit atomic with start/finish and career replacement, including unsaved careers.
pub(crate) fn exit_to_menu(
    state: &StateManager,
    save_manager: &mut SaveManager,
) -> Result<bool, String> {
    let operation = super::live_session::savable_operation(state)?;
    let saved = state.get_save_id().is_some_and(|id| !id.is_empty());
    if saved {
        let (_, written) = persist_game_marked(state, save_manager, &operation)?;
        // The save does not stop the game: a write that landed after the snapshot is not in the
        // file. Clear only the state the file holds; otherwise keep it open and say so.
        let cleared = state.clear_game_if_marked(&written);
        // Already gone (another exit won): nothing is left to keep or to retry.
        if !cleared && state.get_game(|_| ()).is_some() {
            return Err("be.error.saveSupersededByLaterChange".to_string());
        }
    } else {
        state.clear_game();
    }
    state.clear_save_id();
    Ok(saved)
}

/// How the player wants the application closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseRequest {
    /// Close only if the file already holds everything: nothing is written, nothing is lost.
    IfSaved,
    /// Save, then close: the career is surrendered only once the file holds its latest state.
    Save,
    /// Close without saving: the one way a change is dropped, and only ever asked for explicitly.
    Discard,
}

/// What a close request did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseOutcome {
    /// The session is gone (or there was none): nothing can write to it any more.
    Closed,
    /// The file does not hold the latest state: the player must choose between saving and
    /// discarding. The career is untouched.
    NeedsDecision,
}

/// A save that a late writer outruns is repeated this many times before it is reported; each pass
/// writes the newest state, so an ordinary burst of writes settles in one or two.
const CLOSE_SAVE_ATTEMPTS: usize = 4;

/// The one place the application decides whether it may close, and the only thing that surrenders
/// the career for a window close, a quit or a save-and-exit. The decision is the backend's: it
/// compares the live state with what the file holds under the state's own locks, so neither a
/// screen that has not yet heard of a write nor a clean-looking one can close over a change the
/// file never held. After `Closed`, a late write finds no career and is refused, not lost silently
/// into a session nobody will save.
pub(crate) fn close_session(
    state: &StateManager,
    save_manager: &mut SaveManager,
    request: CloseRequest,
) -> Result<CloseOutcome, String> {
    match request {
        CloseRequest::IfSaved => {
            // Behind any save already running: its marker is what this compares with.
            let _operation = super::live_session::operation();
            let closed = state.clear_game_if_saved() || state.get_game(|_| ()).is_none();
            if closed {
                state.clear_save_id();
                Ok(CloseOutcome::Closed)
            } else {
                Ok(CloseOutcome::NeedsDecision)
            }
        }
        CloseRequest::Save => save_then_close(state, save_manager),
        CloseRequest::Discard => {
            let _operation = super::live_session::operation();
            state.clear_game();
            state.clear_save_id();
            Ok(CloseOutcome::Closed)
        }
    }
}

fn save_then_close(
    state: &StateManager,
    save_manager: &mut SaveManager,
) -> Result<CloseOutcome, String> {
    // A match that is still being played moves on between a save and the comparison that follows
    // it, so the save would be outrun again and again. Closing is the player stepping away: the
    // match is paused (it is stored paused, and resumes as it was).
    let _ = state.with_interactive_match(|m| m.pause());
    for _ in 0..CLOSE_SAVE_ATTEMPTS {
        if state.get_game(|_| ()).is_none() {
            state.clear_save_id();
            return Ok(CloseOutcome::Closed);
        }
        let operation = super::live_session::savable_operation(state)?;
        let (_, written) = persist_game_marked(state, save_manager, &operation)?;
        if state.clear_game_if_marked(&written) {
            state.clear_save_id();
            return Ok(CloseOutcome::Closed);
        }
    }
    Err("be.error.saveSupersededByLaterChange".to_string())
}

/// The moment a save wrote: the career and the revision of the state the file now holds.
///
/// A save does not stop the game, so a later write can land while the file is being written. The
/// screen compares this stamp with what it shows before it says "saved", and an exit that clears the
/// career compares it with the live one: neither may treat a write that is not in the file as saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SavedStamp {
    pub career_token: u64,
    pub state_revision: u64,
}

/// Persist the active career under the live-session idle gate.
pub fn persist_active_game(
    state: &StateManager,
    save_manager: &mut SaveManager,
) -> Result<SavedStamp, String> {
    let operation = super::live_session::savable_operation(state)?;
    persist_game_under_operation(state, save_manager, &operation)
}

/// Auto-Save's write: [`persist_active_game`], but only if, once the gate is held, the career is
/// still `career_token` and a completed day is still unsaved. The caller decided to save before it
/// took the save manager and the gate; a manual save, a close or a career replacement can have run
/// in between, and a write that no longer has a reason would be a duplicate at best and, for a
/// replaced career, a write of the wrong career. `Ok(None)`: nothing to write, nothing written.
pub(crate) fn persist_active_game_if_due(
    state: &StateManager,
    save_manager: &mut SaveManager,
    career_token: u64,
) -> Result<Option<SavedStamp>, String> {
    let operation = super::live_session::savable_operation(state)?;
    let same_career = state.get_game(|game| game.career_token) == Some(career_token);
    if !same_career || !state.day_completed_since_save() {
        return Ok(None);
    }
    persist_game_under_operation(state, save_manager, &operation).map(Some)
}

/// A save made by a run that already holds the gate (a long fast-forward, at a day boundary). The
/// caller took the save manager before the gate, as every save does.
pub(crate) fn persist_under_held_gate(
    state: &StateManager,
    save_manager: &mut SaveManager,
    gate: &MutexGuard<'_, ()>,
) -> Result<SavedStamp, String> {
    persist_game_under_operation(state, save_manager, gate)
}

// Ordinary saves and save-on-exit snapshot dirty journal ids before I/O, then
// remove only the flushed ids so concurrent new posts remain dirty. The guard
// token keeps this shared flush protocol inside its caller's idle gate.
fn persist_game_under_operation(
    state: &StateManager,
    save_manager: &mut SaveManager,
    operation: &MutexGuard<'_, ()>,
) -> Result<SavedStamp, String> {
    persist_game_marked(state, save_manager, operation).map(|(stamp, _)| stamp)
}

/// [`persist_game_under_operation`], also returning the full marker of what the file now holds
/// (including the match in progress), which an exit compares with the live state before clearing it.
fn persist_game_marked(
    state: &StateManager,
    save_manager: &mut SaveManager,
    _operation: &MutexGuard<'_, ()>,
) -> Result<(SavedStamp, SavedMarker), String> {
    let save_id = state
        .get_save_id()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "be.error.noActiveSaveSession".to_string())?;
    let SaveSnapshot {
        game,
        flushed,
        folded,
        in_progress,
        marker,
    } = snapshot_for_save(state)?;
    #[cfg(test)]
    test_seam::after_the_snapshot_is_taken(state);
    let stamp = SavedStamp {
        career_token: game.career_token,
        state_revision: game.state_revision,
    };
    let stats = state
        .get_stats_state(|stats| stats.clone())
        .unwrap_or_default();
    save_manager.save_game_with_stats_and_match(&game, &stats, &save_id, in_progress.as_ref())?;
    state.note_saved(marker);
    let flushed: HashSet<String> = flushed.into_iter().collect();
    // Bookkeeping of what the file now holds, not a change the player made: the revision stays,
    // so the stamp this save returns still names the live state when nothing else was written.
    state.update_game_when(
        |live| {
            live.cash_journal_dirty_ids
                .retain(|id| !flushed.contains(id));
            // Only the fold this save carried: a later rollover's is still owed to the file.
            if live.cash_journal_fold_pending == folded {
                live.cash_journal_fold_pending = None;
            }
        },
        |_| false,
    );
    Ok((stamp, marker))
}

/// The career and the match in progress, read as one moment (see [`snapshot_for_save`]).
pub(crate) struct SaveSnapshot {
    pub game: ofm_core::game::Game,
    /// The journal ids this snapshot carries, to be cleared once it is written.
    pub flushed: Vec<String>,
    pub folded: Option<String>,
    pub in_progress: Option<db::interactive_match_repo::StoredMatch>,
    /// What the file will hold once this snapshot is written, read in the same moment.
    pub marker: SavedMarker,
}

/// The career and the match in progress as one moment.
///
/// Both are read inside the game lock, which is also what a talk to the squad holds when it
/// records the words and carries them onto the pitch (lock order: game, then match). Read one
/// after the other, a half-time talk could land between the two reads: the saved match would
/// hold the order the saved career has no record of, and the reloaded manager could give the
/// same talk again over it.
pub(crate) fn snapshot_for_save(state: &StateManager) -> Result<SaveSnapshot, String> {
    state
        .get_game(|game| {
            #[cfg(test)]
            test_seam::after_the_career_is_read(state);
            let (in_progress, match_progress) = match_in_progress(state);
            let marker = state.marker_for(game, match_progress);
            (
                game.clone(),
                game.cash_journal_dirty_ids.clone(),
                game.cash_journal_fold_pending.clone(),
                in_progress,
                marker,
            )
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
        .and_then(|(game, flushed, folded, in_progress, marker)| {
            Ok(SaveSnapshot {
                game,
                flushed,
                folded,
                in_progress: in_progress?,
                marker,
            })
        })
}

/// The interactive match to store with the career, or `None` when no match is being played (which
/// clears any checkpoint an earlier save left, so a finished match is never resumable), together
/// with how far that match had been played in the very lock hold that encoded it.
fn match_in_progress(
    state: &StateManager,
) -> (
    Result<Option<db::interactive_match_repo::StoredMatch>, String>,
    Option<ofm_core::interactive_match::MatchProgress>,
) {
    use ofm_core::interactive_match::saved::{self, RoundBaselines};
    let Some(baselines) = state.with_live_match(|session| RoundBaselines::of(session)) else {
        return (Ok(None), state.with_interactive_match(|m| m.progress()));
    };
    let stored = state.with_interactive_match(|m| {
        let encoded =
            saved::encode(m, baselines).map(|payload| db::interactive_match_repo::StoredMatch {
                competition_id: m.identity().competition_id.clone(),
                fixture_id: m.identity().fixture_id.clone(),
                payload,
            });
        (encoded, m.progress())
    });
    match stored {
        None => (Ok(None), None),
        Some((result, progress)) => (
            result.map(Some).map_err(|e| e.translation_key()),
            Some(progress),
        ),
    }
}

#[cfg(test)]
mod tests;

/// A seam for the test that puts a talk at the one moment a split read would let it in.
#[cfg(test)]
pub(crate) mod test_seam {
    use ofm_core::state::StateManager;
    use std::sync::Mutex;

    type Hook = Box<dyn Fn() + Send>;

    /// The hook, with the address of the state it is for: tests run side by side and only the
    /// one that set it may be interrupted.
    static HOOK: Mutex<Option<(usize, Hook)>> = Mutex::new(None);

    pub(crate) fn set(state: &StateManager, hook: Hook) {
        *HOOK.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((std::ptr::from_ref(state) as usize, hook));
    }

    pub(crate) fn clear() {
        *HOOK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Hooks run after the snapshot is taken and the game lock released: where a later write can
    /// land while the file is being written. One per state, by address, because tests run side by
    /// side and one slot would let the last to set it take the hook of another.
    static AFTER_SNAPSHOT: Mutex<Vec<(usize, Hook)>> = Mutex::new(Vec::new());

    fn address(state: &StateManager) -> usize {
        std::ptr::from_ref(state) as usize
    }

    pub(crate) fn set_after_the_snapshot(state: &StateManager, hook: Hook) {
        let mut hooks = AFTER_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        hooks.retain(|(at, _)| *at != address(state));
        hooks.push((address(state), hook));
    }

    pub(crate) fn clear_after_the_snapshot(state: &StateManager) {
        let mut hooks = AFTER_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        hooks.retain(|(at, _)| *at != address(state));
    }

    pub(super) fn after_the_snapshot_is_taken(state: &StateManager) {
        let hooks = AFTER_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, hook)) = hooks.iter().find(|(at, _)| *at == address(state)) {
            hook();
        }
    }

    pub(super) fn after_the_career_is_read(state: &StateManager) {
        let guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some((address, hook)) if *address == std::ptr::from_ref(state) as usize => hook(),
            _ => {}
        }
    }
}
