use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use khairn_domain::StorageError;

/// Resolves Khairn's XDG Base Directories (`$XDG_DATA_HOME/khairn`, config, cache, recordings, models).
#[derive(Debug, Clone)]
pub struct KhairnPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub cache_dir: PathBuf,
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
        let recordings_dir = data_dir.join("recordings");
        let models_dir = data_dir.join("models");
        let db_path = data_dir.join("khairn.db");
        Self {
            data_dir: data_dir.to_owned(),
            config_dir: config_dir.to_owned(),
            cache_dir: cache_dir.to_owned(),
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
            &self.recordings_dir,
            &self.models_dir,
        ] {
            std::fs::create_dir_all(dir)
                .map_err(|err| StorageError::Io(format!("create dir {}: {err}", dir.display())))?;
        }
        Ok(())
    }
}
