use std::path::Path;
use std::sync::{Arc, Mutex};

use khairn_domain::StorageError;
use rusqlite::Connection;

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial_schema.sql");

/// Thread-safe handle to Khairn's embedded SQLite WAL store.
#[derive(Clone)]
pub struct StorageDb {
    conn: Arc<Mutex<Connection>>,
}

impl StorageDb {
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| StorageError::Io(format!("create db parent dir: {err}")))?;
        }
        let conn = Connection::open(path)
            .map_err(|err| StorageError::Database(format!("open sqlite file: {err}")))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()
            .map_err(|err| StorageError::Database(format!("open in-memory sqlite: {err}")))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, StorageError> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|err| StorageError::Database(format!("configure sqlite pragmas: {err}")))?;

        conn.execute_batch(MIGRATION_0001)
            .map_err(|err| StorageError::Database(format!("apply migration 0001: {err}")))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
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
