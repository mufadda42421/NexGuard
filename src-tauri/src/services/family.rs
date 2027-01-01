//! Family management: child profiles, schedules, settings and the read model
//! for the child interface.

use std::collections::HashMap;

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    parse_hhmm, ChildStatus, Notification, PermissionRequest, Role, Schedule, ScheduleKind,
    Session, WebsiteRule,
};
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::{audit, screen_time};

pub fn list_children(db: &Database, role: Role) -> AppResult<Vec<crate::models::ChildProfile>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::family::list_children(&conn)
}

pub fn list_children_with_status(db: &Database, role: Role, now: NaiveDateTime) -> AppResult<Vec<ChildStatus>> {
    rbac::require(role, Permission::ViewReports)?;
    let children = {
        let conn = db.conn();
        database::family::list_children(&conn)?
    };
    let mut out = Vec::new();
    for c in &children {
        out.push(screen_time::child_status(db, c, now)?);
    }
    Ok(out)
}

pub fn create_child(
    db: &Database,
    role: Role,
    name: &str,
    birth_year: Option<i64>,
    avatar: &str,
    daily_limit_minutes: i64,
    weekly_limit_minutes: i64,
    bedtime_start: Option<&str>,
    bedtime_end: Option<&str>,
    wind_down_minutes: i64,
) -> AppResult<crate::models::ChildProfile> {
    rbac::require(role, Permission::ManageFamily)?;
    let name = validation::validate_display_name(name)?;
    if let Some(y) = birth_year {
        if !(1990..=2035).contains(&y) {
            return Err(AppError::Validation("birth year looks wrong".into()));
        }
    }
    let daily = validation::validate_minutes(daily_limit_minutes, 24 * 60, "daily limit")?;
    let weekly = validation::validate_minutes(weekly_limit_minutes, 7 * 24 * 60, "weekly limit")?;
    let wind_down = validation::validate_minutes(wind_down_minutes, 180, "wind-down")?;
    let avatar = sanitize_avatar(avatar);
    let (bed_start, bed_end) = validate_bedtime(bedtime_start, bedtime_end)?;

    let parent_id = {
        let conn = db.conn();
        conn.query_row("SELECT id FROM users WHERE role = 'parent' ORDER BY id LIMIT 1", [], |r| r.get::<_, i64>(0))
            .map_err(|_| AppError::Internal("no parent account".into()))?
    };
    let child = {
        let conn = db.conn();
        database::family::create_child(
            &conn,
            parent_id,
            &name,
            birth_year,
            &avatar,
            daily,
            weekly,
            bed_start.as_deref(),
            bed_end.as_deref(),
            wind_down,
        )?
    };
    audit::record(db, role.as_str(), "child.create", &format!("child #{} '{}'", child.id, child.name));
    screen_time::bump_config(db);
    Ok(child)
}

pub fn update_child(
    db: &Database,
    role: Role,
    child_id: i64,
    name: &str,
    birth_year: Option<i64>,
    avatar: &str,
) -> AppResult<crate::models::ChildProfile> {
    rbac::require(role, Permission::ManageFamily)?;
    let name = validation::validate_display_name(name)?;
    let avatar = sanitize_avatar(avatar);
    let child = {
        let conn = db.conn();
        let mut child = database::family::require_child(&conn, child_id)?;
        child.name = name;
        child.birth_year = birth_year;
        child.avatar = avatar;
        database::family::update_child(&conn, &child)?;
        child
    };
    audit::record(db, role.as_str(), "child.update", &format!("child #{} '{}'", child_id, child.name));
    screen_time::bump_config(db);
    Ok(child)
}

pub fn delete_child(db: &Database, role: Role, child_id: i64) -> AppResult<()> {
    rbac::require(role, Permission::ManageFamily)?;
    {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        database::family::delete_child(&conn, child_id)?;
    }
    audit::record(db, role.as_str(), "child.delete", &format!("child #{child_id} and all related data"));
    screen_time::bump_config(db);
    Ok(())
}

