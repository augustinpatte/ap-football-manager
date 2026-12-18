//! Recovery copies of a career: made on request, listed with what they are, and restored as a new
//! career. A copy is a consistent snapshot of the *committed* state (SQLite's own `VACUUM INTO`, so
//! a crash journal or a write in progress cannot produce a torn file), written under a temporary
//! name, proved readable, and only then given its final name. A failure leaves no partial file and
//! never touches the source.
//!
//! Two kinds are listed: those the player asked for (`backups/`) and the copy an upgrade makes
//! before it changes a career's schema (`<save>.db.pre-v063.bak`, beside the save). Neither is ever
//! pruned automatically except the oldest manual copies beyond a bound, and never the last usable one.

use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::game_database::GameDatabase;
use crate::save_index::validate_db_file;

/// How many manual copies of one career are kept; older ones go when a newer usable one exists.
pub const MAX_MANUAL_BACKUPS_PER_SAVE: usize = 10;

const BACKUPS_DIR: &str = "backups";
const MANUAL_MARK: &str = ".manual.";

pub const BACKUP_FAILED: &str = "be.error.saveBackup.failed";
pub const BACKUP_NOT_FOUND: &str = "be.error.saveBackup.notFound";
pub const BACKUP_UNUSABLE: &str = "be.error.saveBackup.unusable";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BackupKind {
    /// Made by the player's request.
    Manual,
    /// Made by the game before upgrading the career's schema.
    PreUpgrade,
}

/// What a recovery copy is, read from the copy itself.
#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    /// Names the copy for restore: its path relative to the saves folder.
    pub id: String,
    /// The career it is a copy of (empty when the copy cannot be read).
    pub save_id: String,
    pub kind: BackupKind,
    pub created_at: String,
    /// The schema the copy is at: what a rollback to an older build must be able to read.
    pub schema_version: Option<i64>,
    pub save_name: String,
    pub manager_name: String,
    pub team_name: String,
    pub size_bytes: u64,
    /// False when the copy cannot be read; `problem` then holds a translation key saying why.
    pub usable: bool,
    pub problem: Option<String>,
}

fn backups_dir(saves_dir: &Path) -> PathBuf {
    saves_dir.join(BACKUPS_DIR)
}

/// The copy's final name: the career, the moment (sortable, to the millisecond) and the kind.
fn manual_file_name(save_id: &str) -> String {
    let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
    format!("{save_id}{MANUAL_MARK}{stamp}.db")
}

fn is_pre_upgrade(name: &str) -> bool {
    name.contains(".db.pre-v063") && name.ends_with(".bak")
}

fn describe(saves_dir: &Path, path: &Path, kind: BackupKind) -> BackupInfo {
    let id = path
        .strip_prefix(saves_dir)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let meta = fs::metadata(path).ok();
    let created_at = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .map(|t| chrono::DateTime::<Utc>::from(t).to_rfc3339())
        .unwrap_or_default();
    let mut info = BackupInfo {
        id,
        save_id: String::new(),
        kind,
        created_at,
        schema_version: None,
        save_name: String::new(),
        manager_name: String::new(),
        team_name: String::new(),
        size_bytes: meta.map_or(0, |m| m.len()),
        usable: false,
        problem: None,
    };
    match validate_db_file(path) {
        Ok(entry) => {
            info.save_id = entry.id;
            info.save_name = entry.name;
            info.manager_name = entry.manager_name;
            info.team_name = entry.team_name;
            info.schema_version = entry.schema_version;
            info.usable = true;
        }
        Err(problem) => info.problem = Some(problem),
    }
    info
}

/// Every recovery copy in the saves folder, newest first. Reads each copy without opening it for
/// play: listing never changes a file.
pub fn list_backups(saves_dir: &Path) -> Vec<BackupInfo> {
    let mut found = Vec::new();
    let manual_dir = backups_dir(saves_dir);
    for (dir, kind) in [
        (manual_dir, BackupKind::Manual),
        (saves_dir.to_path_buf(), BackupKind::PreUpgrade),
    ] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let wanted = match kind {
                BackupKind::Manual => name.contains(MANUAL_MARK) && name.ends_with(".db"),
                BackupKind::PreUpgrade => is_pre_upgrade(&name),
            };
            if path.is_file() && wanted {
                found.push(describe(saves_dir, &path, kind));
            }
        }
    }
    found.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(a.id.cmp(&b.id)));
    found
}

