//! The FM24 world, installed from inside the game.
//!
//! The player's own `world.db` is turned into a playable world on their machine by the
//! `fm24-adapter` crate; this file only finds the source, picks the directories and runs the work
//! off the UI thread. Neither `world.db` nor the world built from it is ever part of the build.

use std::path::{Path, PathBuf};

use log::{info, warn};
use serde::Serialize;
use tauri::Manager;

/// Environment variable naming a `world.db`, for a source that lives outside the usual places.
const WORLD_DB_ENV: &str = "APFM_WORLD_DB";

/// Directory the importer writes its sidecars into. The registry lives beside them, not in
/// `databases/`, which the world listing reads as a directory of playable worlds.
const WORK_DIR: &str = "fm24-import";

/// Where the external player registry is written and read. Produced locally from the player's own
/// `world.db`; never shipped, never committed.
pub fn registry_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir
        .join(WORK_DIR)
        .join(fm24_adapter::registry::REGISTRY_FILE_NAME)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fm24InstallStatus {
    pub installed: bool,
    pub outdated: bool,
    pub revision: Option<u32>,
    pub current_revision: u32,
    /// Players the installed world gives a recorded career; `None` when it has no history file.
    pub history_players: Option<u32>,
}

/// Whether this build may import a Football Manager save. `APFM_WORLD_IMPORT=off` at build time
/// makes the generated-world package; `vite.config.ts` reads the same variable to hide the screen.
fn world_import_offered(setting: Option<&str>) -> bool {
    setting != Some("off")
}

