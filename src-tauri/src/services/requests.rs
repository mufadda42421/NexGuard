//! Child requests (extra time, emergency time, unblock requests, homework
//! pause) and the parent approval flow that turns an approval into a real
//! grant the policy engine understands.

use chrono::{Duration, NaiveDateTime};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    local_to_utc_string, now_local_naive, parse_utc, utc_to_string, NotificationKind,
    PermissionRequest, RequestKind, RequestStatus, Role, Session,
};
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::{audit, notifications};

fn end_of_local_day_utc(now: NaiveDateTime) -> String {
    let tomorrow = (now.date() + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap_or(now);
    local_to_utc_string(tomorrow)
}

/// Child creates a request from the child interface.
pub fn create_request(
    db: &Database,
    session: &Session,
    kind: RequestKind,
    message: Option<&str>,
    amount_minutes: Option<i64>,
    target: Option<&str>,
) -> AppResult<PermissionRequest> {
    rbac::require(session.role, Permission::CreateRequest)?;
    let child_id = session
        .child_profile_id
        .ok_or_else(|| AppError::Forbidden("child session has no child profile".into()))?;

    let child = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?
    };
    let message = message.map(|m| validation::sanitize_text(m, 300)).filter(|m| !m.is_empty());

    // One pending request per kind keeps the parent's inbox manageable.
    {
        let conn = db.conn();
        let pending = database::requests::list_requests(&conn, Some(child_id), Some(RequestStatus::Pending), 50)?;
        if pending.iter().any(|r| r.kind == kind && (kind != RequestKind::ExtraTime || r.created_at > utc_to_string(chrono::Utc::now() - Duration::minutes(1)))) {
            return Err(AppError::Validation(
                "a request of this type is already waiting for a parent".into(),
            ));
        }
    }

    let (amount, target) = match kind {
        RequestKind::ExtraTime => {
            let amount = amount_minutes.unwrap_or(15);
            if !(5..=120).contains(&amount) {
                return Err(AppError::Validation("extra time must be 5-120 minutes".into()));
            }
            if amount > child.time_bank_minutes {
                return Err(AppError::Validation(format!(
                    "not enough minutes in your Time Bank ({} minutes available)",
                    child.time_bank_minutes
                )));
            }
            (amount, None)
        }
        RequestKind::EmergencyTime => {
            let amount = {
                let conn = db.conn();
                database::notifications::get_setting(&conn, "emergency_minutes")?
                    .and_then(|v| v.parse::<i64>().ok())
                    .unwrap_or(10)
            };
            (amount, None)
        }
        RequestKind::UnblockApp => {
            let t = validation::validate_exe_name(target.unwrap_or(""))?;
            let amount = amount_minutes.unwrap_or(30);
            if !(5..=240).contains(&amount) {
                return Err(AppError::Validation("access time must be 5-240 minutes".into()));
            }
            let conn = db.conn();
            let app = database::rules::find_application_by_exe(&conn, &t)?;
            let Some(app) = app else {
                return Err(AppError::Validation("this app is not known to NexGuard".into()));
            };
            let rule = database::rules::app_rule_by_app(&conn, child_id, app.id)?;
            if !matches!(rule.map(|r| r.kind), Some(crate::models::AppRuleKind::Block)) {
                return Err(AppError::Validation("this app is not blocked".into()));
            }
            (amount, Some(t))
        }
        RequestKind::UnblockWebsite => {
            let d = validation::normalize_domain(target.unwrap_or(""))?;
            let amount = amount_minutes.unwrap_or(30);
            if !(5..=240).contains(&amount) {
                return Err(AppError::Validation("access time must be 5-240 minutes".into()));
            }
            (amount, Some(d))
        }
        RequestKind::HomeworkPause => (0, None),
    };

    let request = {
        let conn = db.conn();
        database::requests::create_request(
            &conn,
            child_id,
            kind,
            message.as_deref(),
            amount,
            target.as_deref(),
        )?
    };
    audit::record(
        db,
        &format!("child:{}", child.name),
        "request.create",
        &format!("{:?} amount={} target={:?}", kind, amount, target),
    );
    let (title, body) = match kind {
        RequestKind::ExtraTime => (
            format!("{} asked for {} more minutes", child.name, amount),
            "Approve to take the minutes from the App Time Bank.".to_string(),
        ),
        RequestKind::EmergencyTime => (
            format!("{} sent an emergency time request", child.name),
            format!("Approving grants {amount} minutes right away."),
        ),
        RequestKind::UnblockApp => (
            format!("{} asked to use {}", child.name, target.clone().unwrap_or_default()),
            format!("Approve to allow the app for {amount} minutes."),
        ),
        RequestKind::UnblockWebsite => (
            format!("{} asked to open {}", child.name, target.clone().unwrap_or_default()),
            format!("Approve to allow the website for {amount} minutes."),
        ),
        RequestKind::HomeworkPause => (
            format!("{} asked to pause Homework Mode", child.name),
            "Approve to end the current study session.".to_string(),
        ),
    };
    let _ = notifications::notify(db, Some(child_id), NotificationKind::Request, &title, &body, "info");
    Ok(request)
}

