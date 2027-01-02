//! Tauri command surface. Thin wrappers: authenticate the session, check the
//! role, then call the matching service function. All real work (and all
//! Windows enforcement) lives in `services` / `windows`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app::AppState;
use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    now_local_naive, AppCategory, AppRuleKind, ChildProfile, ChildStatus, PermissionRequest,
    RequestKind, RequestStatus, Role, ScheduleKind, Schedule, Session, WebsiteRuleKind,
};
use crate::security::rbac::{self, Permission};
use crate::services::{
    apps, audit, auth, devices, family, homework, notifications, reports, requests, screen_time,
    tamper, web,
};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn session(db: &Database, token: &str) -> AppResult<Session> {
    auth::authenticate(db, token)
}

fn parent(db: &Database, token: &str, permission: Permission) -> AppResult<Session> {
    auth::authorize(db, token, permission)
}

fn role(s: &Session) -> Role {
    s.role
}

// ---------------------------------------------------------------------------
// Platform / auth
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PlatformInfo {
    pub platform: String,
    pub enforcement_available: bool,
    pub app_version: String,
    pub data_dir: String,
    pub elevated: bool,
}

#[tauri::command]
pub fn get_platform(state: State<'_, AppState>) -> PlatformInfo {
    PlatformInfo {
        platform: crate::windows::platform_name().to_string(),
        enforcement_available: crate::windows::enforcement_available(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        data_dir: state.db.data_dir.to_string_lossy().to_string(),
        elevated: crate::windows::process::is_elevated(),
    }
}

#[tauri::command]
pub fn needs_setup(state: State<'_, AppState>) -> AppResult<bool> {
    auth::needs_setup(&state.db)
}

// Password hashing is slow on purpose (Argon2id). These commands are async so
// the work runs on a worker thread and the window stays responsive.
#[tauri::command]
pub async fn setup_parent(
    state: State<'_, AppState>,
    username: String,
    display_name: String,
    password: String,
) -> AppResult<auth::AuthResult> {
    auth::setup_parent(&state.db, &username, &display_name, &password)
}

#[tauri::command]
pub async fn login(state: State<'_, AppState>, username: String, password: String) -> AppResult<auth::AuthResult> {
    auth::login(&state.db, &username, &password)
}

#[tauri::command]
pub fn logout(state: State<'_, AppState>, token: String) -> AppResult<()> {
    auth::logout(&state.db, &token)
}

#[derive(Serialize)]
pub struct SessionInfo {
    pub role: Role,
    pub user_id: i64,
    pub display_name: String,
    pub child_profile_id: Option<i64>,
    pub expires_at: String,
}

#[tauri::command]
pub fn authenticate(state: State<'_, AppState>, token: String) -> AppResult<SessionInfo> {
    let s = session(&state.db, &token)?;
    let display_name = if s.role == Role::Child {
        s.child_profile_id
            .and_then(|id| database::family::get_child(&state.db.conn(), id).ok().flatten())
            .map(|c| c.name)
            .unwrap_or_else(|| "Child".into())
    } else {
        database::users::find_user_by_id(&state.db.conn(), s.user_id)?
            .map(|u| u.display_name)
            .unwrap_or_else(|| "Parent".into())
    };
    Ok(SessionInfo {
        role: s.role,
        user_id: s.user_id,
        display_name,
        child_profile_id: s.child_profile_id,
        expires_at: s.expires_at,
    })
}

#[tauri::command]
pub async fn change_password(
    state: State<'_, AppState>,
    token: String,
    current_password: String,
    new_password: String,
) -> AppResult<()> {
    auth::change_password(&state.db, &token, &current_password, &new_password)
}

#[tauri::command]
pub async fn start_child_session(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    parent_password: String,
) -> AppResult<auth::AuthResult> {
    auth::start_child_session(&state.db, &token, child_id, &parent_password)
}

#[tauri::command]
pub async fn parent_lock(
    state: State<'_, AppState>,
    token: String,
    parent_password: String,
) -> AppResult<auth::AuthResult> {
    auth::parent_lock(&state.db, &token, &parent_password)
}

// ---------------------------------------------------------------------------
// Family / children
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn family_summary(state: State<'_, AppState>, token: String) -> AppResult<reports::FamilySummary> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    reports::family_summary(&state.db, role(&s), now_local_naive())
}

#[tauri::command]
pub fn list_children(state: State<'_, AppState>, token: String) -> AppResult<Vec<ChildStatus>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    family::list_children_with_status(&state.db, role(&s), now_local_naive())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewChild {
    pub name: String,
    pub birth_year: Option<i64>,
    pub avatar: Option<String>,
    pub daily_limit_minutes: i64,
    pub weekly_limit_minutes: i64,
    pub bedtime_start: Option<String>,
    pub bedtime_end: Option<String>,
    pub wind_down_minutes: Option<i64>,
}

#[tauri::command]
pub fn create_child(state: State<'_, AppState>, token: String, input: NewChild) -> AppResult<ChildProfile> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    family::create_child(
        &state.db,
        role(&s),
        &input.name,
        input.birth_year,
        input.avatar.as_deref().unwrap_or("shield"),
        input.daily_limit_minutes,
        input.weekly_limit_minutes,
        input.bedtime_start.as_deref(),
        input.bedtime_end.as_deref(),
        input.wind_down_minutes.unwrap_or(30),
    )
}

