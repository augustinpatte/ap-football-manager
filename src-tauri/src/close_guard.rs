//! Stops the application closing over a career the file does not hold.
//!
//! Closing can start from the window's red button, from Cmd+Q or from the dock's Quit; none of them
//! passes through a screen, so the guard lives here, where every one of them arrives. It asks the
//! state (not the renderer) whether the file holds the running career, and when it does not, it
//! keeps the application open and tells the screen to ask the player. The answer comes back
//! through the `close_session` command, which decides again under the state's locks.

use ofm_core::state::StateManager;
use std::sync::Arc;
use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent, Wry};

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