pub fn list_requests(
    db: &Database,
    role: Role,
    child_id: Option<i64>,
    status: Option<RequestStatus>,
    limit: i64,
) -> AppResult<Vec<PermissionRequest>> {
    match role {
        Role::Parent => rbac::require(role, Permission::ViewReports)?,
        Role::Child => rbac::require(role, Permission::ViewOwnStatus)?,
        Role::Service => return Err(AppError::Forbidden("service cannot list requests".into())),
    }
    let conn = db.conn();
    database::requests::list_requests(&conn, child_id, status, limit.clamp(1, 200))
}

/// Parent approves a pending request. Returns the updated request.
pub fn approve(
    db: &Database,
    role: Role,
    parent_user_id: i64,
    request_id: i64,
    now_local: NaiveDateTime,
) -> AppResult<PermissionRequest> {
    rbac::require(role, Permission::ApproveRequests)?;
    let request = {
        let conn = db.conn();
        database::requests::get_request(&conn, request_id)?
            .ok_or_else(|| database::not_found("request", request_id))?
    };
    if request.status != RequestStatus::Pending {
        return Err(AppError::Validation("this request was already handled".into()));
    }
    let child = {
        let conn = db.conn();
        database::family::require_child(&conn, request.child_id)?
    };
    let now_utc_dt = parse_utc(&local_to_utc_string(now_local)).unwrap_or_else(chrono::Utc::now);
    let mut expires_at: Option<String> = None;

    match request.kind {
        RequestKind::ExtraTime => {
            if child.time_bank_minutes < request.amount_minutes {
                return Err(AppError::Validation(
                    "the Time Bank has not enough minutes for this request".into(),
                ));
            }
            {
                let conn = db.conn();
                database::family::adjust_time_bank(&conn, child.id, -request.amount_minutes)?;
            }
            expires_at = Some(end_of_local_day_utc(now_local));
        }
        RequestKind::EmergencyTime => {
            expires_at = Some(end_of_local_day_utc(now_local));
        }
        RequestKind::UnblockApp => {
            let until = utc_to_string(now_utc_dt + Duration::minutes(request.amount_minutes));
            {
                let conn = db.conn();
                let exe = request.target.clone().unwrap_or_default();
                let app = database::rules::find_application_by_exe(&conn, &exe)?
                    .ok_or_else(|| AppError::Validation("app not found".into()))?;
                let rule = database::rules::app_rule_by_app(&conn, child.id, app.id)?;
                if !matches!(rule.map(|r| r.kind), Some(crate::models::AppRuleKind::Block)) {
                    return Err(AppError::Validation("app is no longer blocked".into()));
                }
                database::rules::set_app_temporary_access(&conn, child.id, app.id, Some(&until))?;
            }
            expires_at = Some(until);
        }
        RequestKind::UnblockWebsite => {
            let until = utc_to_string(now_utc_dt + Duration::minutes(request.amount_minutes));
            {
                let conn = db.conn();
                let domain = request.target.clone().unwrap_or_default();
                for r in database::rules::list_website_rules(&conn, child.id)? {
                    if r.kind == crate::models::WebsiteRuleKind::Block
                        && crate::services::policy::domain_matches(&r.pattern, &domain)
                    {
                        database::rules::set_website_temporary_exception(&conn, r.id, Some(&until))?;
                    }
                }
            }
            expires_at = Some(until);
        }
        RequestKind::HomeworkPause => {
            let conn = db.conn();
            if let Some(s) = database::family::active_homework_session(&conn, child.id)? {
                database::family::end_homework_session(
                    &conn,
                    s.id,
                    &crate::models::now_utc_string(),
                    "parent_approved_pause",
                )?;
            }
        }
    }

    let updated = {
        let conn = db.conn();
        database::requests::decide_request(
            &conn,
            request_id,
            RequestStatus::Approved,
            parent_user_id,
            expires_at.as_deref(),
        )?
    };
    audit::record(
        db,
        role.as_str(),
        "request.approve",
        &format!(
            "request #{} child #{} {:?} amount={}",
            request_id, child.id, request.kind, request.amount_minutes
        ),
    );
    let body = match request.kind {
        RequestKind::ExtraTime | RequestKind::EmergencyTime => {
            format!("{} more minutes were added to today.", request.amount_minutes)
        }
        RequestKind::UnblockApp | RequestKind::UnblockWebsite => {
            format!("Access was allowed for {} minutes.", request.amount_minutes)
        }
        RequestKind::HomeworkPause => "Homework Mode was paused.".to_string(),
    };
    let _ = notifications::notify(
        db,
        Some(child.id),
        NotificationKind::System,
        "Request approved",
        &body,
        "success",
    );
    crate::services::screen_time::bump_config(db);
    Ok(updated)
}

