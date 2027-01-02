use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::models::{
    now_utc_string, PermissionRequest, RequestKind, RequestStatus,
};

const REQUEST_SELECT: &str = "SELECT r.*, c.name AS child_name FROM permission_requests r
    JOIN child_profiles c ON c.id = r.child_id";

pub fn create_request(
    conn: &Connection,
    child_id: i64,
    kind: RequestKind,
    message: Option<&str>,
    amount_minutes: i64,
    target: Option<&str>,
) -> AppResult<PermissionRequest> {
    conn.execute(
        "INSERT INTO permission_requests (child_id, kind, message, amount_minutes, target, status, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6)",
        params![child_id, kind.as_str(), message, amount_minutes, target, now_utc_string()],
    )?;
    get_request(conn, conn.last_insert_rowid())?
        .ok_or_else(|| AppError::Internal("request insert failed".into()))
}

pub fn get_request(conn: &Connection, id: i64) -> AppResult<Option<PermissionRequest>> {
    Ok(conn
        .query_row(&format!("{REQUEST_SELECT} WHERE r.id = ?1"), params![id], PermissionRequest::from_row)
        .optional()?)
}

pub fn list_requests(
    conn: &Connection,
    child_id: Option<i64>,
    status: Option<RequestStatus>,
    limit: i64,
) -> AppResult<Vec<PermissionRequest>> {
    let mut stmt = conn.prepare(&format!(
        "{REQUEST_SELECT} WHERE (?1 IS NULL OR r.child_id = ?1) AND (?2 IS NULL OR r.status = ?2)
         ORDER BY r.created_at DESC, r.id DESC LIMIT ?3"
    ))?;
    let rows = stmt.query_map(
        params![child_id, status.map(|s| s.as_str()), limit],
        PermissionRequest::from_row,
    )?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn decide_request(
    conn: &Connection,
    id: i64,
    status: RequestStatus,
    decided_by: i64,
    expires_at: Option<&str>,
) -> AppResult<PermissionRequest> {
    conn.execute(
        "UPDATE permission_requests SET status = ?1, decided_at = ?2, decided_by = ?3, expires_at = ?4
         WHERE id = ?5 AND status = 'pending'",
        params![status.as_str(), now_utc_string(), decided_by, expires_at, id],
    )?;
    get_request(conn, id)?.ok_or_else(|| crate::database::not_found("request", id))
}

/// Pending requests older than `cutoff_utc` expire so they cannot pile up.
pub fn expire_old_pending(conn: &Connection, cutoff_utc: &str) -> AppResult<usize> {
    Ok(conn.execute(
        "UPDATE permission_requests SET status = 'expired' WHERE status = 'pending' AND created_at < ?1",
        params![cutoff_utc],
    )?)
}

pub fn count_pending(conn: &Connection, child_id: i64) -> AppResult<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM permission_requests WHERE child_id = ?1 AND status = 'pending'",
        params![child_id],
        |r| r.get(0),
    )?)
}

/// Minutes granted to a child through approved ExtraTime / EmergencyTime
/// requests that were created inside the window. These extend the day's
/// allowance.
pub fn granted_minutes(conn: &Connection, child_id: i64, from_utc: &str, to_utc: &str) -> AppResult<i64> {
    let mins: Option<i64> = conn.query_row(
        "SELECT SUM(amount_minutes) FROM permission_requests
         WHERE child_id = ?1 AND status = 'approved'
           AND kind IN ('extra_time', 'emergency_time')
           AND created_at >= ?2 AND created_at < ?3",
        params![child_id, from_utc, to_utc],
        |r| r.get(0),
    )?;
    Ok(mins.unwrap_or(0))
}
