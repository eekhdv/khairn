use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use khairn_domain::RagError;

use crate::parsers::is_supported_extension;

const SKIPPED_DIRS: &[&str] = &[".git", "node_modules", "target", ".next", "dist"];

/// Recursively scans a local file or directory for supported knowledge documents,
/// skipping symlinks and hidden/build directories, returning deterministic sorted paths.
pub fn scan_local_path(root: &Path) -> Result<Vec<PathBuf>, RagError> {
    let meta = std::fs::symlink_metadata(root)
        .map_err(|err| RagError::ParseFailed(format!("stat {}: {err}", root.display())))?;
    if meta.file_type().is_symlink() {
        return Err(RagError::ParseFailed(format!(
            "refusing to scan symlink {}",
            root.display()
        )));
    }
    if meta.is_file() {
        return if is_supported_extension(root) {
            Ok(vec![root.to_path_buf()])
        } else {
            Err(RagError::ParseFailed(format!(
                "unsupported file type {}",
                root.display()
            )))
        };
    }

    let mut files = Vec::new();
    walk_dir(root, &mut files)?;
    files.sort();
    Ok(files)
}

fn walk_dir(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), RagError> {
    let entries = std::fs::read_dir(dir)
        .map_err(|err| RagError::ParseFailed(format!("read dir {}: {err}", dir.display())))?;

    for entry_res in entries {
        let entry =
            entry_res.map_err(|err| RagError::ParseFailed(format!("read dir entry: {err}")))?;
        let path = entry.path();
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.starts_with('.') || SKIPPED_DIRS.contains(&name_str.as_ref()) {
                continue;
            }
            walk_dir(&path, out)?;
        } else if meta.is_file() && is_supported_extension(&path) {
            out.push(path);
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderDiff {
    pub added_or_modified: Vec<PathBuf>,
    pub removed: Vec<PathBuf>,
}

/// Tracks `(mtime_secs, byte_len)` snapshots so polling watchers reindex only changed files.
#[derive(Debug, Default)]
pub struct FolderChangeTracker {
    snapshots: HashMap<PathBuf, (u64, u64)>,
}

impl FolderChangeTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn diff(&mut self, root: &Path) -> Result<FolderDiff, RagError> {
        let current_files = scan_local_path(root)?;
        let mut next: HashMap<PathBuf, (u64, u64)> = HashMap::with_capacity(current_files.len());
        let mut added_or_modified = Vec::new();

        for path in current_files {
            let meta = std::fs::metadata(&path)
                .map_err(|err| RagError::ParseFailed(format!("stat {}: {err}", path.display())))?;
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let stamp = (mtime, meta.len());
            if self.snapshots.get(&path) != Some(&stamp) {
                added_or_modified.push(path.clone());
            }
            next.insert(path, stamp);
        }

        let mut removed: Vec<PathBuf> = self
            .snapshots
            .keys()
            .filter(|old| !next.contains_key(*old))
            .cloned()
            .collect();
        removed.sort();
        self.snapshots = next;

        Ok(FolderDiff {
            added_or_modified,
            removed,
        })
    }
}

/// Lightweight cancellable watcher handle ready for background `inotify`/polling loops.
#[derive(Debug, Clone)]
pub struct SourceWatcher {
    stop_flag: Arc<AtomicBool>,
}

impl SourceWatcher {
    pub fn new() -> Self {
        Self {
            stop_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn stop(&self) {
        self.stop_flag.store(true, Ordering::Release);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop_flag.load(Ordering::Acquire)
    }
}

impl Default for SourceWatcher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_nested_folder_when_scanned_then_skips_hidden_dirs_and_unsupported_files() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("tempdir failed");
        };
        let keep_md = dir.path().join("notes.md");
        let keep_sub = dir.path().join("sub").join("plan.txt");
        let skip_git = dir.path().join(".git").join("config.md");
        let skip_bin = dir.path().join("archive.zip");
        assert!(std::fs::create_dir_all(dir.path().join("sub")).is_ok());
        assert!(std::fs::create_dir_all(dir.path().join(".git")).is_ok());
        assert!(std::fs::write(&keep_md, "hello").is_ok());
        assert!(std::fs::write(&keep_sub, "world").is_ok());
        assert!(std::fs::write(&skip_git, "ignored").is_ok());
        assert!(std::fs::write(&skip_bin, [0u8, 1, 2]).is_ok());

        let found = scan_local_path(dir.path());
        assert!(matches!(found, Ok(ref list) if list.len() == 2));

        let mut tracker = FolderChangeTracker::new();
        let d1 = tracker.diff(dir.path());
        assert!(matches!(d1, Ok(ref d) if d.added_or_modified.len() == 2 && d.removed.is_empty()));
        let d2 = tracker.diff(dir.path());
        assert!(matches!(d2, Ok(ref d) if d.added_or_modified.is_empty() && d.removed.is_empty()));
        assert!(std::fs::remove_file(&keep_sub).is_ok());
        let d3 = tracker.diff(dir.path());
        assert!(matches!(d3, Ok(ref d) if d.removed.len() == 1));
    }
}