#[tauri::command]
pub fn update_child(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    name: String,
    birth_year: Option<i64>,
    avatar: String,
) -> AppResult<ChildProfile> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    family::update_child(&state.db, role(&s), child_id, &name, birth_year, &avatar)
}

#[tauri::command]
pub fn delete_child(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    family::delete_child(&state.db, role(&s), child_id)
}

#[tauri::command]
pub fn assign_child_to_device(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    device_id: Option<i64>,
) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    family::assign_child_to_device(&state.db, role(&s), child_id, device_id)
}

// ---------------------------------------------------------------------------
// Screen time
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn set_daily_weekly(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    daily_limit_minutes: i64,
    weekly_limit_minutes: i64,
) -> AppResult<ChildProfile> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    screen_time::set_daily_weekly(&state.db, role(&s), child_id, daily_limit_minutes, weekly_limit_minutes)
}

#[tauri::command]
pub fn set_limit(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    kind: String,
    category: Option<String>,
    minutes: i64,
) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let kind = crate::models::LimitKind::parse(&kind)
        .ok_or_else(|| AppError::Validation("kind must be weekday, weekend or category".into()))?;
    screen_time::set_limit(&state.db, role(&s), child_id, kind, category.as_deref(), minutes)?;
    Ok(())
}

#[tauri::command]
pub fn list_limits(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<Vec<crate::models::ScreenTimeLimit>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    screen_time::list_limits(&state.db, role(&s), child_id)
}

#[tauri::command]
pub fn delete_limit(state: State<'_, AppState>, token: String, id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    screen_time::delete_limit(&state.db, role(&s), id)
}

#[tauri::command]
pub fn set_bedtime(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    bedtime_start: Option<String>,
    bedtime_end: Option<String>,
    wind_down_minutes: i64,
) -> AppResult<ChildProfile> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    screen_time::set_bedtime(
        &state.db,
        role(&s),
        child_id,
        bedtime_start.as_deref(),
        bedtime_end.as_deref(),
        wind_down_minutes,
    )
}

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_apps(state: State<'_, AppState>, token: String) -> AppResult<Vec<crate::models::Application>> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    apps::list_applications(&state.db, role(&s))
}

#[tauri::command]
pub fn refresh_apps(state: State<'_, AppState>, token: String) -> AppResult<usize> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    apps::refresh_applications(&state.db, role(&s))
}

#[tauri::command]
pub fn set_app_category(state: State<'_, AppState>, token: String, app_id: i64, category: String) -> AppResult<crate::models::Application> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let cat = AppCategory::parse(&category).ok_or_else(|| AppError::Validation("unknown category".into()))?;
    apps::set_category(&state.db, role(&s), app_id, cat)
}

