use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::models::{
    now_utc_string, ChildProfile, Device, HomeworkProfile, HomeworkSession,
};

// ---------------------------------------------------------------------------
// Child profiles
// ---------------------------------------------------------------------------

pub fn create_child(
    conn: &Connection,
    parent_user_id: i64,
    name: &str,
    birth_year: Option<i64>,
    avatar: &str,
    daily_limit_minutes: i64,
    weekly_limit_minutes: i64,
    bedtime_start: Option<&str>,
    bedtime_end: Option<&str>,
    wind_down_minutes: i64,
) -> AppResult<ChildProfile> {
    conn.execute(
        "INSERT INTO child_profiles
         (parent_user_id, name, birth_year, avatar, daily_limit_minutes, weekly_limit_minutes,
          bedtime_start, bedtime_end, wind_down_minutes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            parent_user_id,
            name,
            birth_year,
            avatar,
            daily_limit_minutes,
            weekly_limit_minutes,
            bedtime_start,
            bedtime_end,
            wind_down_minutes,
            now_utc_string()
        ],
    )?;
    get_child(conn, conn.last_insert_rowid())?.ok_or_else(|| AppError::Internal("child insert failed".into()))
}

pub fn list_children(conn: &Connection) -> AppResult<Vec<ChildProfile>> {
    let mut stmt = conn.prepare("SELECT * FROM child_profiles ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], ChildProfile::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_child(conn: &Connection, id: i64) -> AppResult<Option<ChildProfile>> {
    Ok(conn
        .query_row("SELECT * FROM child_profiles WHERE id = ?1", params![id], ChildProfile::from_row)
        .optional()?)
}

pub fn require_child(conn: &Connection, id: i64) -> AppResult<ChildProfile> {
    get_child(conn, id)?.ok_or_else(|| crate::database::not_found("child profile", id))
}

pub fn update_child(conn: &Connection, c: &ChildProfile) -> AppResult<()> {
    conn.execute(
        "UPDATE child_profiles SET name=?1, birth_year=?2, avatar=?3, daily_limit_minutes=?4,
         weekly_limit_minutes=?5, bedtime_start=?6, bedtime_end=?7, wind_down_minutes=?8,
         is_active=?9, device_id=?10 WHERE id=?11",
        params![
            c.name,
            c.birth_year,
            c.avatar,
            c.daily_limit_minutes,
            c.weekly_limit_minutes,
            c.bedtime_start,
            c.bedtime_end,
            c.wind_down_minutes,
            c.is_active,
            c.device_id,
            c.id
        ],
    )?;
    Ok(())
}

pub fn delete_child(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM child_profiles WHERE id = ?1", params![id])?;
    Ok(())
}

/// Change the App Time Bank. Returns the new balance, never below zero.
pub fn adjust_time_bank(conn: &Connection, child_id: i64, delta: i64) -> AppResult<i64> {
    conn.execute(
        "UPDATE child_profiles SET time_bank_minutes = MAX(0, time_bank_minutes + ?1) WHERE id = ?2",
        params![delta, child_id],
    )?;
    let balance: Option<i64> = conn
        .query_row(
            "SELECT time_bank_minutes FROM child_profiles WHERE id = ?1",
            params![child_id],
            |r| r.get(0),
        )
        .optional()?;
    balance.ok_or_else(|| crate::database::not_found("child profile", child_id))
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

pub fn create_device(
    conn: &Connection,
    name: &str,
    os_version: Option<&str>,
    encrypted_device_key: &str,
    is_primary: bool,
) -> AppResult<Device> {
    conn.execute(
        "INSERT INTO devices (name, os_version, device_key, is_primary, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![name, os_version, encrypted_device_key, is_primary, now_utc_string()],
    )?;
    get_device(conn, conn.last_insert_rowid())?.ok_or_else(|| AppError::Internal("device insert failed".into()))
}

pub fn list_devices(conn: &Connection) -> AppResult<Vec<Device>> {
    let mut stmt = conn.prepare("SELECT * FROM devices ORDER BY is_primary DESC, name COLLATE NOCASE")?;
    let rows = stmt.query_map([], Device::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_device(conn: &Connection, id: i64) -> AppResult<Option<Device>> {
    Ok(conn
        .query_row("SELECT * FROM devices WHERE id = ?1", params![id], Device::from_row)
        .optional()?)
}

pub fn update_device(
    conn: &Connection,
    id: i64,
    name: &str,
    is_primary: bool,
    protection_enabled: bool,
) -> AppResult<()> {
    conn.execute(
        "UPDATE devices SET name = ?1, is_primary = ?2, protection_enabled = ?3 WHERE id = ?4",
        params![name, is_primary, protection_enabled, id],
    )?;
    Ok(())
}

pub fn delete_device(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("UPDATE child_profiles SET device_id = NULL WHERE device_id = ?1", params![id])?;
    conn.execute("DELETE FROM devices WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn touch_device_heartbeat(conn: &Connection, id: i64, service_version: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE devices SET last_seen_at = ?1, service_version = ?2 WHERE id = ?3",
        params![now_utc_string(), service_version, id],
    )?;
    Ok(())
}

/// The device this installation represents. Creates a primary device row on
/// first run.
pub fn ensure_local_device(conn: &Connection, encrypted_device_key: &str) -> AppResult<Device> {
    if let Some(d) = conn
        .query_row("SELECT * FROM devices WHERE is_primary = 1 LIMIT 1", [], Device::from_row)
        .optional()?
    {
        return Ok(d);
    }
    let name = hostname();
    let os = format!("Windows {}", std::env::consts::OS);
    create_device(conn, &name, Some(&os), encrypted_device_key, true)
}

pub fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Windows PC".to_string())
}

// ---------------------------------------------------------------------------
// Homework Mode
// ---------------------------------------------------------------------------

pub fn create_homework_profile(
    conn: &Connection,
    child_id: i64,
    name: &str,
    duration_minutes: i64,
    break_interval_minutes: i64,
    allowed_categories: &str,
    blocked_apps: &str,
    allowed_websites: &str,
    block_other_websites: bool,
) -> AppResult<HomeworkProfile> {
    conn.execute(
        "INSERT INTO homework_profiles
         (child_id, name, duration_minutes, break_interval_minutes, allowed_categories,
          blocked_apps, allowed_websites, block_other_websites, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            child_id,
            name,
            duration_minutes,
            break_interval_minutes,
            allowed_categories,
            blocked_apps,
            allowed_websites,
            block_other_websites,
            now_utc_string()
        ],
    )?;
    get_homework_profile(conn, conn.last_insert_rowid())?
        .ok_or_else(|| AppError::Internal("homework profile insert failed".into()))
}

pub fn get_homework_profile(conn: &Connection, id: i64) -> AppResult<Option<HomeworkProfile>> {
    Ok(conn
        .query_row(
            "SELECT * FROM homework_profiles WHERE id = ?1",
            params![id],
            HomeworkProfile::from_row,
        )
        .optional()?)
}

pub fn list_homework_profiles(conn: &Connection, child_id: i64) -> AppResult<Vec<HomeworkProfile>> {
    let mut stmt = conn.prepare("SELECT * FROM homework_profiles WHERE child_id = ?1 ORDER BY name")?;
    let rows = stmt.query_map(params![child_id], HomeworkProfile::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn update_homework_profile(conn: &Connection, p: &HomeworkProfile) -> AppResult<()> {
    conn.execute(
        "UPDATE homework_profiles SET name=?1, duration_minutes=?2, break_interval_minutes=?3,
         allowed_categories=?4, blocked_apps=?5, allowed_websites=?6, block_other_websites=?7
         WHERE id=?8 AND child_id=?9",
        params![
            p.name,
            p.duration_minutes,
            p.break_interval_minutes,
            p.allowed_categories,
            p.blocked_apps,
            p.allowed_websites,
            p.block_other_websites,
            p.id,
            p.child_id
        ],
    )?;
    Ok(())
}

pub fn delete_homework_profile(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE schedules SET homework_profile_id = NULL WHERE homework_profile_id = ?1",
        params![id],
    )?;
    conn.execute("DELETE FROM homework_profiles WHERE id = ?1", params![id])?;
    Ok(())
}

/// Start a session, ending any open session for the child first.
pub fn start_homework_session(
    conn: &Connection,
    child_id: i64,
    profile_id: i64,
    started_at: &str,
    ends_at: &str,
    next_break_at: Option<&str>,
) -> AppResult<HomeworkSession> {
    conn.execute(
        "UPDATE homework_sessions SET ended_at = ?1, ended_reason = 'replaced'
         WHERE child_id = ?2 AND ended_at IS NULL",
        params![started_at, child_id],
    )?;
    conn.execute(
        "INSERT INTO homework_sessions (child_id, profile_id, started_at, ends_at, next_break_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![child_id, profile_id, started_at, ends_at, next_break_at],
    )?;
    let id = conn.last_insert_rowid();
    get_homework_session(conn, id)?.ok_or_else(|| AppError::Internal("homework session insert failed".into()))
}

pub fn get_homework_session(conn: &Connection, id: i64) -> AppResult<Option<HomeworkSession>> {
    Ok(conn
        .query_row(
            "SELECT * FROM homework_sessions WHERE id = ?1",
            params![id],
            HomeworkSession::from_row,
        )
        .optional()?)
}

pub fn active_homework_session(conn: &Connection, child_id: i64) -> AppResult<Option<HomeworkSession>> {
    Ok(conn
        .query_row(
            "SELECT * FROM homework_sessions WHERE child_id = ?1 AND ended_at IS NULL ORDER BY id DESC LIMIT 1",
            params![child_id],
            HomeworkSession::from_row,
        )
        .optional()?)
}

pub fn end_homework_session(conn: &Connection, id: i64, ended_at: &str, reason: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE homework_sessions SET ended_at = ?1, ended_reason = ?2 WHERE id = ?3 AND ended_at IS NULL",
        params![ended_at, reason, id],
    )?;
    Ok(())
}

pub fn update_next_break(conn: &Connection, id: i64, next_break_at: Option<&str>) -> AppResult<()> {
    conn.execute(
        "UPDATE homework_sessions SET next_break_at = ?1 WHERE id = ?2",
        params![next_break_at, id],
    )?;
    Ok(())
}

/// End sessions whose scheduled time has passed. Returns the number ended so
/// callers can notify parents ("automatic schedule restoration").
pub fn expire_homework_sessions(conn: &Connection, now_utc: &str) -> AppResult<Vec<HomeworkSession>> {
    let mut stmt = conn.prepare(
        "SELECT * FROM homework_sessions WHERE ended_at IS NULL AND ends_at <= ?1",
    )?;
    let expired: Vec<HomeworkSession> = stmt
        .query_map(params![now_utc], HomeworkSession::from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    for s in &expired {
        end_homework_session(conn, s.id, now_utc, "completed")?;
    }
    Ok(expired)
}
