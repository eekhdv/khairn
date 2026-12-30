use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use khairn_domain::StorageError;

/// Resolves Khairn's XDG Base Directories (`$XDG_DATA_HOME/khairn`, config, cache, staging, recordings, models).
#[derive(Debug, Clone)]
pub struct KhairnPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub staging_dir: PathBuf,
    pub recordings_dir: PathBuf,
    pub models_dir: PathBuf,
    pub db_path: PathBuf,
}

impl KhairnPaths {
    pub fn resolve() -> Result<Self, StorageError> {
        let dirs = ProjectDirs::from("dev", "khairn", "khairn")
            .ok_or_else(|| StorageError::Io("unable to resolve XDG directories".to_owned()))?;
        Ok(Self::from_roots(
            dirs.data_dir(),
            dirs.config_dir(),
            dirs.cache_dir(),
        ))
    }

    pub fn from_roots(data_dir: &Path, config_dir: &Path, cache_dir: &Path) -> Self {
        let staging_dir = cache_dir.join("staging");
        let recordings_dir = data_dir.join("recordings");
        let models_dir = data_dir.join("models");
        let db_path = data_dir.join("khairn.db");
        Self {
            data_dir: data_dir.to_owned(),
            config_dir: config_dir.to_owned(),
            cache_dir: cache_dir.to_owned(),
            staging_dir,
            recordings_dir,
            models_dir,
            db_path,
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), StorageError> {
        for dir in [
            &self.data_dir,
            &self.config_dir,
            &self.cache_dir,
            &self.staging_dir,
            &self.recordings_dir,
            &self.models_dir,
        ] {
            std::fs::create_dir_all(dir)
                .map_err(|err| StorageError::Io(format!("create dir {}: {err}", dir.display())))?;
        }
        Ok(())
    }

    /// Removes orphaned `*.wav.part` staging files left behind by interrupted recordings.
    pub fn cleanup_staging_orphans(&self) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.staging_dir) else {
            return 0;
        };
        let mut removed = 0usize;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.file_type().is_symlink() {
                continue;
            }
            let is_part = path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| name.ends_with(".wav.part"));
            if is_part && std::fs::remove_file(&path).is_ok() {
                removed += 1;
            }
        }
        removed
    }
}
