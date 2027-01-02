//! Schema migrations driven by SQLite `PRAGMA user_version`.
//!
//! Never edit a migration that has shipped. Append a new one instead.

use rusqlite::Connection;

use crate::error::AppResult;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "core schema",
        sql: r#"
CREATE TABLE users (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    username        TEXT NOT NULL UNIQUE,
    display_name    TEXT NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('parent','child','service')),
    password_hash   TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    last_login_at   TEXT,
    failed_attempts INTEGER NOT NULL DEFAULT 0,
    locked_until    TEXT
);

CREATE TABLE child_profiles (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    parent_user_id       INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name                 TEXT NOT NULL,
    birth_year           INTEGER,
    avatar               TEXT NOT NULL DEFAULT 'shield',
    daily_limit_minutes  INTEGER NOT NULL DEFAULT 120,
    weekly_limit_minutes INTEGER NOT NULL DEFAULT 0,
    bedtime_start        TEXT,
    bedtime_end          TEXT,
    wind_down_minutes    INTEGER NOT NULL DEFAULT 30,
    time_bank_minutes    INTEGER NOT NULL DEFAULT 0,
    is_active            INTEGER NOT NULL DEFAULT 1,
    device_id            INTEGER,
    created_at           TEXT NOT NULL
);

CREATE TABLE devices (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    name              TEXT NOT NULL,
    os_version        TEXT,
    device_key        TEXT NOT NULL,
    is_primary        INTEGER NOT NULL DEFAULT 0,
    last_seen_at      TEXT,
    service_version   TEXT,
    protection_enabled INTEGER NOT NULL DEFAULT 1,
    created_at        TEXT NOT NULL
);

CREATE TABLE applications (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT NOT NULL,
    exe_path      TEXT NOT NULL DEFAULT '',
    exe_name      TEXT NOT NULL UNIQUE,
    publisher     TEXT,
    version       TEXT,
    category      TEXT NOT NULL DEFAULT 'unknown',
    icon_path     TEXT,
    is_system     INTEGER NOT NULL DEFAULT 0,
    first_seen_at TEXT NOT NULL,
    last_seen_at  TEXT NOT NULL
);

CREATE TABLE application_rules (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id            INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    app_id              INTEGER NOT NULL REFERENCES applications(id) ON DELETE CASCADE,
    kind                TEXT NOT NULL CHECK (kind IN ('allow','block')),
    daily_limit_minutes INTEGER,
    allowed_window      TEXT,
    temporary_until     TEXT,
    updated_at          TEXT NOT NULL,
    UNIQUE (child_id, app_id)
);

CREATE TABLE website_rules (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id        INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    pattern         TEXT NOT NULL,
    kind            TEXT NOT NULL CHECK (kind IN ('block','allow')),
    category        TEXT,
    temporary_until TEXT,
    note            TEXT,
    created_at      TEXT NOT NULL,
    UNIQUE (child_id, pattern)
);

CREATE TABLE screen_time_limits (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id   INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL CHECK (kind IN ('daily','weekly','weekday','weekend','category')),
    category   TEXT NOT NULL DEFAULT '',
    minutes    INTEGER NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (child_id, kind, category)
);

CREATE TABLE schedules (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id            INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    name                TEXT NOT NULL,
    kind                TEXT NOT NULL CHECK (kind IN ('allow','block','homework')),
    days_mask           INTEGER NOT NULL,
    start_min           INTEGER NOT NULL,
    end_min             INTEGER NOT NULL,
    enabled             INTEGER NOT NULL DEFAULT 1,
    homework_profile_id INTEGER,
    created_at          TEXT NOT NULL
);

CREATE TABLE activity_records (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id     INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    device_id    INTEGER,
    kind         TEXT NOT NULL,
    app_name     TEXT,
    exe_path     TEXT,
    category     TEXT,
    domain       TEXT,
    detail       TEXT,
    duration_secs INTEGER NOT NULL DEFAULT 0,
    blocked      INTEGER NOT NULL DEFAULT 0,
    occurred_at  TEXT NOT NULL
);

CREATE TABLE permission_requests (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id       INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    kind           TEXT NOT NULL,
    message        TEXT,
    amount_minutes INTEGER NOT NULL DEFAULT 0,
    target         TEXT,
    status         TEXT NOT NULL DEFAULT 'pending',
    created_at     TEXT NOT NULL,
    decided_at     TEXT,
    decided_by     INTEGER,
    expires_at     TEXT
);

