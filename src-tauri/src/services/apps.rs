//! Application management: discovery, categories, allow/block rules,
//! individual limits and temporary parent-approved access.

use chrono::{Duration, Utc};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    now_utc_string, utc_to_string, AppCategory, AppRuleKind, Application, ApplicationRule, Role,
};
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::audit;

pub fn list_applications(db: &Database, role: Role) -> AppResult<Vec<Application>> {
    rbac::require(role, Permission::EditRules)?;
    let conn = db.conn();
    database::rules::list_applications(&conn)
}

/// Scan the machine for installed and running applications. Requires no
/// elevation: the registry keys are world-readable.
pub fn refresh_applications(db: &Database, role: Role) -> AppResult<usize> {
    rbac::require(role, Permission::EditRules)?;
    let count = crate::windows::apps::refresh_installed_apps(db)?;
    audit::record(db, role.as_str(), "apps.refresh", &format!("{count} applications discovered"));
    Ok(count)
}

pub fn set_category(db: &Database, role: Role, app_id: i64, category: AppCategory) -> AppResult<Application> {
    rbac::require(role, Permission::EditRules)?;
    let app = {
        let conn = db.conn();
        let app = database::rules::get_application(&conn, app_id)?
            .ok_or_else(|| database::not_found("application", app_id))?;
        database::rules::set_application_category(&conn, app_id, category)?;
        let mut updated = app;
        updated.category = category;
        updated
    };
    audit::record(
        db,
        role.as_str(),
        "apps.category",
        &format!("{} → {}", app.name, category.as_str()),
    );
    crate::services::screen_time::bump_config(db);
    Ok(app)
}

/// Create or update a rule for one child and one application.
pub fn set_app_rule(
    db: &Database,
    role: Role,
    child_id: i64,
    app_id: i64,
    kind: AppRuleKind,
    daily_limit_minutes: Option<i64>,
    allowed_window: Option<&str>,
) -> AppResult<ApplicationRule> {
    rbac::require(role, Permission::EditRules)?;
    let limit = match daily_limit_minutes {
        Some(v) => Some(validation::validate_minutes(v, 24 * 60, "app time limit")?),
        None => None,
    };
    let window = match allowed_window {
        Some(w) if !w.trim().is_empty() => Some(validation::validate_window(w)?),
        _ => None,
    };
    let rule = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        database::rules::get_application(&conn, app_id)?
            .ok_or_else(|| database::not_found("application", app_id))?;
        database::rules::upsert_app_rule(&conn, child_id, app_id, kind, limit, window.as_deref())?
    };
    audit::record(
        db,
        role.as_str(),
        "apps.rule",
        &format!(
            "child #{} app '{}' → {} limit={:?} window={:?}",
            child_id, rule.app_name, kind.as_str(), limit, window
        ),
    );
    crate::services::screen_time::bump_config(db);
    Ok(rule)
}

pub fn remove_app_rule(db: &Database, role: Role, child_id: i64, app_id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::rules::delete_app_rule(&conn, child_id, app_id)?;
    }
    audit::record(
        db,
        role.as_str(),
        "apps.rule_removed",
        &format!("child #{child_id} app #{app_id}"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(())
}

pub fn list_app_rules(db: &Database, role: Role, child_id: i64) -> AppResult<Vec<ApplicationRule>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::rules::list_app_rules(&conn, child_id)
}

/// Parent-approved temporary access to a blocked app. Returns the new expiry.
pub fn grant_temporary_access(
    db: &Database,
    role: Role,
    child_id: i64,
    app_id: i64,
    minutes: i64,
) -> AppResult<String> {
    rbac::require(role, Permission::EditRules)?;
    let minutes = validation::validate_minutes(minutes, 24 * 60, "temporary access")?;
    if minutes == 0 {
        return Err(AppError::Validation("temporary access needs at least 1 minute".into()));
    }
    let until = utc_to_string(Utc::now() + Duration::minutes(minutes));
    {
        let conn = db.conn();
        let rule = database::rules::app_rule_by_app(&conn, child_id, app_id)?
            .ok_or_else(|| AppError::Validation("this app has no block rule to override".into()))?;
        if rule.kind != AppRuleKind::Block {
            return Err(AppError::Validation("temporary access only applies to blocked apps".into()));
        }
        database::rules::set_app_temporary_access(&conn, child_id, app_id, Some(&until))?;
    }
    audit::record(
        db,
        role.as_str(),
        "apps.temporary_access",
        &format!("child #{child_id} app #{app_id} for {minutes} min"),
    );
    crate::services::screen_time::bump_config(db);
    let _ = crate::services::notifications::notify(
        db,
        Some(child_id),
        crate::models::NotificationKind::System,
        "Temporary app access approved",
        &format!("A parent allowed temporary access for {minutes} minutes."),
        "success",
    );
    Ok(until)
}

pub fn revoke_temporary_access(db: &Database, role: Role, child_id: i64, app_id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::rules::set_app_temporary_access(&conn, child_id, app_id, None)?;
    }
    audit::record(
        db,
        role.as_str(),
        "apps.temporary_access_revoked",
        &format!("child #{child_id} app #{app_id}"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(())
}

/// Executable paths of every app that is blocked for any active child and has
/// no valid temporary access. Used to build firewall rules.
pub fn blocked_executable_paths(db: &Database) -> AppResult<Vec<String>> {
    let conn = db.conn();
    let now = now_utc_string();
    let mut stmt = conn.prepare(
        "SELECT DISTINCT a.exe_path FROM application_rules r
         JOIN applications a ON a.id = r.app_id
         JOIN child_profiles c ON c.id = r.child_id
         WHERE r.kind = 'block' AND c.is_active = 1 AND a.exe_path <> ''
           AND (r.temporary_until IS NULL OR r.temporary_until <= ?1)",
    )?;
    let rows = stmt.query_map(rusqlite::params![now], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
