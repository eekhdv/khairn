use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use khairn_domain::StorageError;
use rusqlite::{params, Connection};

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial_schema.sql");
const MIGRATION_0002: &str = include_str!("../migrations/0002_chunk_embeddings_and_indexes.sql");
const MIGRATION_0003: &str = include_str!("../migrations/0003_stt_language.sql");
const MIGRATION_0004: &str = include_str!("../migrations/0004_meeting_summary.sql");
const MIGRATION_0005: &str = include_str!("../migrations/0005_quick_notes_window_setting.sql");
const MIGRATION_0006: &str = include_str!("../migrations/0006_auto_record_settings.sql");
const MIGRATION_0007: &str = include_str!("../migrations/0007_pause_speakers_calendar.sql");

const MIGRATIONS: &[(i64, &str)] = &[
    (1, MIGRATION_0001),
    (2, MIGRATION_0002),
    (3, MIGRATION_0003),
    (4, MIGRATION_0004),
    (5, MIGRATION_0005),
    (6, MIGRATION_0006),
    (7, MIGRATION_0007),
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

/// Thread-safe handle to Khairn's embedded SQLite WAL store.
#[derive(Clone)]
pub struct StorageDb {
    conn: Arc<Mutex<Connection>>,
    recordings_dir: Option<PathBuf>,
}

impl StorageDb {
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
        Self::open_file_internal(path, None)
    }

    pub fn open_file_with_recordings_dir(
        path: &Path,
        recordings_dir: &Path,
    ) -> Result<Self, StorageError> {
        Self::open_file_internal(path, Some(recordings_dir.to_owned()))
    }

    fn open_file_internal(
        path: &Path,
        recordings_dir: Option<PathBuf>,
    ) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| StorageError::Io(format!("create db parent dir: {err}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|err| StorageError::Database(format!("open sqlite file: {err}")))?;
        Self::init(conn, recordings_dir)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()
            .map_err(|err| StorageError::Database(format!("open in-memory sqlite: {err}")))?;
        Self::init(conn, None)
    }

    pub fn open_in_memory_with_recordings_dir(recordings_dir: &Path) -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()
            .map_err(|err| StorageError::Database(format!("open in-memory sqlite: {err}")))?;
        Self::init(conn, Some(recordings_dir.to_owned()))
    }

    fn init(conn: Connection, recordings_dir: Option<PathBuf>) -> Result<Self, StorageError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|err| StorageError::Database(format!("configure sqlite pragmas: {err}")))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at_ms INTEGER NOT NULL
            );",
        )
        .map_err(|err| StorageError::Database(format!("init schema_migrations table: {err}")))?;

        for &(version, sql) in MIGRATIONS {
            let applied: i64 = conn
                .query_row(
                    "SELECT COUNT(1) FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .map_err(|err| {
                    StorageError::Database(format!("check migration {version}: {err}"))
                })?;
            if applied == 0 {
                conn.execute_batch(sql).map_err(|err| {
                    StorageError::Database(format!("apply migration {version:04}: {err}"))
                })?;
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_at_ms) VALUES (?1, ?2)",
                    params![version, now_ms()],
                )
                .map_err(|err| {
                    StorageError::Database(format!("record migration {version:04}: {err}"))
                })?;
            }
        }

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            recordings_dir,
        })
    }

    pub fn recordings_dir(&self) -> Option<&Path> {
        self.recordings_dir.as_deref()
    }

    pub fn with_conn<T, F>(&self, f: F) -> Result<T, StorageError>
    where
        F: FnOnce(&mut Connection) -> Result<T, StorageError>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| StorageError::Database("sqlite connection mutex poisoned".to_owned()))?;
        f(&mut guard)
    }
}
