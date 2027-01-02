//! Screen-time service: rule management and status computation.

use chrono::NaiveDateTime;

use crate::database::{self, Database};
use crate::error::AppResult;
use crate::models::{
    now_local_naive, ChildStatus, ChildProfile, LimitKind, Role, ScreenTimeLimit,
};
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::audit;
use crate::services::policy::PolicyData;

/// Update the child's daily and weekly allowance.
pub fn set_daily_weekly(
    db: &Database,
    role: Role,
    child_id: i64,
    daily_minutes: i64,
    weekly_minutes: i64,
) -> AppResult<ChildProfile> {
    rbac::require(role, Permission::EditRules)?;
    let daily = validation::validate_minutes(daily_minutes, 24 * 60, "daily limit")?;
    let weekly = validation::validate_minutes(weekly_minutes, 7 * 24 * 60, "weekly limit")?;
    let child = {
        let conn = db.conn();
        let mut child = database::family::require_child(&conn, child_id)?;
        child.daily_limit_minutes = daily;
        child.weekly_limit_minutes = weekly;
        database::family::update_child(&conn, &child)?;
        database::rules::set_limit(&conn, child_id, LimitKind::Daily, None, daily)?;
        database::rules::set_limit(&conn, child_id, LimitKind::Weekly, None, weekly)?;
        child
    };
    audit::record(
        db,
        role.as_str(),
        "limits.daily_weekly",
        &format!("child #{} daily={}m weekly={}m", child_id, daily, weekly),
    );
    bump_config(db);
    Ok(child)
}

/// Set a weekday, weekend or category limit. `0` removes the limit.
pub fn set_limit(
    db: &Database,
    role: Role,
    child_id: i64,
    kind: LimitKind,
    category: Option<&str>,
    minutes: i64,
) -> AppResult<ScreenTimeLimit> {
    rbac::require(role, Permission::EditRules)?;
    if kind == LimitKind::Daily || kind == LimitKind::Weekly {
        return Err(crate::error::AppError::Validation(
            "use set_daily_weekly for daily and weekly limits".into(),
        ));
    }
    let minutes = validation::validate_minutes(minutes, 24 * 60, "limit")?;
    let category = match kind {
        LimitKind::Category => {
            let c = category.unwrap_or("").trim().to_lowercase();
            if crate::models::AppCategory::parse(&c).is_none() {
                return Err(crate::error::AppError::Validation(
                    "category limit needs a valid app category".into(),
                ));
            }
            Some(c)
        }
        _ => None,
    };
    let limit = {
        let conn = db.conn();
        database::rules::set_limit(&conn, child_id, kind, category.as_deref(), minutes)?;
        database::rules::list_limits(&conn, child_id)?
            .into_iter()
            .find(|l| l.kind == kind && l.category.as_deref().unwrap_or("") == category.as_deref().unwrap_or(""))
    };
    audit::record(
        db,
        role.as_str(),
        "limits.set",
        &format!("child #{} {} {}={}m", child_id, kind.as_str(), category.as_deref().unwrap_or("*"), minutes),
    );
    bump_config(db);
    limit.ok_or_else(|| crate::error::AppError::Internal("limit row missing after write".into()))
}

pub fn delete_limit(db: &Database, role: Role, id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::rules::delete_limit(&conn, id)?;
    }
    audit::record(db, role.as_str(), "limits.delete", &format!("limit #{id}"));
    bump_config(db);
    Ok(())
}

pub fn list_limits(db: &Database, role: Role, child_id: i64) -> AppResult<Vec<ScreenTimeLimit>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::rules::list_limits(&conn, child_id)
}