pub fn deny(db: &Database, role: Role, parent_user_id: i64, request_id: i64) -> AppResult<PermissionRequest> {
    rbac::require(role, Permission::ApproveRequests)?;
    let request = {
        let conn = db.conn();
        database::requests::get_request(&conn, request_id)?
            .ok_or_else(|| database::not_found("request", request_id))?
    };
    if request.status != RequestStatus::Pending {
        return Err(AppError::Validation("this request was already handled".into()));
    }
    let updated = {
        let conn = db.conn();
        database::requests::decide_request(&conn, request_id, RequestStatus::Denied, parent_user_id, None)?
    };
    audit::record(
        db,
        role.as_str(),
        "request.deny",
        &format!("request #{} child #{}", request_id, request.child_id),
    );
    let _ = notifications::notify(
        db,
        Some(request.child_id),
        NotificationKind::System,
        "Request declined",
        "A parent declined this request.",
        "warning",
    );
    Ok(updated)
}

/// Expire stale pending requests (older than 24 h). Called on app start.
pub fn expire_stale(db: &Database) -> AppResult<usize> {
    let cutoff = utc_to_string(chrono::Utc::now() - Duration::hours(24));
    let conn = db.conn();
    database::requests::expire_old_pending(&conn, &cutoff)
}

/// Spend minutes from the Time Bank directly (parent action).
pub fn adjust_time_bank(db: &Database, role: Role, child_id: i64, delta: i64) -> AppResult<i64> {
    rbac::require(role, Permission::EditRules)?;
    let bank = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        database::family::adjust_time_bank(&conn, child_id, delta)?
    };
    audit::record(
        db,
        role.as_str(),
        "time_bank.adjust",
        &format!("child #{child_id} delta={delta}m → {bank}m"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(bank)
}

pub fn now_local() -> NaiveDateTime {
    now_local_naive()
}
