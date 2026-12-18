//! The player's recovery tools for a career: back it up, duplicate it, bring a copy back. Each is a
//! thin command over `SaveManager`, which owns the rules (see `db::save_backups`); none of them
//! touches the running career, and a failure is a translation key.

use db::save_backups::BackupInfo;
use db::save_index::SaveEntry;
use std::sync::Arc;
use tauri::State;

use crate::commands::game::map_save_manager_lock_error;
use crate::SaveManagerState;

#[tauri::command]
pub async fn list_save_backups(
    sm_state: State<'_, Arc<SaveManagerState>>,
) -> Result<Vec<BackupInfo>, String> {
    log::debug!("[cmd] list_save_backups");
    let sm = map_save_manager_lock_error(sm_state.0.lock())?;
    Ok(sm.list_backups())
}

#[tauri::command]
pub async fn backup_save(
    sm_state: State<'_, Arc<SaveManagerState>>,
    save_id: String,
) -> Result<BackupInfo, String> {
    log::info!("[cmd] backup_save: save_id={save_id}");
    let mut sm = map_save_manager_lock_error(sm_state.0.lock())?;
    sm.create_backup(&save_id)
}

#[tauri::command]
pub async fn duplicate_save(
    sm_state: State<'_, Arc<SaveManagerState>>,
    save_id: String,
    name: String,
) -> Result<SaveEntry, String> {
    log::info!("[cmd] duplicate_save: save_id={save_id}");
    let mut sm = map_save_manager_lock_error(sm_state.0.lock())?;
    sm.duplicate_save(&save_id, &name)
}

#[tauri::command]
pub async fn restore_save_backup(
    sm_state: State<'_, Arc<SaveManagerState>>,
    backup_id: String,
    name: String,
) -> Result<SaveEntry, String> {
    log::info!("[cmd] restore_save_backup: backup_id={backup_id}");
    let mut sm = map_save_manager_lock_error(sm_state.0.lock())?;
    sm.restore_backup(&backup_id, &name)
}
