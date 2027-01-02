//! Homework Mode: study profiles, sessions, break reminders and automatic
//! schedule restoration.

use chrono::{Duration, NaiveDateTime};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    local_to_utc_string, now_local_naive, parse_utc, utc_to_string, HomeworkProfile, HomeworkSession,
    NotificationKind, Role,
};
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::audit;
use crate::services::notifications;

pub fn list_profiles(db: &Database, role: Role, child_id: i64) -> AppResult<Vec<HomeworkProfile>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::family::list_homework_profiles(&conn, child_id)
}

fn normalize_categories(input: &str) -> AppResult<String> {
    let mut out = Vec::new();
    for part in input.split(',') {
        let p = part.trim().to_lowercase();
        if p.is_empty() {
            continue;
        }
        let cat = crate::models::AppCategory::parse(&p)
            .ok_or_else(|| AppError::Validation(format!("unknown app category '{p}'")))?;
        if !out.contains(&cat.as_str().to_string()) {
            out.push(cat.as_str().to_string());
        }
    }
    if out.is_empty() {
        out.push("education".to_string());
    }
    Ok(out.join(","))
}

fn normalize_apps(input: &str) -> AppResult<String> {
    let mut out = Vec::new();
    for part in input.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let exe = validation::validate_exe_name(p)?;
        if !out.contains(&exe) {
            out.push(exe);
        }
    }
    Ok(out.join(","))
}

fn normalize_domains(input: &str) -> AppResult<String> {
    let mut out = Vec::new();
    for part in input.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let d = validation::normalize_domain(p)?;
        if !out.contains(&d) {
            out.push(d);
        }
    }
    Ok(out.join(","))
}

#[allow(clippy::too_many_arguments)]
pub fn create_profile(
    db: &Database,
    role: Role,
    child_id: i64,
    name: &str,
    duration_minutes: i64,
    break_interval_minutes: i64,
    allowed_categories: &str,
    blocked_apps: &str,
    allowed_websites: &str,
    block_other_websites: bool,
) -> AppResult<HomeworkProfile> {
    rbac::require(role, Permission::EditRules)?;
    let name = validation::sanitize_text(name, 40);
    if name.is_empty() {
        return Err(AppError::Validation("profile name must not be empty".into()));
    }
    let duration = validation::validate_minutes(duration_minutes, 8 * 60, "study duration")?;
    let brk = validation::validate_minutes(break_interval_minutes, 120, "break interval")?;
    let cats = normalize_categories(allowed_categories)?;
    let apps = normalize_apps(blocked_apps)?;
    let domains = normalize_domains(allowed_websites)?;
    let profile = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        database::family::create_homework_profile(
            &conn,
            child_id,
            &name,
            duration,
            brk,
            &cats,
            &apps,
            &domains,
            block_other_websites,
        )?
    };
    audit::record(
        db,
        role.as_str(),
        "homework.profile",
        &format!("child #{child_id} profile '{}'", profile.name),
    );
    crate::services::screen_time::bump_config(db);
    Ok(profile)
}

#[allow(clippy::too_many_arguments)]
pub fn update_profile(
    db: &Database,
    role: Role,
    profile_id: i64,
    name: &str,
    duration_minutes: i64,
    break_interval_minutes: i64,
    allowed_categories: &str,
    blocked_apps: &str,
    allowed_websites: &str,
    block_other_websites: bool,
) -> AppResult<HomeworkProfile> {
    rbac::require(role, Permission::EditRules)?;
    let name = validation::sanitize_text(name, 40);
    if name.is_empty() {
        return Err(AppError::Validation("profile name must not be empty".into()));
    }
    let duration = validation::validate_minutes(duration_minutes, 8 * 60, "study duration")?;
    let brk = validation::validate_minutes(break_interval_minutes, 120, "break interval")?;
    let cats = normalize_categories(allowed_categories)?;
    let apps = normalize_apps(blocked_apps)?;
    let domains = normalize_domains(allowed_websites)?;
    let profile = {
        let conn = db.conn();
        let mut p = database::family::get_homework_profile(&conn, profile_id)?
            .ok_or_else(|| database::not_found("homework profile", profile_id))?;
        p.name = name;
        p.duration_minutes = duration;
        p.break_interval_minutes = brk;
        p.allowed_categories = cats;
        p.blocked_apps = apps;
        p.allowed_websites = domains;
        p.block_other_websites = block_other_websites;
        database::family::update_homework_profile(&conn, &p)?;
        p
    };
    audit::record(
        db,
        role.as_str(),
        "homework.profile_update",
        &format!("profile #{} '{}'", profile.id, profile.name),
    );
    crate::services::screen_time::bump_config(db);
    Ok(profile)
}

pub fn delete_profile(db: &Database, role: Role, profile_id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::family::delete_homework_profile(&conn, profile_id)?;
    }
    audit::record(db, role.as_str(), "homework.profile_removed", &format!("profile #{profile_id}"));
    crate::services::screen_time::bump_config(db);
    Ok(())
}

