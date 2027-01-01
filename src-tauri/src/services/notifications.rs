use crate::database::notifications as repo;
use crate::database::Database;
use crate::error::AppResult;
use crate::models::{Notification, NotificationKind, Role};
use crate::security::rbac::{self, Permission};

/// Create a notification, suppressing exact duplicates within 10 minutes so
/// the alert list stays readable.
pub fn notify(
    db: &Database,
    child_id: Option<i64>,
    kind: NotificationKind,
    title: &str,
    body: &str,
    severity: &str,
) -> AppResult<Option<i64>> {
    let conn = db.conn();
    let since = crate::models::utc_to_string(chrono::Utc::now() - chrono::Duration::minutes(10));
    if repo::recent_duplicate_exists(&conn, child_id, kind, title, &since)? {
        return Ok(None);
    }
    let id = repo::create_notification(&conn, child_id, kind, title, body, severity)?;
    Ok(Some(id))
}

pub fn list(db: &Database, role: Role, limit: i64, unread_only: bool) -> AppResult<Vec<Notification>> {
    if !matches!(role, Role::Parent) {
        return Err(crate::error::AppError::Forbidden(
            "only parents can read family notifications".into(),
        ));
    }
    let conn = db.conn();
    repo::list_notifications(&conn, limit.clamp(1, 200), unread_only)
}

pub fn mark_read(db: &Database, id: i64) -> AppResult<()> {
    let conn = db.conn();
    repo::mark_notification_read(&conn, id)
}

pub fn mark_all_read(db: &Database) -> AppResult<()> {
    let conn = db.conn();
    repo::mark_all_notifications_read(&conn)
}

pub fn unread_count(db: &Database) -> AppResult<i64> {
    let conn = db.conn();
    repo::unread_notification_count(&conn)
}

/// Parent clears a child's notifications (child interface shows only its own).
pub fn list_for_child(db: &Database, child_id: i64, limit: i64) -> AppResult<Vec<Notification>> {
    let conn = db.conn();
    let all = repo::list_notifications(&conn, 200, false)?;
    Ok(all
        .into_iter()
        .filter(|n| n.child_id == Some(child_id) || n.child_id.is_none())
        .take(limit.clamp(1, 100) as usize)
        .collect())
}

#[allow(dead_code)]
pub fn require_parent(role: Role) -> AppResult<()> {
    rbac::require(role, Permission::ManageFamily)
}