#[tauri::command]
pub fn set_app_rule(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    app_id: i64,
    kind: String,
    daily_limit_minutes: Option<i64>,
    allowed_window: Option<String>,
) -> AppResult<crate::models::ApplicationRule> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let kind = AppRuleKind::parse(&kind).ok_or_else(|| AppError::Validation("kind must be allow or block".into()))?;
    apps::set_app_rule(&state.db, role(&s), child_id, app_id, kind, daily_limit_minutes, allowed_window.as_deref())
}

#[tauri::command]
pub fn remove_app_rule(state: State<'_, AppState>, token: String, child_id: i64, app_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    apps::remove_app_rule(&state.db, role(&s), child_id, app_id)
}

#[tauri::command]
pub fn list_app_rules(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<Vec<crate::models::ApplicationRule>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    apps::list_app_rules(&state.db, role(&s), child_id)
}

#[tauri::command]
pub fn grant_app_access(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    app_id: i64,
    minutes: i64,
) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    apps::grant_temporary_access(&state.db, role(&s), child_id, app_id, minutes)
}

#[tauri::command]
pub fn revoke_app_access(state: State<'_, AppState>, token: String, child_id: i64, app_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    apps::revoke_temporary_access(&state.db, role(&s), child_id, app_id)
}

// ---------------------------------------------------------------------------
// Websites
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_website_rules(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<Vec<crate::models::WebsiteRule>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    web::list_rules(&state.db, role(&s), child_id)
}

#[tauri::command]
pub fn set_website_rule(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    pattern: String,
    kind: String,
    category: Option<String>,
    note: Option<String>,
) -> AppResult<crate::models::WebsiteRule> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let kind = WebsiteRuleKind::parse(&kind).ok_or_else(|| AppError::Validation("kind must be allow or block".into()))?;
    web::set_rule(&state.db, role(&s), child_id, &pattern, kind, category.as_deref(), note.as_deref())
}

#[tauri::command]
pub fn delete_website_rule(state: State<'_, AppState>, token: String, id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    web::delete_rule(&state.db, role(&s), id)
}

#[tauri::command]
pub fn set_website_exception(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    domain: String,
    minutes: i64,
) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    web::grant_exception(&state.db, role(&s), child_id, &domain, minutes, false)
}

#[derive(Serialize)]
pub struct WebSettings {
    pub website_filter_enabled: bool,
    pub safe_search_enabled: bool,
    pub filters: HashMap<String, bool>,
    pub blocked_domain_count: usize,
}

#[tauri::command]
pub fn get_web_settings(state: State<'_, AppState>, token: String) -> AppResult<WebSettings> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    rbac::require(role(&s), Permission::EditRules)?;
    let (enabled, safe_search) = {
        let conn = state.db.conn();
        (
            database::notifications::get_bool_setting(&conn, "website_filter_enabled", true)?,
            database::notifications::get_bool_setting(&conn, "safe_search_enabled", true)?,
        )
    };
    let mut filters = HashMap::new();
    for cat in web::FILTER_CATEGORIES {
        filters.insert(cat.to_string(), web::category_filter_enabled(&state.db, cat)?);
    }
    let count = web::blocked_domains(&state.db)?.len();
    Ok(WebSettings {
        website_filter_enabled: enabled,
        safe_search_enabled: safe_search,
        filters,
        blocked_domain_count: count,
    })
}

#[tauri::command]
pub fn set_web_switches(
    state: State<'_, AppState>,
    token: String,
    website_filter_enabled: Option<bool>,
    safe_search_enabled: Option<bool>,
) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    web::set_global_switches(&state.db, role(&s), website_filter_enabled, safe_search_enabled)
}

#[tauri::command]
pub fn set_category_filter(state: State<'_, AppState>, token: String, category: String, enabled: bool) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    web::set_category_filter(&state.db, role(&s), &category, enabled)
}