/// Copies the committed state of `source` to `destination` (which must not exist), proving the copy
/// before it takes its name. Used for a backup, a duplicate and a restore: all three are "a new file
/// that is exactly this career as the file holds it".
pub(crate) fn snapshot_to(source: &Path, destination: &Path) -> Result<(), String> {
    snapshot_publishing_with(
        source,
        destination,
        |_| Ok(()),
        |partial, destination| fs::rename(partial, destination),
    )
}

/// [`snapshot_to`] for a new career: the copy is given its own identity BEFORE it takes its name, so
/// a crash can never leave a file named for one career that is internally another's.
pub(crate) fn snapshot_as_new_career(
    source: &Path,
    destination: &Path,
    new_save_id: &str,
    new_name: &str,
) -> Result<(), String> {
    snapshot_publishing_with(
        source,
        destination,
        |partial| retarget_as_new_career(partial, new_save_id, new_name),
        |partial, destination| fs::rename(partial, destination),
    )
}

/// [`snapshot_to`] with the last step, giving the proved copy its final name, supplied by the
/// caller: it is the one step after the copy exists that can fail, and the one a test must be able
/// to make fail to show that no partial file survives it.
fn snapshot_publishing_with(
    source: &Path,
    destination: &Path,
    prepare: impl FnOnce(&Path) -> Result<(), String>,
    publish: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), String> {
    if destination.exists() {
        return Err(BACKUP_FAILED.to_string());
    }
    let partial = destination.with_extension("db.partial");
    let _ = fs::remove_file(&partial);
    let result = (|| {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create {parent:?}: {e}"))?;
        }
        // Inspected, not opened for play: a career with a crash journal is read from a recovered
        // copy, and nothing at the source is touched.
        let inspected =
            GameDatabase::inspect(source).map_err(|e| format!("cannot read {source:?}: {e}"))?;
        let partial_text = partial.to_string_lossy().into_owned();
        inspected
            .db
            .conn()
            .execute("VACUUM INTO ?1", [partial_text.as_str()])
            .map_err(|e| format!("cannot write {partial:?}: {e}"))?;
        File::open(&partial)
            .and_then(|f| f.sync_all())
            .map_err(|e| format!("cannot sync {partial:?}: {e}"))?;
        let copy = GameDatabase::inspect(&partial)
            .map_err(|e| format!("the copy {partial:?} does not read back: {e}"))?;
        if copy.schema_version != inspected.schema_version {
            return Err(format!("the copy {partial:?} is at another schema version"));
        }
        let intact: String = copy
            .db
            .conn()
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .map_err(|e| format!("cannot check {partial:?}: {e}"))?;
        if intact != "ok" {
            return Err(format!("the copy {partial:?} failed its integrity check"));
        }
        drop(copy);
        prepare(&partial)?;
        publish(&partial, destination).map_err(|e| format!("cannot publish {destination:?}: {e}"))
    })();
    if let Err(reason) = result {
        log::error!("[save_backups] {reason}");
        let _ = fs::remove_file(&partial);
        return Err(BACKUP_FAILED.to_string());
    }
    Ok(())
}

/// Makes a manual copy of the career file at `source` and applies the retention bound.
pub fn create_backup(saves_dir: &Path, save_id: &str, source: &Path) -> Result<BackupInfo, String> {
    let destination = backups_dir(saves_dir).join(manual_file_name(save_id));
    snapshot_to(source, &destination)?;
    let made = describe(saves_dir, &destination, BackupKind::Manual);
    if !made.usable {
        let _ = fs::remove_file(&destination);
        return Err(BACKUP_FAILED.to_string());
    }
    prune_manual(saves_dir, save_id);
    Ok(made)
}