/// Bind a child profile to a device (the protection service enforces the
/// rules of the child bound to its PC).
pub fn assign_child_to_device(db: &Database, role: Role, child_id: i64, device_id: Option<i64>) -> AppResult<()> {
    rbac::require(role, Permission::ManageFamily)?;
    {
        let conn = db.conn();
        let mut child = database::family::require_child(&conn, child_id)?;
        if let Some(id) = device_id {
            if database::family::get_device(&conn, id)?.is_none() {
                return Err(database::not_found("device", id));
            }
            // One child per device: unbind whoever was bound before.
            conn.execute(
                "UPDATE child_profiles SET device_id = NULL WHERE device_id = ?1 AND id <> ?2",
                rusqlite::params![id, child_id],
            )?;
        }
        child.device_id = device_id;
        database::family::update_child(&conn, &child)?;
    }
    audit::record(
        db,
        role.as_str(),
        "child.assign_device",
        &format!("child #{child_id} device {device_id:?}"),
    );
    screen_time::bump_config(db);
    Ok(())
}

fn sanitize_avatar(avatar: &str) -> String {
    let a = avatar.trim().to_lowercase();
    match a.as_str() {
        "shield" | "star" | "rocket" | "fox" | "owl" | "bear" | "panda" | "lion" => a,
        _ => "shield".to_string(),
    }
}

fn validate_bedtime(start: Option<&str>, end: Option<&str>) -> AppResult<(Option<String>, Option<String>)> {
    match (start, end) {
        (None, None) => Ok((None, None)),
        (Some(""), Some("")) | (Some(""), None) | (None, Some("")) => Ok((None, None)),
        (Some(s), Some(e)) => {
            let s = validation::validate_hhmm(s, "bedtime start")?;
            let e = validation::validate_hhmm(e, "bedtime end")?;
            if s == e {
                return Err(AppError::Validation("bedtime start and end must differ".into()));
            }
            Ok((Some(s), Some(e)))
        }
        _ => Err(AppError::Validation("set both bedtime start and end, or clear both".into())),
    }
}

// ---------------------------------------------------------------------------
// Schedules
// ---------------------------------------------------------------------------

pub fn list_schedules(db: &Database, role: Role, child_id: i64) -> AppResult<Vec<Schedule>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::rules::list_schedules(&conn, child_id)
}

pub fn create_schedule(
    db: &Database,
    role: Role,
    child_id: i64,
    name: &str,
    kind: ScheduleKind,
    days_mask: i64,
    start: &str,
    end: &str,
    homework_profile_id: Option<i64>,
) -> AppResult<Schedule> {
    rbac::require(role, Permission::EditRules)?;
    let name = validation::sanitize_text(name, 40);
    if name.is_empty() {
        return Err(AppError::Validation("schedule needs a name".into()));
    }
    let days = validation::validate_days_mask(days_mask)?;
    let start_min = parse_hhmm(&validation::validate_hhmm(start, "start")?).unwrap_or(0);
    let end_min = parse_hhmm(&validation::validate_hhmm(end, "end")?).unwrap_or(0);
    if start_min == end_min {
        return Err(AppError::Validation("schedule start and end must differ".into()));
    }
    if kind == ScheduleKind::Homework {
        let conn = db.conn();
        if homework_profile_id.is_none() {
            return Err(AppError::Validation("homework schedules need a homework profile".into()));
        }
    }
    let schedule = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        if let Some(pid) = homework_profile_id {
            let p = database::family::get_homework_profile(&conn, pid)?
                .filter(|p| p.child_id == child_id)
                .ok_or_else(|| database::not_found("homework profile", pid))?;
            let _ = p;
        }
        database::rules::create_schedule(&conn, child_id, &name, kind, days, start_min, end_min, true, homework_profile_id)?
    };
    audit::record(
        db,
        role.as_str(),
        "schedule.create",
        &format!("child #{child_id} '{}' {} days={} {}-{}", name, kind.as_str(), days, start, end),
    );
    screen_time::bump_config(db);
    Ok(schedule)
}