#[tauri::command]
pub fn sync_website_filter(state: State<'_, AppState>, token: String) -> AppResult<usize> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let count = web::sync_hosts(&state.db)?;
    audit::record(&state.db, role(&s).as_str(), "web.sync", &format!("{count} entries applied"));
    Ok(count)
}

// ---------------------------------------------------------------------------
// Schedules
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_schedules(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<Vec<Schedule>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    family::list_schedules(&state.db, role(&s), child_id)
}

#[tauri::command]
pub fn create_schedule(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    name: String,
    kind: String,
    days_mask: i64,
    start: String,
    end: String,
    homework_profile_id: Option<i64>,
) -> AppResult<Schedule> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    let kind = ScheduleKind::parse(&kind).ok_or_else(|| AppError::Validation("kind must be allow, block or homework".into()))?;
    family::create_schedule(&state.db, role(&s), child_id, &name, kind, days_mask, &start, &end, homework_profile_id)
}

#[tauri::command]
pub fn update_schedule(
    state: State<'_, AppState>,
    token: String,
    schedule_id: i64,
    name: String,
    days_mask: i64,
    start: String,
    end: String,
    enabled: bool,
) -> AppResult<Schedule> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    family::update_schedule(&state.db, role(&s), schedule_id, &name, days_mask, &start, &end, enabled)
}

#[tauri::command]
pub fn delete_schedule(state: State<'_, AppState>, token: String, schedule_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    family::delete_schedule(&state.db, role(&s), schedule_id)
}

// ---------------------------------------------------------------------------
// Homework Mode
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_homework_profiles(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<Vec<crate::models::HomeworkProfile>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    homework::list_profiles(&state.db, role(&s), child_id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeworkProfileInput {
    pub name: String,
    pub duration_minutes: i64,
    pub break_interval_minutes: i64,
    pub allowed_categories: String,
    pub blocked_apps: String,
    pub allowed_websites: String,
    pub block_other_websites: bool,
}

#[tauri::command]
pub fn create_homework_profile(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    input: HomeworkProfileInput,
) -> AppResult<crate::models::HomeworkProfile> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    homework::create_profile(
        &state.db,
        role(&s),
        child_id,
        &input.name,
        input.duration_minutes,
        input.break_interval_minutes,
        &input.allowed_categories,
        &input.blocked_apps,
        &input.allowed_websites,
        input.block_other_websites,
    )
}

#[tauri::command]
pub fn update_homework_profile(
    state: State<'_, AppState>,
    token: String,
    profile_id: i64,
    input: HomeworkProfileInput,
) -> AppResult<crate::models::HomeworkProfile> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    homework::update_profile(
        &state.db,
        role(&s),
        profile_id,
        &input.name,
        input.duration_minutes,
        input.break_interval_minutes,
        &input.allowed_categories,
        &input.blocked_apps,
        &input.allowed_websites,
        input.block_other_websites,
    )
}

#[tauri::command]
pub fn delete_homework_profile(state: State<'_, AppState>, token: String, profile_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    homework::delete_profile(&state.db, role(&s), profile_id)
}

#[tauri::command]
pub fn start_homework(
    state: State<'_, AppState>,
    token: String,
    child_id: i64,
    profile_id: Option<i64>,
    duration_minutes: Option<i64>,
) -> AppResult<crate::models::HomeworkSession> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    homework::start_session(&state.db, role(&s), child_id, profile_id, duration_minutes, now_local_naive())
}

#[tauri::command]
pub fn stop_homework(state: State<'_, AppState>, token: String, child_id: i64) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    homework::stop_session(&state.db, role(&s), child_id, "parent_stop")
}

// ---------------------------------------------------------------------------
// Reports
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn activity_report(
    state: State<'_, AppState>,
    token: String,
    child_id: Option<i64>,
    days: i64,
) -> AppResult<crate::models::ActivityReport> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    reports::activity_report(&state.db, role(&s), child_id, days, now_local_naive())
}

#[tauri::command]
pub fn recent_activity(
    state: State<'_, AppState>,
    token: String,
    child_id: Option<i64>,
    limit: i64,
) -> AppResult<Vec<crate::models::ActivityRecord>> {
    let s = parent(&state.db, &token, Permission::ViewReports)?;
    reports::recent_activity(&state.db, role(&s), child_id, limit)
}