/// Is the FM24 world installed, and is it the current generation (else the screen offers to rebuild)?
#[tauri::command]
pub fn get_fm24_install_status(app_handle: tauri::AppHandle) -> Result<Fm24InstallStatus, String> {
    let app_data = app_handle
        .path()
        .app_data_dir()
        .map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    let status = fm24_adapter::install::install_status(&app_data.join("databases"));
    Ok(Fm24InstallStatus {
        installed: status.installed,
        outdated: status.outdated,
        revision: status.revision,
        current_revision: status.current_revision,
        history_players: status.history_players,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fm24WorldInstalled {
    pub world_id: String,
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
    pub checks_total: usize,
    /// Coverage of the external registry built beside the world.
    pub registry_players: usize,
    pub registry_eligible: usize,
    pub registry_free_agents: usize,
    pub registry_bytes: u64,
    /// The translation key describing why the registry could not be built, when the world itself
    /// installed. Search is then unavailable; the career is still playable.
    pub registry_error: Option<String>,
}

/// Where a `world.db` is looked for, best first: the explicit variable, the game's own data
/// directory, then the importer's default output in the project checkout.
fn source_candidates(app_data: Option<PathBuf>, home: Option<PathBuf>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(explicit) = std::env::var_os(WORLD_DB_ENV) {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(dir) = app_data {
        candidates.push(dir.join("fm24").join("world.db"));
    }
    if let Some(dir) = home {
        candidates.push(dir.join("apfootballmanager").join("data").join("world.db"));
    }
    candidates
}

/// The first `world.db` found where the game looks, or `None` so the screen can ask for the file.
#[tauri::command]
pub fn find_fm24_world_source(app_handle: tauri::AppHandle) -> Option<String> {
    let resolver = app_handle.path();
    source_candidates(resolver.app_data_dir().ok(), resolver.home_dir().ok())
        .into_iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Builds the FM24 world from `world_db` (or the first source found) and installs it among the
/// world databases. The build takes a couple of seconds and holds a few hundred MB, so it runs on
/// a blocking thread rather than the async executor.
#[tauri::command]
pub async fn install_fm24_world(
    app_handle: tauri::AppHandle,
    world_db: Option<String>,
) -> Result<Fm24WorldInstalled, String> {
    info!(
        "[cmd] install_fm24_world: explicit_source={}",
        world_db.is_some()
    );
    if !world_import_offered(option_env!("APFM_WORLD_IMPORT")) {
        return Err("be.error.fm24.importFailed".to_string());
    }
    let source = match world_db {
        Some(path) => PathBuf::from(path),
        None => find_fm24_world_source(app_handle.clone())
            .map(PathBuf::from)
            .ok_or_else(|| "be.error.fm24.worldDbMissing".to_string())?,
    };
    let app_data = app_handle
        .path()
        .app_data_dir()
        .map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    let work_dir = app_data.join(WORK_DIR);
    let databases_dir = app_data.join("databases");
    let registry_destination = registry_path(&app_data);
    let registry_source = source.clone();
    // The world is installed first so a registry failure cannot lose a playable world; the failure
    // is reported beside the success and the status command keeps reporting search as unavailable.
    let (installed, registry) = tauri::async_runtime::spawn_blocking(move || {
        let installed = fm24_adapter::install::install_world(&source, &work_dir, &databases_dir)?;
        let registry =
            fm24_adapter::registry::build_registry(&registry_source, &registry_destination);
        Ok::<_, String>((installed, registry))
    })
    .await
    .map_err(|_| "be.error.fm24.importFailed".to_string())??;
    Ok(installed_response(installed, registry))
}

/// The install response: the world's own fields, and either the registry's coverage or zero
/// coverage plus the translation key that says why search is unavailable.
fn installed_response(
    installed: fm24_adapter::install::Installed,
    registry: Result<fm24_adapter::registry::RegistryBuildReport, String>,
) -> Fm24WorldInstalled {
    let (registry_players, registry_eligible, registry_free_agents, registry_bytes, registry_error) =
        match registry {
            Ok(report) => (
                report.players_seen,
                report.eligible,
                report.free_agents,
                report.bytes,
                None,
            ),
            Err(error) => {
                warn!("[cmd] install_fm24_world: registry not built: {error}");
                (0, 0, 0, 0, Some(error))
            }
        };
    Fm24WorldInstalled {
        world_id: installed.world_id,
        path: installed.world_path.to_string_lossy().into_owned(),
        sha256: installed.sha256,
        bytes: installed.bytes,
        checks_total: installed.checks_total,
        registry_players,
        registry_eligible,
        registry_free_agents,
        registry_bytes,
        registry_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given the app data dir and the home dir, when listing candidates, then the game's own
    /// directory comes before the project checkout.
    #[test]
    fn the_games_own_directory_is_searched_before_the_checkout() {
        let candidates =
            source_candidates(Some(PathBuf::from("/data")), Some(PathBuf::from("/home/u")));

        let own = candidates.iter().position(|p| p.starts_with("/data"));
        let checkout = candidates.iter().position(|p| p.starts_with("/home/u"));
        assert!(own < checkout);
    }

    /// Given a world that installed and a registry that failed to build,
    /// When the install response is assembled,
    /// Then the world is still reported as installed, its coverage is zero and the failure key is
    /// carried so the screen can explain why search is unavailable.
    #[test]
    fn a_world_installs_even_when_the_registry_fails() {
        let installed = fm24_adapter::install::Installed {
            world_path: PathBuf::from("/data/databases/fm24.db"),
            world_id: "fm24".to_string(),
            sha256: "abc".to_string(),
            bytes: 1_024,
            checks_total: 23,
        };
        let response = installed_response(
            installed,
            Err("be.error.fm24.registryBuildFailed".to_string()),
        );

        assert_eq!(response.world_id, "fm24");
        assert_eq!(response.bytes, 1_024);
        assert_eq!(response.checks_total, 23);
        assert_eq!(response.registry_players, 0);
        assert_eq!(
            response.registry_error.as_deref(),
            Some("be.error.fm24.registryBuildFailed")
        );
    }

    /// Given the build setting, when it is `off`, then no import is offered; any other build,
    /// including the default one, offers it.
    #[test]
    fn only_the_generated_world_build_refuses_an_import() {
        assert!(!world_import_offered(Some("off")));
        assert!(world_import_offered(None));
        assert!(world_import_offered(Some("on")));
    }
}