pub fn update_schedule(
    db: &Database,
    role: Role,
    schedule_id: i64,
    name: &str,
    days_mask: i64,
    start: &str,
    end: &str,
    enabled: bool,
) -> AppResult<Schedule> {
    rbac::require(role, Permission::EditRules)?;
    let name = validation::sanitize_text(name, 40);
    if name.is_empty() {
        return Err(AppError::Validation("schedule needs a name".into()));
    }
    let days = validation::validate_days_mask(days_mask)?;
    let start_min = parse_hhmm(&validation::validate_hhmm(start, "start")?).unwrap_or(0);
    let end_min = parse_hhmm(&validation::validate_hhmm(end, "end")?).unwrap_or(0);
    if start_min == end_min {
        return Err(AppError::Validation("schedule start and end must differ".into()));
    }
    let schedule = {
        let conn = db.conn();
        let mut s = database::rules::get_schedule(&conn, schedule_id)?
            .ok_or_else(|| database::not_found("schedule", schedule_id))?;
        s.name = name;
        s.days_mask = days;
        s.start_min = start_min;
        s.end_min = end_min;
        s.enabled = enabled;
        database::rules::update_schedule(&conn, &s)?;
        s
    };
    audit::record(db, role.as_str(), "schedule.update", &format!("schedule #{schedule_id}"));
    screen_time::bump_config(db);
    Ok(schedule)
}

pub fn delete_schedule(db: &Database, role: Role, schedule_id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::rules::delete_schedule(&conn, schedule_id)?;
    }
    audit::record(db, role.as_str(), "schedule.delete", &format!("schedule #{schedule_id}"));
    screen_time::bump_config(db);
    Ok(())
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

const EDITABLE_SETTINGS: &[&str] = &[
    "family_name",
    "warning_lead_minutes",
    "emergency_minutes",
    "app_time_bank_enabled",
    "usb_notifications_enabled",
    "install_notifications_enabled",
    "remote_api_enabled",
    "remote_api_port",
    "service_heartbeat_timeout_secs",
];

pub fn list_settings(db: &Database, role: Role) -> AppResult<Vec<(String, String)>> {
    rbac::require(role, Permission::ChangeSettings)?;
    let conn = db.conn();
    database::notifications::list_settings(&conn)
}

pub fn update_setting(db: &Database, role: Role, key: &str, value: &str) -> AppResult<()> {
    rbac::require(role, Permission::ChangeSettings)?;
    if !EDITABLE_SETTINGS.contains(&key) {
        return Err(AppError::Validation(format!("setting '{key}' cannot be changed here")));
    }
    let value = value.trim();
    let normalized = match key {
        "family_name" => {
            let v = validation::sanitize_text(value, 60);
            if v.is_empty() {
                return Err(AppError::Validation("family name must not be empty".into()));
            }
            v
        }
        "warning_lead_minutes" => validation::validate_minutes(value.parse().unwrap_or(-1), 120, key)?.to_string(),
        "emergency_minutes" => {
            let v = validation::validate_minutes(value.parse().unwrap_or(-1), 60, key)?;
            if v < 1 {
                return Err(AppError::Validation("emergency time must be at least 1 minute".into()));
            }
            v.to_string()
        }
        "service_heartbeat_timeout_secs" => validation::validate_minutes(value.parse().unwrap_or(-1), 600, key)?.to_string(),
        "remote_api_port" => {
            let p: u16 = value.parse().map_err(|_| AppError::Validation("port must be a number".into()))?;
            if p < 1024 {
                return Err(AppError::Validation("port must be 1024 or higher".into()));
            }
            p.to_string()
        }
        "remote_api_enabled" | "app_time_bank_enabled" | "usb_notifications_enabled" | "install_notifications_enabled" => {
            match value.to_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => "true".to_string(),
                "false" | "0" | "no" | "off" => "false".to_string(),
                _ => return Err(AppError::Validation(format!("{key} must be true or false"))),
            }
        }
        _ => value.to_string(),
    };
    {
        let conn = db.conn();
        database::notifications::set_setting(&conn, key, &normalized)?;
    }
    audit::record(db, role.as_str(), "settings.update", &format!("{key}={normalized}"));
    screen_time::bump_config(db);
    Ok(())
}