// ---------------------------------------------------------------------------
// Requests / time bank / notifications
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_requests(
    state: State<'_, AppState>,
    token: String,
    child_id: Option<i64>,
    status: Option<String>,
) -> AppResult<Vec<PermissionRequest>> {
    let s = session(&state.db, &token)?;
    let child_filter = if s.role == Role::Child {
        s.child_profile_id
    } else {
        child_id
    };
    let st = status.as_deref().and_then(RequestStatus::parse);
    requests::list_requests(&state.db, s.role, child_filter, st, 100)
}

#[tauri::command]
pub fn approve_request(state: State<'_, AppState>, token: String, request_id: i64) -> AppResult<PermissionRequest> {
    let s = parent(&state.db, &token, Permission::ApproveRequests)?;
    requests::approve(&state.db, role(&s), s.user_id, request_id, now_local_naive())
}

#[tauri::command]
pub fn deny_request(state: State<'_, AppState>, token: String, request_id: i64) -> AppResult<PermissionRequest> {
    let s = parent(&state.db, &token, Permission::ApproveRequests)?;
    requests::deny(&state.db, role(&s), s.user_id, request_id)
}

#[tauri::command]
pub fn adjust_time_bank(state: State<'_, AppState>, token: String, child_id: i64, delta: i64) -> AppResult<i64> {
    let s = parent(&state.db, &token, Permission::EditRules)?;
    requests::adjust_time_bank(&state.db, role(&s), child_id, delta)
}

#[tauri::command]
pub fn list_notifications(
    state: State<'_, AppState>,
    token: String,
    limit: Option<i64>,
    unread_only: Option<bool>,
) -> AppResult<Vec<crate::models::Notification>> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    notifications::list(&state.db, role(&s), limit.unwrap_or(60), unread_only.unwrap_or(false))
}

#[tauri::command]
pub fn mark_notification_read(state: State<'_, AppState>, token: String, id: i64) -> AppResult<()> {
    parent(&state.db, &token, Permission::ManageFamily)?;
    notifications::mark_read(&state.db, id)
}

#[tauri::command]
pub fn mark_all_notifications_read(state: State<'_, AppState>, token: String) -> AppResult<()> {
    parent(&state.db, &token, Permission::ManageFamily)?;
    notifications::mark_all_read(&state.db)
}

#[tauri::command]
pub fn unread_count(state: State<'_, AppState>, token: String) -> AppResult<i64> {
    session(&state.db, &token)?;
    notifications::unread_count(&state.db)
}

// ---------------------------------------------------------------------------
// Devices / service / security
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_devices(state: State<'_, AppState>, token: String) -> AppResult<Vec<crate::models::Device>> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    rbac::require(role(&s), Permission::ManageFamily)?;
    devices::list_devices(&state.db)
}

#[tauri::command]
pub fn rename_device(state: State<'_, AppState>, token: String, id: i64, name: String) -> AppResult<crate::models::Device> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    devices::rename_device(&state.db, role(&s), id, &name)
}

#[tauri::command]
pub fn set_device_protection(state: State<'_, AppState>, token: String, id: i64, enabled: bool) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    devices::set_protection(&state.db, role(&s), id, enabled)
}

#[tauri::command]
pub fn pairing_key(state: State<'_, AppState>, token: String) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    devices::pairing_key(&state.db, role(&s))
}

#[tauri::command]
pub fn get_service_health(state: State<'_, AppState>, token: String) -> AppResult<tamper::ServiceHealth> {
    let s = parent(&state.db, &token, Permission::ManageFamily)?;
    tamper::check_and_notify(&state.db, role(&s))
}

