use db::save_manager::SaveManager;
use ofm_core::state::StateManager;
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
        persist_game_under_operation(state, save_manager, &operation)?;
    }
    state.clear_game();
    state.clear_save_id();
    Ok(saved)
}

/// Persist the active career under the live-session idle gate.
pub fn persist_active_game(
    state: &StateManager,
    save_manager: &mut SaveManager,
) -> Result<(), String> {
    let operation = super::live_session::savable_operation(state)?;
    persist_game_under_operation(state, save_manager, &operation)
}

// Ordinary saves and save-on-exit snapshot dirty journal ids before I/O, then
// remove only the flushed ids so concurrent new posts remain dirty. The guard
// token keeps this shared flush protocol inside its caller's idle gate.
fn persist_game_under_operation(
    state: &StateManager,
    save_manager: &mut SaveManager,
    _operation: &MutexGuard<'_, ()>,
) -> Result<(), String> {
    let save_id = state
        .get_save_id()
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "be.error.noActiveSaveSession".to_string())?;
    let SaveSnapshot {
        game,
        flushed,
        folded,
        in_progress,
    } = snapshot_for_save(state)?;
    let stats = state
        .get_stats_state(|stats| stats.clone())
        .unwrap_or_default();
    save_manager.save_game_with_stats_and_match(&game, &stats, &save_id, in_progress.as_ref())?;
    let flushed: HashSet<String> = flushed.into_iter().collect();
    state.update_game(|live| {
        live.cash_journal_dirty_ids
            .retain(|id| !flushed.contains(id));
        // Only the fold this save carried: a later rollover's is still owed to the file.
        if live.cash_journal_fold_pending == folded {
            live.cash_journal_fold_pending = None;
        }
    });
    Ok(())
}

/// The career and the match in progress, read as one moment (see [`snapshot_for_save`]).
pub(crate) struct SaveSnapshot {
    pub game: ofm_core::game::Game,
    /// The journal ids this snapshot carries, to be cleared once it is written.
    pub flushed: Vec<String>,
    pub folded: Option<String>,
    pub in_progress: Option<db::interactive_match_repo::StoredMatch>,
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
            let in_progress = match_in_progress(state);
            (
                game.clone(),
                game.cash_journal_dirty_ids.clone(),
                game.cash_journal_fold_pending.clone(),
                in_progress,
            )
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
        .and_then(|(game, flushed, folded, in_progress)| {
            Ok(SaveSnapshot {
                game,
                flushed,
                folded,
                in_progress: in_progress?,
            })
        })
}

/// The interactive match to store with the career, or `None` when no match is being played (which
/// clears any checkpoint an earlier save left, so a finished match is never resumable).
fn match_in_progress(
    state: &StateManager,
) -> Result<Option<db::interactive_match_repo::StoredMatch>, String> {
    use ofm_core::interactive_match::saved::{self, RoundBaselines};
    let Some(baselines) = state.with_live_match(|session| RoundBaselines::of(session)) else {
        return Ok(None);
    };
    let stored = state.with_interactive_match(|m| {
        saved::encode(m, baselines).map(|payload| db::interactive_match_repo::StoredMatch {
            competition_id: m.identity().competition_id.clone(),
            fixture_id: m.identity().fixture_id.clone(),
            payload,
        })
    });
    match stored {
        None => Ok(None),
        Some(result) => result.map(Some).map_err(|e| e.translation_key()),
    }
}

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

    pub(super) fn after_the_career_is_read(state: &StateManager) {
        let guard = HOOK.lock().unwrap_or_else(|e| e.into_inner());
        match guard.as_ref() {
            Some((address, hook)) if *address == std::ptr::from_ref(state) as usize => hook(),
            _ => {}
        }
    }
}
