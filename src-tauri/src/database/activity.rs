use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;
use crate::models::{ActivityKind, ActivityRecord, BlockedAttempt};

/// Lean projection used for report aggregation.
#[derive(Debug, Clone)]
pub struct UsageRow {
    pub occurred_at: String,
    pub kind: ActivityKind,
    pub app_name: Option<String>,
    pub exe_name: Option<String>,
    pub category: Option<String>,
    pub domain: Option<String>,
    pub duration_secs: i64,
    pub blocked: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn insert_activity(
    conn: &Connection,
    child_id: i64,
    device_id: Option<i64>,
    kind: ActivityKind,
    app_name: Option<&str>,
    exe_path: Option<&str>,
    category: Option<&str>,
    domain: Option<&str>,
    detail: Option<&str>,
    duration_secs: i64,
    blocked: bool,
    occurred_at: &str,
) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO activity_records
         (child_id, device_id, kind, app_name, exe_path, category, domain, detail, duration_secs, blocked, occurred_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            child_id,
            device_id,
            kind.as_str(),
            app_name,
            exe_path,
            category,
            domain,
            detail,
            duration_secs,
            blocked,
            occurred_at
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list_usage(
    conn: &Connection,
    child_id: Option<i64>,
    from_utc: &str,
    to_utc: &str,
) -> AppResult<Vec<UsageRow>> {
    let sql = "SELECT occurred_at, kind, app_name, exe_path, category, domain, duration_secs, blocked
               FROM activity_records
               WHERE occurred_at >= ?1 AND occurred_at < ?2 AND (?3 IS NULL OR child_id = ?3)
               ORDER BY occurred_at";
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![from_utc, to_utc, child_id], |r| {
        let kind: String = r.get(1)?;
        let exe_path: Option<String> = r.get(4)?;
        Ok(UsageRow {
            occurred_at: r.get(0)?,
            kind: ActivityKind::parse(&kind).unwrap_or(ActivityKind::System),
            app_name: r.get(2)?,
            exe_name: exe_path, // exe_path column stores the exe name for usage rows
            category: r.get(5)?,
            domain: r.get(6).ok().flatten(),
            duration_secs: r.get(7)?,
            blocked: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn list_recent_records(
    conn: &Connection,
    child_id: Option<i64>,
    limit: i64,
) -> AppResult<Vec<ActivityRecord>> {
    let mut stmt = conn.prepare(
        "SELECT * FROM activity_records WHERE (?1 IS NULL OR child_id = ?1)
         ORDER BY occurred_at DESC, id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![child_id, limit], ActivityRecord::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Total measured usage in seconds (both foreground app time and website time
/// are kept separate; screen time is computed from `app` rows only).
pub fn sum_usage(conn: &Connection, child_id: i64, from_utc: &str, to_utc: &str, kind: ActivityKind) -> AppResult<i64> {
    let secs: Option<i64> = conn.query_row(
        "SELECT SUM(duration_secs) FROM activity_records
         WHERE child_id = ?1 AND kind = ?2 AND occurred_at >= ?3 AND occurred_at < ?4",
        params![child_id, kind.as_str(), from_utc, to_utc],
        |r| r.get(0),
    )?;
    Ok(secs.unwrap_or(0))
}

pub fn sum_app_usage_for_exe(
    conn: &Connection,
    child_id: i64,
    exe_name: &str,
    from_utc: &str,
    to_utc: &str,
) -> AppResult<i64> {
    let secs: Option<i64> = conn.query_row(
        "SELECT SUM(duration_secs) FROM activity_records
         WHERE child_id = ?1 AND kind = 'app' AND exe_path = ?2 AND occurred_at >= ?3 AND occurred_at < ?4",
        params![child_id, exe_name.to_lowercase(), from_utc, to_utc],
        |r| r.get(0),
    )?;
    Ok(secs.unwrap_or(0))
}

pub fn sum_category_usage(
    conn: &Connection,
    child_id: i64,
    category: &str,
    from_utc: &str,
    to_utc: &str,
) -> AppResult<i64> {
    let secs: Option<i64> = conn.query_row(
        "SELECT SUM(duration_secs) FROM activity_records
         WHERE child_id = ?1 AND kind = 'app' AND category = ?2 AND occurred_at >= ?3 AND occurred_at < ?4",
        params![child_id, category, from_utc, to_utc],
        |r| r.get(0),
    )?;
    Ok(secs.unwrap_or(0))
}

pub fn recent_blocked(conn: &Connection, child_id: Option<i64>, limit: i64) -> AppResult<Vec<BlockedAttempt>> {
    let mut stmt = conn.prepare(
        "SELECT occurred_at, app_name, domain, detail FROM activity_records
         WHERE blocked = 1 AND (?1 IS NULL OR child_id = ?1)
         ORDER BY occurred_at DESC, id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![child_id, limit], |r| {
        Ok(BlockedAttempt {
            occurred_at: r.get(0)?,
            app_name: r.get(1)?,
            domain: r.get(2)?,
            detail: r.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Retention: delete activity older than `cutoff_utc`. Returns rows removed.
pub fn purge_older_than(conn: &Connection, cutoff_utc: &str) -> AppResult<usize> {
    Ok(conn.execute("DELETE FROM activity_records WHERE occurred_at < ?1", params![cutoff_utc])?)
}

pub fn last_activity_time(conn: &Connection, child_id: i64) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT MAX(occurred_at) FROM activity_records WHERE child_id = ?1 AND kind = 'app'",
            params![child_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}