CREATE TABLE notifications (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id   INTEGER,
    kind       TEXT NOT NULL,
    title      TEXT NOT NULL,
    body       TEXT NOT NULL,
    severity   TEXT NOT NULL DEFAULT 'info',
    is_read    INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#,
    },
    Migration {
        version: 2,
        name: "homework mode, audit log, sessions and indexes",
        sql: r#"
CREATE TABLE homework_profiles (
    id                     INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id               INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    name                   TEXT NOT NULL,
    duration_minutes       INTEGER NOT NULL DEFAULT 45,
    break_interval_minutes INTEGER NOT NULL DEFAULT 15,
    allowed_categories     TEXT NOT NULL DEFAULT 'education,productivity',
    blocked_apps           TEXT NOT NULL DEFAULT '',
    allowed_websites       TEXT NOT NULL DEFAULT '',
    block_other_websites   INTEGER NOT NULL DEFAULT 0,
    created_at             TEXT NOT NULL
);

CREATE TABLE homework_sessions (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    child_id     INTEGER NOT NULL REFERENCES child_profiles(id) ON DELETE CASCADE,
    profile_id   INTEGER NOT NULL REFERENCES homework_profiles(id) ON DELETE CASCADE,
    started_at   TEXT NOT NULL,
    ends_at      TEXT NOT NULL,
    next_break_at TEXT,
    ended_at     TEXT,
    ended_reason TEXT
);

CREATE TABLE audit_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    actor      TEXT NOT NULL,
    action     TEXT NOT NULL,
    detail     TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE sessions (
    token_hash       TEXT PRIMARY KEY,
    user_id          INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role             TEXT NOT NULL,
    child_profile_id INTEGER,
    created_at       TEXT NOT NULL,
    expires_at       TEXT NOT NULL
);

CREATE INDEX idx_activity_child_time ON activity_records (child_id, occurred_at);
CREATE INDEX idx_activity_kind ON activity_records (kind, occurred_at);
CREATE INDEX idx_app_rules_child ON application_rules (child_id);
CREATE INDEX idx_website_rules_child ON website_rules (child_id);
CREATE INDEX idx_limits_child ON screen_time_limits (child_id);
CREATE INDEX idx_schedules_child ON schedules (child_id);
CREATE INDEX idx_requests_child_status ON permission_requests (child_id, status);
CREATE INDEX idx_notifications_read ON notifications (is_read, created_at);
CREATE INDEX idx_sessions_user ON sessions (user_id);
CREATE INDEX idx_sessions_expiry ON sessions (expires_at);
CREATE INDEX idx_homework_sessions_child ON homework_sessions (child_id, ended_at);
CREATE INDEX idx_audit_time ON audit_log (created_at);
"#,
    },
];

/// Apply all pending migrations in a transaction each.
pub fn run(conn: &Connection) -> AppResult<()> {
    let current: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for m in MIGRATIONS {
        if m.version <= current {
            continue;
        }
        conn.execute_batch("BEGIN IMMEDIATE")?;
        let result = (|| -> AppResult<()> {
            conn.execute_batch(m.sql)?;
            conn.pragma_update(None, "user_version", m.version)?;
            Ok(())
        })();
        match result {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
        let _ = m.name;
    }
    Ok(())
}

/// Insert default settings that do not exist yet.
pub fn seed_defaults(conn: &Connection) -> AppResult<()> {
    let now = crate::models::now_utc_string();
    for (key, value) in DEFAULT_SETTINGS {
        conn.execute(
            "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![key, value, now],
        )?;
    }
    Ok(())
}

/// Highest migration version known to this build.
pub fn latest_version() -> i64 {
    MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0)
}

/// Default settings written on first run.
pub const DEFAULT_SETTINGS: &[(&str, &str)] = &[
    ("family_name", "My Family"),
    ("website_filter_enabled", "true"),
    ("safe_search_enabled", "true"),
    ("app_time_bank_enabled", "true"),
    ("bedtime_wind_down_enabled", "true"),
    ("usb_notifications_enabled", "true"),
    ("install_notifications_enabled", "true"),
    ("remote_api_enabled", "false"),
    ("remote_api_port", "47820"),
    ("warning_lead_minutes", "10"),
    ("service_heartbeat_timeout_secs", "30"),
    ("emergency_minutes", "10"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        run(&conn).unwrap();
        run(&conn).unwrap();
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, latest_version());
        for table in [
            "users",
            "child_profiles",
            "devices",
            "applications",
            "application_rules",
            "website_rules",
            "screen_time_limits",
            "schedules",
            "activity_records",
            "permission_requests",
            "notifications",
            "settings",
            "homework_profiles",
            "audit_log",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "table {table} missing");
        }
    }
}
