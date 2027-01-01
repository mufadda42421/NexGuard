use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;
use crate::models::{now_utc_string, AuditEntry, Notification, NotificationKind};

// ---------------------------------------------------------------------------
// Notifications
// ---------------------------------------------------------------------------

pub fn create_notification(
    conn: &Connection,
    child_id: Option<i64>,
    kind: NotificationKind,
    title: &str,
    body: &str,
    severity: &str,
) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO notifications (child_id, kind, title, body, severity, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![child_id, kind.as_str(), title, body, severity, now_utc_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Avoid notification spam: true when an unread notification with the same
/// kind, child and title already exists within the last `within_minutes`.
pub fn recent_duplicate_exists(
    conn: &Connection,
    child_id: Option<i64>,
    kind: NotificationKind,
    title: &str,
    since_utc: &str,
) -> AppResult<bool> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM notifications
         WHERE (?1 IS NULL OR child_id = ?1) AND kind = ?2 AND title = ?3 AND created_at >= ?4",
        params![child_id, kind.as_str(), title, since_utc],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

pub fn list_notifications(conn: &Connection, limit: i64, unread_only: bool) -> AppResult<Vec<Notification>> {
    let mut stmt = conn.prepare(
        "SELECT n.*, c.name AS child_name FROM notifications n
         LEFT JOIN child_profiles c ON c.id = n.child_id
         WHERE (?1 = 0 OR n.is_read = 0)
         ORDER BY n.created_at DESC, n.id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![unread_only, limit], Notification::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn mark_notification_read(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("UPDATE notifications SET is_read = 1 WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn mark_all_notifications_read(conn: &Connection) -> AppResult<()> {
    conn.execute("UPDATE notifications SET is_read = 1 WHERE is_read = 0", [])?;
    Ok(())
}

pub fn unread_notification_count(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT count(*) FROM notifications WHERE is_read = 0", [], |r| r.get(0))?)
}

// ---------------------------------------------------------------------------
// Audit log
// ---------------------------------------------------------------------------

pub fn insert_audit(conn: &Connection, actor: &str, action: &str, detail: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO audit_log (actor, action, detail, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![actor, action, detail, now_utc_string()],
    )?;
    Ok(())
}

pub fn list_audit(conn: &Connection, limit: i64) -> AppResult<Vec<AuditEntry>> {
    let mut stmt = conn.prepare("SELECT * FROM audit_log ORDER BY id DESC LIMIT ?1")?;
    let rows = stmt.query_map(params![limit], AuditEntry::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0))
        .optional()?)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now_utc_string()],
    )?;
    Ok(())
}

pub fn get_bool_setting(conn: &Connection, key: &str, default: bool) -> AppResult<bool> {
    Ok(get_setting(conn, key)?
        .map(|v| matches!(v.as_str(), "true" | "1" | "yes"))
        .unwrap_or(default))
}

pub fn list_settings(conn: &Connection) -> AppResult<Vec<(String, String)>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings ORDER BY key")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