/// Set the bedtime window and wind-down duration for a child.
pub fn set_bedtime(
    db: &Database,
    role: Role,
    child_id: i64,
    bedtime_start: Option<&str>,
    bedtime_end: Option<&str>,
    wind_down_minutes: i64,
) -> AppResult<ChildProfile> {
    rbac::require(role, Permission::EditRules)?;
    let wind_down = validation::validate_minutes(wind_down_minutes, 180, "wind-down")?;
    let (start, end) = match (bedtime_start, bedtime_end) {
        (Some(s), Some(e)) => (
            Some(validation::validate_hhmm(s, "bedtime start")?),
            Some(validation::validate_hhmm(e, "bedtime end")?),
        ),
        (None, None) => (None, None),
        _ => {
            return Err(crate::error::AppError::Validation(
                "set both bedtime start and end, or clear both".into(),
            ))
        }
    };
    if let (Some(s), Some(e)) = (&start, &end) {
        if s == e {
            return Err(crate::error::AppError::Validation(
                "bedtime start and end must differ".into(),
            ));
        }
    }
    let child = {
        let conn = db.conn();
        let mut child = database::family::require_child(&conn, child_id)?;
        child.bedtime_start = start.clone();
        child.bedtime_end = end.clone();
        child.wind_down_minutes = wind_down;
        database::family::update_child(&conn, &child)?;
        child
    };
    audit::record(
        db,
        role.as_str(),
        "limits.bedtime",
        &format!(
            "child #{} bedtime={:?}-{:?} wind_down={}m",
            child_id, start, end, wind_down
        ),
    );
    bump_config(db);
    Ok(child)
}

/// Mark the policy as changed so the service reloads it. Stored as a
/// millisecond timestamp in the settings table.
pub fn bump_config(db: &Database) {
    let rev = chrono::Utc::now().timestamp_millis().to_string();
    let conn = db.conn();
    let _ = database::notifications::set_setting(&conn, crate::services::CONFIG_REV_KEY, &rev);
}

/// Current config revision (0 when unset).
pub fn config_rev(db: &Database) -> i64 {
    let conn = db.conn();
    database::notifications::get_setting(&conn, crate::services::CONFIG_REV_KEY)
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// Full status used by the child interface and family dashboard.
pub fn child_status(db: &Database, child: &ChildProfile, now: NaiveDateTime) -> AppResult<ChildStatus> {
    let data = PolicyData::load(db, child, now)?;

    let extra = data.extra_minutes;
    let cap = data.daily_cap_minutes();
    let used_min = data.usage.today_secs / 60;
    let remaining_today = if cap <= 0 { -1 } else { (cap - used_min).max(0) };
    let weekly_cap = data.weekly_cap_minutes();
    let used_week = data.usage.week_secs / 60;
    let remaining_week = if weekly_cap <= 0 { -1 } else { (weekly_cap - used_week).max(0) };

    let mut blocked_apps = Vec::new();
    let mut allowed_apps = Vec::new();
    for r in &data.app_rules {
        match r.kind {
            crate::models::AppRuleKind::Block => blocked_apps.push(r.app_name.clone()),
            crate::models::AppRuleKind::Allow => allowed_apps.push(r.app_name.clone()),
        }
    }
    let scheduled_restrictions: Vec<_> = data
        .schedules
        .iter()
        .filter(|s| s.enabled && s.kind != crate::models::ScheduleKind::Allow)
        .cloned()
        .collect();

    let restriction = data.time_restriction();
    let warning = match &restriction {
        Some(d) => Some(d.reason.clone()),
        None => match data.remaining_today_secs() {
            Some(secs) if secs > 0 && secs <= 10 * 60 => Some(format!(
                "Only {} minutes of screen time left today",
                (secs + 59) / 60
            )),
            _ => None,
        },
    };

    // Drop the database guard before calling helpers that lock it again.
    let (homework, pending_requests) = {
        let conn = db.conn();
        (
            database::family::active_homework_session(&conn, child.id)?,
            database::requests::count_pending(&conn, child.id)?,
        )
    };
    let protection_active = crate::services::devices::protection_active(db);

    Ok(ChildStatus {
        child: child.clone(),
        remaining_today_minutes: remaining_today,
        used_today_minutes: used_min,
        daily_limit_minutes: cap,
        remaining_week_minutes: remaining_week,
        used_week_minutes: used_week,
        weekly_limit_minutes: weekly_cap,
        extra_minutes_granted: extra,
        in_bedtime: data.is_bedtime(),
        wind_down_active: data.is_wind_down(),
        homework,
        blocked_apps,
        allowed_apps,
        scheduled_restrictions,
        protection_active,
        pending_requests,
        warning,
    })
}

pub fn now_local() -> NaiveDateTime {
    now_local_naive()
}