/// Removes the oldest manual copies of a career beyond the bound, never the newest usable one and
/// never a copy that cannot be read (that is evidence, not clutter). Works from file names (they
/// carry the career and a sortable time), reading only the copies it may remove.
fn prune_manual(saves_dir: &Path, save_id: &str) {
    let prefix = format!("{save_id}{MANUAL_MARK}");
    let Ok(entries) = fs::read_dir(backups_dir(saves_dir)) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(&prefix) && name.ends_with(".db"))
        .collect();
    // Newest first: the time in the name sorts as text.
    names.sort_by(|a, b| b.cmp(a));
    let mut usable_kept = 0;
    for name in names {
        let path = backups_dir(saves_dir).join(&name);
        if usable_kept < MAX_MANUAL_BACKUPS_PER_SAVE {
            if describe(saves_dir, &path, BackupKind::Manual).usable {
                usable_kept += 1;
            }
            continue;
        }
        // Past the bound: only a copy that reads back is removed.
        if describe(saves_dir, &path, BackupKind::Manual).usable {
            if let Err(error) = fs::remove_file(&path) {
                log::warn!("[save_backups] could not prune {name}: {error}");
            }
        }
    }
}

/// One listed copy by its id, reading only that file. The id is checked against what a listing
/// would produce (a name in `backups/`, or an upgrade copy beside the saves), so nothing outside
/// those places is ever read.
pub fn find_backup(saves_dir: &Path, id: &str) -> Option<BackupInfo> {
    let relative = Path::new(id);
    let mut parts = relative.components();
    let (dir, kind, name) = match (parts.next(), parts.next(), parts.next()) {
        (
            Some(std::path::Component::Normal(dir)),
            Some(std::path::Component::Normal(name)),
            None,
        ) if dir == BACKUPS_DIR => (
            backups_dir(saves_dir),
            BackupKind::Manual,
            name.to_string_lossy().into_owned(),
        ),
        (Some(std::path::Component::Normal(name)), None, None) => (
            saves_dir.to_path_buf(),
            BackupKind::PreUpgrade,
            name.to_string_lossy().into_owned(),
        ),
        _ => return None,
    };
    let wanted = match kind {
        BackupKind::Manual => name.contains(MANUAL_MARK) && name.ends_with(".db"),
        BackupKind::PreUpgrade => is_pre_upgrade(&name),
    };
    let path = dir.join(&name);
    (wanted && path.is_file()).then(|| describe(saves_dir, &path, kind))
}

/// Gives a snapshot its own identity as a new career: nothing else in the file names the save.
pub(crate) fn retarget_as_new_career(
    copy: &Path,
    new_save_id: &str,
    new_name: &str,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    let conn = Connection::open(copy).map_err(|e| format!("cannot open {copy:?}: {e}"))?;
    let changed = conn
        .execute(
            "UPDATE game_meta SET save_id = ?1, save_name = ?2, created_at = ?3, last_played_at = ?3 \
             WHERE id = 'singleton'",
            [new_save_id, new_name, now.as_str()],
        )
        .map_err(|e| format!("cannot rename {copy:?}: {e}"))?;
    if changed == 1 {
        Ok(())
    } else {
        Err(format!("{copy:?} has no career record to rename"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a career whose copy is written and proved but cannot be given its final name,
    /// When the snapshot is made,
    /// Then it fails with a translation key and leaves neither the partial file nor a destination,
    ///   and the source is byte-identical.
    #[test]
    fn a_copy_that_cannot_be_published_leaves_no_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = crate::save_manager::SaveManager::init(dir.path()).unwrap();
        let game = domain_free_game();
        let id = manager.create_save(&game, "Source").unwrap();
        let source = dir.path().join(format!("{id}.db"));
        let before = fs::read(&source).unwrap();
        let destination = dir.path().join("backups").join("copy.db");

        let outcome = snapshot_publishing_with(
            &source,
            &destination,
            |_| Ok(()),
            |_, _| Err(std::io::Error::other("the name is taken by something else")),
        );

        assert_eq!(outcome, Err(BACKUP_FAILED.to_string()));
        assert!(!destination.exists());
        assert!(!destination.with_extension("db.partial").exists());
        assert_eq!(fs::read(&source).unwrap(), before);
    }

    fn domain_free_game() -> ofm_core::game::Game {
        use chrono::TimeZone;
        let clock = ofm_core::clock::GameClock::new(
            chrono::Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap(),
        );
        let manager = domain::manager::Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1990-01-01".into(),
            "GB".into(),
        );
        ofm_core::game::Game::new(clock, manager, vec![], vec![], vec![], vec![])
    }
}
