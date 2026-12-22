//! Stops the application closing over a career the file does not hold.
//!
//! Closing can start from the window's red button or from Cmd+Q; neither passes through a screen, so
//! the guard lives here, where both arrive. It asks the
//! state (not the renderer) whether the file holds the running career, and when it does not, it
//! keeps the application open and tells the screen to ask the player. The answer comes back
//! through the `close_session` command, which decides again under the state's locks.

use ofm_core::state::StateManager;
use std::sync::Arc;
use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent, Wry};

use crate::SaveManagerState;

/// The event the screen listens for: the file does not hold the latest state, ask the player.
pub const DECISION_NEEDED_EVENT: &str = "close-needs-decision";

/// The id of the application menu's Quit item, which replaces the system's own.
const QUIT_MENU_ID: &str = "app-quit";

/// The default application menu, with its Quit item replaced by one the guard hears.
///
/// macOS's own Quit (Cmd+Q) calls `terminate:`, which ends the process without asking any window to
/// close and without an exit request the application can refuse: a career the file does not hold
/// would be lost with no prompt. An ordinary menu item with the same shortcut reaches
/// [`on_menu_event`] instead. The label is replaced with the player's language by
/// [`set_quit_menu_text`] once the screen has it.
pub fn build_menu(handle: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::default(handle)?;
    let name = handle
        .config()
        .product_name
        .clone()
        .unwrap_or_else(|| "AP Football Manager".to_string());
    if let Some(MenuItemKind::Submenu(app_menu)) = menu.items()?.into_iter().next() {
        if let Some(last @ MenuItemKind::Predefined(_)) = app_menu.items()?.into_iter().last() {
            app_menu.remove(&last)?;
        }
        let quit = MenuItem::with_id(
            handle,
            QUIT_MENU_ID,
            format!("Quit {name}"),
            true,
            Some("CmdOrCtrl+Q"),
        )?;
        app_menu.append(&quit)?;
    }
    Ok(menu)
}

pub fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    if event.id().as_ref() != QUIT_MENU_ID {
        return;
    }
    let Some(state) = app.try_state::<Arc<StateManager>>() else {
        app.exit(0);
        return;
    };
    if must_wait(&state) {
        let _ = app.emit(DECISION_NEEDED_EVENT, ());
    } else {
        app.exit(0);
    }
}

/// Puts the Quit item's label in the player's language (the screen owns the translations).
#[tauri::command]
pub fn set_quit_menu_text(app: AppHandle, text: String) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let items = menu.items().map_err(|e| e.to_string())?;
    if let Some(MenuItemKind::Submenu(app_menu)) = items.into_iter().next() {
        for item in app_menu.items().map_err(|e| e.to_string())? {
            if let MenuItemKind::MenuItem(quit) = item {
                if quit.id().as_ref() == QUIT_MENU_ID {
                    quit.set_text(&text).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    Ok(())
}

/// Whether a close that arrives now must wait for the player.
///
/// A career the file already holds is surrendered in the same step (under the state's locks), so a
/// write that arrives after the decision finds no career instead of landing in a session that is
/// about to be dropped. A career it does not hold is kept, and so is the application.
pub(crate) fn must_wait(state: &StateManager) -> bool {
    !state.clear_game_if_saved() && state.get_game(|_| ()).is_some()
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

/// The last thing the application hears when macOS ends it (Dock Quit, logout, shutdown). Those
/// never ask: they arrive here directly, past every guard above, and after a close the guard did
/// decide there is no career left to look at.
fn on_exit(app: &AppHandle) {
    let (Some(state), Some(saves)) = (
        app.try_state::<Arc<StateManager>>(),
        app.try_state::<Arc<SaveManagerState>>(),
    ) else {
        return;
    };
    let enabled = crate::commands::settings::auto_save_enabled(app);
    if let Err(key) = crate::application::autosave::before_termination(&state, &saves.0, enabled) {
        log::warn!("[autosave] the career could not be saved as the application ended: {key}");
    }
}

/// The application-level quit (Cmd+Q): it can arrive without any window asking to close. A code
/// means the application itself asked to exit and was already decided.
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    if matches!(event, RunEvent::Exit) {
        on_exit(app);
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::must_wait;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use ofm_core::clock::GameClock;
    use ofm_core::game::Game;
    use ofm_core::state::StateManager;

    fn state_with_a_career() -> StateManager {
        let mut manager = Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "GB".into(),
        );
        manager.hire("t".into());
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 0, 0, 0).unwrap());
        let state = StateManager::new();
        state.set_game(Game::new(clock, manager, vec![], vec![], vec![], vec![]));
        state
    }

    /// Given the application with no career open,
    /// When a close arrives,
    /// Then it need not wait.
    #[test]
    fn a_close_with_no_career_does_not_wait() {
        assert!(!must_wait(&StateManager::new()));
    }

    /// Given a career the file holds,
    /// When a close arrives,
    /// Then it need not wait, and the career is surrendered in the same step: a later write is
    ///   refused instead of landing in a session that is being dropped.
    #[test]
    fn a_close_over_a_saved_career_surrenders_it() {
        let state = state_with_a_career();
        state.note_current_state_saved();

        assert!(!must_wait(&state));

        assert!(state.get_game(|_| ()).is_none());
        assert!(state.update_game(|_| ()).is_none());
    }

    /// Given a career with a change the file does not hold,
    /// When a close arrives,
    /// Then it waits for the player and the career, with the change, is untouched.
    #[test]
    fn a_close_over_an_unsaved_change_waits_and_keeps_the_career() {
        let state = state_with_a_career();
        state.note_current_state_saved();
        state.update_game(|g| g.manager.satisfaction = 1);

        assert!(must_wait(&state));

        assert_eq!(state.get_game(|g| g.manager.satisfaction), Some(1));
    }

    /// Given a career that was never recorded as written,
    /// When a close arrives,
    /// Then it waits: the guard never assumes a save it has no record of.
    #[test]
    fn a_close_over_a_career_with_no_record_of_a_save_waits() {
        assert!(must_wait(&state_with_a_career()));
    }

    /// The names the screen and the backend agree on: a mismatch passes every test that mocks one
    /// side, and the dialog would simply never open.
    #[test]
    fn the_event_and_the_wire_names_are_the_ones_the_screen_uses() {
        assert_eq!(super::DECISION_NEEDED_EVENT, "close-needs-decision");
        let request: crate::application::saving::CloseRequest =
            serde_json::from_str("\"ifSaved\"").expect("ifSaved");
        assert_eq!(request, crate::application::saving::CloseRequest::IfSaved);
        for word in ["save", "discard"] {
            serde_json::from_str::<crate::application::saving::CloseRequest>(&format!(
                "\"{word}\""
            ))
            .expect(word);
        }
        assert_eq!(
            serde_json::to_string(&crate::application::saving::CloseOutcome::NeedsDecision)
                .unwrap(),
            "\"needsDecision\""
        );
        assert_eq!(
            serde_json::to_string(&crate::application::saving::CloseOutcome::Closed).unwrap(),
            "\"closed\""
        );
    }
}
