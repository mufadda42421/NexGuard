//! SQLite persistence layer. One connection guarded by a mutex; WAL mode lets
//! the desktop app and the Windows service read and write the same database
//! file safely at the same time.

pub mod activity;
pub mod family;
pub mod migrations;
pub mod notifications;
pub mod requests;
pub mod rules;
pub mod users;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::Connection;

use crate::error::{AppError, AppResult};

pub struct Database {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    /// Master key for encrypted columns (device keys, pairing secrets).
    pub key: [u8; 32],
}

impl Database {
    /// Open (or create) the database inside `data_dir`.
    pub fn open(data_dir: &Path) -> AppResult<Self> {
        std::fs::create_dir_all(data_dir)?;
        let key = crate::security::crypto::load_or_create_key(data_dir)?;
        let db_path = data_dir.join("nexguard.db");
        Self::open_at(&db_path, key)
    }

    pub fn open_at(db_path: &Path, key: [u8; 32]) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations::run(&conn)?;
        migrations::seed_defaults(&conn)?;
        Ok(Database {
            conn: Mutex::new(conn),
            data_dir: db_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from(".")),
            key,
        })
    }

    /// In-memory database for tests.
    #[cfg(test)]
    pub fn open_in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrations::run(&conn)?;
        migrations::seed_defaults(&conn)?;
        Ok(Database {
            conn: Mutex::new(conn),
            data_dir: std::env::temp_dir(),
            key: crate::security::crypto::random_key(),
        })
    }

    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// True when no parent account exists yet (first-run setup).
    pub fn is_empty(&self) -> AppResult<bool> {
        Ok(users::count_users(&self.conn())? == 0)
    }
}

/// Data directory used by both the desktop app and the service.
///
/// Windows: `%ProgramData%\NexGuard`
/// Other OS (development and tests): `NEXGUARD_DATA_DIR` or `./nexguard-data`.
pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("NEXGUARD_DATA_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    #[cfg(windows)]
    {
        if let Ok(program_data) = std::env::var("ProgramData") {
            return PathBuf::from(program_data).join("NexGuard");
        }
        PathBuf::from("C:\\ProgramData\\NexGuard")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("nexguard-data")
    }
}

/// Ensure the schema is present. Used by the service at start-up.
pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    migrations::run(conn)
}

pub fn not_found(what: &str, id: i64) -> AppError {
    AppError::NotFound(format!("{what} #{id}"))
}
