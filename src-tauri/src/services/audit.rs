use crate::database::notifications as repo;
use crate::database::Database;
use crate::error::AppResult;
use crate::models::{AuditEntry, Role};
use crate::security::rbac::{self, Permission};

/// Append an audit entry. Never fails the caller: audit problems are logged.
pub fn record(db: &Database, actor: &str, action: &str, detail: &str) {
    let conn = db.conn();
    if let Err(e) = repo::insert_audit(&conn, actor, action, detail) {
        eprintln!("[nexguard] audit write failed: {e}");
    }
}

pub fn list(db: &Database, role: Role, limit: i64) -> AppResult<Vec<AuditEntry>> {
    rbac::require(role, Permission::ChangeSettings)?;
    let conn = db.conn();
    repo::list_audit(&conn, limit.clamp(1, 500))
}