// ---------------------------------------------------------------------------
// Child interface read model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChildHome {
    pub status: ChildStatus,
    pub allowed_apps: Vec<AppView>,
    pub blocked_websites: Vec<String>,
    pub allowed_websites: Vec<String>,
    pub schedules: Vec<Schedule>,
    pub notifications: Vec<Notification>,
    pub requests: Vec<PermissionRequest>,
    pub time_bank_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppView {
    pub app_id: i64,
    pub name: String,
    pub exe_name: String,
    pub category: String,
    pub daily_limit_minutes: Option<i64>,
    pub allowed_window: Option<String>,
    pub temporary_until: Option<String>,
}

/// Everything the child interface is allowed to see. No parent credentials,
/// no audit log, no reports of other children.
pub fn child_home(db: &Database, session: &Session, now: NaiveDateTime) -> AppResult<ChildHome> {
    rbac::require(session.role, Permission::ViewOwnStatus)?;
    let child_id = session
        .child_profile_id
        .ok_or_else(|| AppError::Forbidden("not a child session".into()))?;
    let child = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?
    };
    let status = screen_time::child_status(db, &child, now)?;
    let (rules, website_rules, schedules, notifications, requests, bank_enabled) = {
        let conn = db.conn();
        (
            database::rules::list_app_rules(&conn, child_id)?,
            database::rules::list_website_rules(&conn, child_id)?,
            database::rules::list_schedules(&conn, child_id)?,
            database::notifications::list_notifications(&conn, 20, false)?,
            database::requests::list_requests(&conn, Some(child_id), None, 20)?,
            database::notifications::get_bool_setting(&conn, "app_time_bank_enabled", true)?,
        )
    };
    let allowed_apps: Vec<AppView> = rules
        .iter()
        .filter(|r| r.kind == crate::models::AppRuleKind::Allow)
        .map(|r| AppView {
            app_id: r.app_id,
            name: r.app_name.clone(),
            exe_name: r.exe_name.clone(),
            category: r.category.as_str().to_string(),
            daily_limit_minutes: r.daily_limit_minutes,
            allowed_window: r.allowed_window.clone(),
            temporary_until: r.temporary_until.clone(),
        })
        .collect();
    let (blocked_websites, allowed_websites) = split_websites(&website_rules);
    Ok(ChildHome {
        status,
        allowed_apps,
        blocked_websites,
        allowed_websites,
        schedules,
        notifications: notifications.into_iter().filter(|n| n.child_id == Some(child_id) || n.child_id.is_none()).take(15).collect(),
        requests,
        time_bank_enabled: bank_enabled,
    })
}

fn split_websites(rules: &[WebsiteRule]) -> (Vec<String>, Vec<String>) {
    let mut blocked = Vec::new();
    let mut allowed = Vec::new();
    for r in rules {
        match r.kind {
            crate::models::WebsiteRuleKind::Block => blocked.push(r.pattern.clone()),
            crate::models::WebsiteRuleKind::Allow => allowed.push(r.pattern.clone()),
        }
    }
    (blocked, allowed)
}

#[allow(dead_code)]
pub fn settings_map(db: &Database) -> AppResult<HashMap<String, String>> {
    let conn = db.conn();
    Ok(database::notifications::list_settings(&conn)?.into_iter().collect())
}
