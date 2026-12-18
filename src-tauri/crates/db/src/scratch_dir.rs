//! A scratch folder for work that must not touch the player's saves.

use std::fs;
use std::path::{Path, PathBuf};

use crate::save_load_error::SaveLoadError;

/// A scratch folder removed when it goes out of scope.
pub(crate) struct ScratchDir(PathBuf);

impl ScratchDir {
    pub(crate) fn new() -> Result<Self, String> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        let path =
            std::env::temp_dir().join(format!("apfm-save-copy-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).map_err(|error| {
            log::error!("[scratch] cannot create a scratch folder {path:?}: {error}");
            SaveLoadError::Unknown.i18n_key()
        })?;
        Ok(Self(path))
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::warn!(
                "[scratch] cannot remove scratch folder {:?}: {error}",
                self.0
            );
        }
    }
}

/// The files SQLite keeps beside a database that belong to its committed state: a rollback journal
/// left by a crash, or a write-ahead log. Copying the main file without them copies a state that
/// was never committed (or loses one that was).
const SIDECAR_SUFFIXES: [&str; 3] = ["-journal", "-wal", "-shm"];

/// The sidecar of `db_path` with this suffix.
fn sidecar_of(db_path: &Path, suffix: &str) -> PathBuf {
    let mut name = db_path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Whether `db_path` has a non-empty rollback journal beside it: the mark of a write that was cut
/// short, which only a connection allowed to write can roll back.
pub(crate) fn has_pending_journal(db_path: &Path) -> bool {
    fs::metadata(sidecar_of(db_path, "-journal")).is_ok_and(|meta| meta.len() > 0)
}

/// Copies a career file into `dest_dir` together with every sidecar it has, so the copy is the same
/// committed state and SQLite can recover it there, leaving the source untouched. Returns the copy.
pub(crate) fn copy_with_sidecars(db_path: &Path, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let name = db_path
        .file_name()
        .ok_or_else(|| std::io::Error::other("a career file has a name"))?;
    let copy = dest_dir.join(name);
    // Sidecars first: they are what makes the main file mean something, and a copy that has the
    // file but not its journal is the torn state this exists to avoid.
    for suffix in SIDECAR_SUFFIXES {
        let sidecar = sidecar_of(db_path, suffix);
        if sidecar.is_file() {
            fs::copy(&sidecar, sidecar_of(&copy, suffix))?;
        }
    }
    fs::copy(db_path, &copy)?;
    Ok(copy)
}
