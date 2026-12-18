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