fn require_admin() -> AppResult<()> {
    if crate::windows::enforcement_available() && !crate::windows::process::is_elevated() {
        return Err(AppError::Forbidden(
            "this action needs administrator rights. Restart NexGuard as administrator.".into(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn install_service(state: State<'_, AppState>, token: String) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::ControlService)?;
    require_admin()?;
    let path = crate::windows::service_ctl::service_binary_path()
        .ok_or_else(|| AppError::Windows("nexguard-service.exe was not found next to the app".into()))?;
    crate::windows::service_ctl::install(&path)?;
    let acl = tamper::harden_data_dir(&state.db.data_dir).unwrap_or_else(|e| format!("ACL hardening skipped: {e}"));
    audit::record(&state.db, role(&s).as_str(), "service.install", &format!("{path}; {acl}"));
    Ok(format!("Service installed and started from {path}. {acl}"))
}

#[tauri::command]
pub fn start_service(state: State<'_, AppState>, token: String) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ControlService)?;
    require_admin()?;
    crate::windows::service_ctl::start()?;
    audit::record(&state.db, role(&s).as_str(), "service.start", "Service start requested");
    Ok(())
}

#[tauri::command]
pub fn stop_service(state: State<'_, AppState>, token: String, parent_password: String) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ControlService)?;
    require_admin()?;
    // Stopping protection is a sensitive action: confirm the parent password.
    auth::change_password(&state.db, &token, &parent_password, &parent_password)?;
    crate::windows::service_ctl::stop()?;
    audit::record(&state.db, role(&s).as_str(), "service.stop", "Service stop requested");
    Ok(())
}

#[tauri::command]
pub fn uninstall_service(state: State<'_, AppState>, token: String) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::ControlService)?;
    require_admin()?;
    crate::windows::service_ctl::uninstall()?;
    let _ = web::sync_hosts(&state.db);
    let _ = crate::windows::hosts::clear();
    let _ = crate::windows::firewall::clear(&state.db.data_dir);
    tamper::clear_heartbeat(&state.db.data_dir);
    audit::record(&state.db, role(&s).as_str(), "service.uninstall", "Service removed; hosts and firewall rules cleared");
    Ok("Protection service removed. Website filter and firewall rules were cleared.".into())
}

#[tauri::command]
pub fn harden_data_dir(state: State<'_, AppState>, token: String) -> AppResult<String> {
    let s = parent(&state.db, &token, Permission::ControlService)?;
    require_admin()?;
    let msg = tamper::harden_data_dir(&state.db.data_dir)?;
    audit::record(&state.db, role(&s).as_str(), "security.acl", &msg);
    Ok(msg)
}

#[tauri::command]
pub fn list_audit(state: State<'_, AppState>, token: String, limit: Option<i64>) -> AppResult<Vec<crate::models::AuditEntry>> {
    let s = parent(&state.db, &token, Permission::ChangeSettings)?;
    audit::list(&state.db, role(&s), limit.unwrap_or(100))
}

#[tauri::command]
pub fn list_settings(state: State<'_, AppState>, token: String) -> AppResult<Vec<(String, String)>> {
    let s = parent(&state.db, &token, Permission::ChangeSettings)?;
    family::list_settings(&state.db, role(&s))
}

#[tauri::command]
pub fn update_setting(state: State<'_, AppState>, token: String, key: String, value: String) -> AppResult<()> {
    let s = parent(&state.db, &token, Permission::ChangeSettings)?;
    family::update_setting(&state.db, role(&s), &key, &value)
}

// ---------------------------------------------------------------------------
// Child interface
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn child_home(state: State<'_, AppState>, token: String) -> AppResult<family::ChildHome> {
    let s = session(&state.db, &token)?;
    family::child_home(&state.db, &s, now_local_naive())
}

#[tauri::command]
pub fn create_request(
    state: State<'_, AppState>,
    token: String,
    kind: String,
    message: Option<String>,
    amount_minutes: Option<i64>,
    target: Option<String>,
) -> AppResult<PermissionRequest> {
    let s = session(&state.db, &token)?;
    let kind = RequestKind::parse(&kind).ok_or_else(|| AppError::Validation("unknown request type".into()))?;
    requests::create_request(&state.db, &s, kind, message.as_deref(), amount_minutes, target.as_deref())
}