/// Start a Homework Mode session. Educational apps stay available, selected
/// entertainment apps are blocked, and the end of the session restores the
/// normal schedule automatically.
pub fn start_session(
    db: &Database,
    role: Role,
    child_id: i64,
    profile_id: Option<i64>,
    duration_minutes: Option<i64>,
    now: NaiveDateTime,
) -> AppResult<HomeworkSession> {
    rbac::require(role, Permission::EditRules)?;
    let (profile, started_utc) = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        let profile = match profile_id {
            Some(id) => database::family::get_homework_profile(&conn, id)?
                .filter(|p| p.child_id == child_id)
                .ok_or_else(|| database::not_found("homework profile", id))?,
            None => database::family::list_homework_profiles(&conn, child_id)?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::Validation("create a homework profile first".into()))?,
        };
        (profile, local_to_utc_string(now))
    };
    let duration = duration_minutes.unwrap_or(profile.duration_minutes);
    let duration = validation::validate_minutes(duration, 8 * 60, "study duration")?;
    if duration == 0 {
        return Err(AppError::Validation("study duration must be at least 1 minute".into()));
    }
    let ends_at = local_to_utc_string(now + Duration::minutes(duration));
    let next_break = if profile.break_interval_minutes > 0 {
        Some(local_to_utc_string(now + Duration::minutes(profile.break_interval_minutes)))
    } else {
        None
    };
    let session = {
        let conn = db.conn();
        database::family::start_homework_session(
            &conn,
            child_id,
            profile.id,
            &started_utc,
            &ends_at,
            next_break.as_deref(),
        )?
    };
    audit::record(
        db,
        role.as_str(),
        "homework.start",
        &format!("child #{child_id} profile '{}' for {duration}m", profile.name),
    );
    let _ = notifications::notify(
        db,
        Some(child_id),
        NotificationKind::Homework,
        "Homework Mode started",
        &format!(
            "{} minutes of study. Educational apps and websites stay open.",
            duration
        ),
        "info",
    );
    crate::services::screen_time::bump_config(db);
    Ok(session)
}

pub fn stop_session(db: &Database, role: Role, child_id: i64, reason: &str) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        if let Some(s) = database::family::active_homework_session(&conn, child_id)? {
            database::family::end_homework_session(&conn, s.id, &crate::models::now_utc_string(), reason)?;
        }
    }
    audit::record(
        db,
        role.as_str(),
        "homework.stop",
        &format!("child #{child_id} reason={reason}"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(())
}

/// Periodic maintenance run by the service and by the desktop app:
/// - ends sessions whose time is over and notifies the parent,
/// - creates break reminders at the configured interval.
pub fn tick(db: &Database, now_utc: &str) -> AppResult<()> {
    let now_local = parse_utc(now_utc)
        .map(|t| t.with_timezone(&chrono::Local).naive_local())
        .unwrap_or_else(now_local_naive);

    // 1. Expire finished sessions.
    let expired = {
        let conn = db.conn();
        database::family::expire_homework_sessions(&conn, now_utc)?
    };
    for s in expired {
        audit::record(db, "service", "homework.completed", &format!("child #{} session #{}", s.child_id, s.id));
        let _ = notifications::notify(
            db,
            Some(s.child_id),
            NotificationKind::Homework,
            "Homework Mode finished",
            "The study session ended and the normal schedule is active again.",
            "success",
        );
        crate::services::screen_time::bump_config(db);
    }

    // 2. Break reminders for active sessions.
    let active: Vec<HomeworkSession> = {
        let conn = db.conn();
        let mut stmt = conn.prepare("SELECT * FROM homework_sessions WHERE ended_at IS NULL")?;
        let rows = stmt.query_map([], HomeworkSession::from_row)?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for s in active {
        let Some(next_break) = s.next_break_at.as_deref().and_then(parse_utc) else {
            continue;
        };
        let now_dt = parse_utc(now_utc).unwrap_or_else(chrono::Utc::now);
        if now_dt >= next_break {
            let _ = notifications::notify(
                db,
                Some(s.child_id),
                NotificationKind::Homework,
                "Time for a short break",
                "Stand up, stretch and rest your eyes. Homework Mode continues after the break.",
                "info",
            )?;
            // Next break: interval from the profile, or none.
            let interval = {
                let conn = db.conn();
                database::family::get_homework_profile(&conn, s.profile_id)?
                    .map(|p| p.break_interval_minutes)
                    .unwrap_or(0)
            };
            let mut next: Option<String> = None;
            if interval > 0 {
                let candidate = next_break + Duration::minutes(interval);
                let ends = parse_utc(&s.ends_at).unwrap_or(candidate);
                if candidate < ends {
                    next = Some(utc_to_string(candidate));
                }
            }
            let conn = db.conn();
            database::family::update_next_break(&conn, s.id, next.as_deref())?;
        }
    }
    Ok(())
}
