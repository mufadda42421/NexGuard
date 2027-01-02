use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;
use crate::models::{now_utc_string, Role, Session, User};

pub fn count_users(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT count(*) FROM users", [], |r| r.get(0))?)
}

pub fn create_user(
    conn: &Connection,
    username: &str,
    display_name: &str,
    role: Role,
    password_hash: &str,
) -> AppResult<User> {
    let now = now_utc_string();
    conn.execute(
        "INSERT INTO users (username, display_name, role, password_hash, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![username, display_name, role.as_str(), password_hash, now],
    )?;
    let id = conn.last_insert_rowid();
    find_user_by_id(conn, id)?.ok_or_else(|| crate::database::not_found("user", id))
}

pub fn find_user_by_username(conn: &Connection, username: &str) -> AppResult<Option<User>> {
    Ok(conn
        .query_row(
            "SELECT * FROM users WHERE username = ?1",
            params![username.to_lowercase()],
            User::from_row,
        )
        .optional()?)
}

pub fn find_user_by_id(conn: &Connection, id: i64) -> AppResult<Option<User>> {
    Ok(conn
        .query_row("SELECT * FROM users WHERE id = ?1", params![id], User::from_row)
        .optional()?)
}

pub fn update_password(conn: &Connection, user_id: i64, password_hash: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE users SET password_hash = ?1 WHERE id = ?2",
        params![password_hash, user_id],
    )?;
    Ok(())
}

pub fn touch_login(conn: &Connection, user_id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE users SET last_login_at = ?1, failed_attempts = 0, locked_until = NULL WHERE id = ?2",
        params![now_utc_string(), user_id],
    )?;
    Ok(())
}

/// Returns (failed_attempts, locked_until) for a user name.
pub fn login_state(conn: &Connection, username: &str) -> AppResult<Option<(i64, Option<String>)>> {
    Ok(conn
        .query_row(
            "SELECT failed_attempts, locked_until FROM users WHERE username = ?1",
            params![username.to_lowercase()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn set_lockout(
    conn: &Connection,
    user_id: i64,
    failed_attempts: i64,
    locked_until: Option<&str>,
) -> AppResult<()> {
    conn.execute(
        "UPDATE users SET failed_attempts = ?1, locked_until = ?2 WHERE id = ?3",
        params![failed_attempts, locked_until, user_id],
    )?;
    Ok(())
}

pub fn create_session(
    conn: &Connection,
    token_hash: &str,
    user_id: i64,
    role: Role,
    child_profile_id: Option<i64>,
    expires_at: &str,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, role, child_profile_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![token_hash, user_id, role.as_str(), child_profile_id, now_utc_string(), expires_at],
    )?;
    Ok(())
}

pub fn find_session(conn: &Connection, token_hash: &str) -> AppResult<Option<Session>> {
    Ok(conn
        .query_row(
            "SELECT * FROM sessions WHERE token_hash = ?1",
            params![token_hash],
            |row| {
                let role: String = row.get("role")?;
                Ok(Session {
                    token: row.get("token_hash")?,
                    user_id: row.get("user_id")?,
                    role: Role::parse(&role).unwrap_or(Role::Child),
                    child_profile_id: row.get("child_profile_id")?,
                    created_at: row.get("created_at")?,
                    expires_at: row.get("expires_at")?,
                })
            },
        )
        .optional()?)
}

pub fn delete_session(conn: &Connection, token_hash: &str) -> AppResult<()> {
    conn.execute("DELETE FROM sessions WHERE token_hash = ?1", params![token_hash])?;
    Ok(())
}

pub fn delete_expired_sessions(conn: &Connection, now_utc: &str) -> AppResult<usize> {
    Ok(conn.execute("DELETE FROM sessions WHERE expires_at < ?1", params![now_utc])?)
}
