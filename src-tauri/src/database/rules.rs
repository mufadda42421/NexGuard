use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{AppError, AppResult};
use crate::models::{
    now_utc_string, AppCategory, AppRuleKind, Application, ApplicationRule, LimitKind, Schedule,
    ScheduleKind, ScreenTimeLimit, WebsiteRule, WebsiteRuleKind,
};

// ---------------------------------------------------------------------------
// Applications
// ---------------------------------------------------------------------------

/// Insert or refresh an application discovered on the device. Existing rows
/// keep their category (a parent's manual category wins over auto-detection)
/// unless `overwrite_category` is true.
pub fn upsert_application(
    conn: &Connection,
    name: &str,
    exe_path: &str,
    exe_name: &str,
    publisher: Option<&str>,
    version: Option<&str>,
    category: AppCategory,
    icon_path: Option<&str>,
    is_system: bool,
    overwrite_category: bool,
) -> AppResult<i64> {
    let now = now_utc_string();
    conn.execute(
        "INSERT INTO applications (name, exe_path, exe_name, publisher, version, category, icon_path, is_system, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
         ON CONFLICT(exe_name) DO UPDATE SET
            name = CASE WHEN excluded.name <> '' THEN excluded.name ELSE applications.name END,
            exe_path = CASE WHEN excluded.exe_path <> '' THEN excluded.exe_path ELSE applications.exe_path END,
            publisher = COALESCE(excluded.publisher, applications.publisher),
            version = COALESCE(excluded.version, applications.version),
            icon_path = COALESCE(excluded.icon_path, applications.icon_path),
            is_system = excluded.is_system,
            category = CASE WHEN ?10 = 1 THEN excluded.category ELSE applications.category END,
            last_seen_at = excluded.last_seen_at",
        params![
            name,
            exe_path,
            exe_name.to_lowercase(),
            publisher,
            version,
            category.as_str(),
            icon_path,
            is_system,
            now,
            overwrite_category
        ],
    )?;
    let id: i64 = conn.query_row(
        "SELECT id FROM applications WHERE exe_name = ?1",
        params![exe_name.to_lowercase()],
        |r| r.get(0),
    )?;
    Ok(id)
}

pub fn list_applications(conn: &Connection) -> AppResult<Vec<Application>> {
    let mut stmt = conn.prepare("SELECT * FROM applications ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], Application::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn get_application(conn: &Connection, id: i64) -> AppResult<Option<Application>> {
    Ok(conn
        .query_row("SELECT * FROM applications WHERE id = ?1", params![id], Application::from_row)
        .optional()?)
}

pub fn find_application_by_exe(conn: &Connection, exe_name: &str) -> AppResult<Option<Application>> {
    Ok(conn
        .query_row(
            "SELECT * FROM applications WHERE exe_name = ?1",
            params![exe_name.to_lowercase()],
            Application::from_row,
        )
        .optional()?)
}

pub fn set_application_category(conn: &Connection, id: i64, category: AppCategory) -> AppResult<()> {
    conn.execute(
        "UPDATE applications SET category = ?1 WHERE id = ?2",
        params![category.as_str(), id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Application rules
// ---------------------------------------------------------------------------

const APP_RULE_SELECT: &str = "SELECT r.*, a.name AS app_name, a.exe_name AS exe_name, a.category AS category
    FROM application_rules r JOIN applications a ON a.id = r.app_id";

pub fn upsert_app_rule(
    conn: &Connection,
    child_id: i64,
    app_id: i64,
    kind: AppRuleKind,
    daily_limit_minutes: Option<i64>,
    allowed_window: Option<&str>,
) -> AppResult<ApplicationRule> {
    conn.execute(
        "INSERT INTO application_rules (child_id, app_id, kind, daily_limit_minutes, allowed_window, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(child_id, app_id) DO UPDATE SET
            kind = excluded.kind,
            daily_limit_minutes = excluded.daily_limit_minutes,
            allowed_window = excluded.allowed_window,
            updated_at = excluded.updated_at",
        params![
            child_id,
            app_id,
            kind.as_str(),
            daily_limit_minutes,
            allowed_window,
            now_utc_string()
        ],
    )?;
    app_rule_by_app(conn, child_id, app_id)?.ok_or_else(|| AppError::Internal("app rule upsert failed".into()))
}

pub fn app_rule_by_app(conn: &Connection, child_id: i64, app_id: i64) -> AppResult<Option<ApplicationRule>> {
    Ok(conn
        .query_row(
            &format!("{APP_RULE_SELECT} WHERE r.child_id = ?1 AND r.app_id = ?2"),
            params![child_id, app_id],
            ApplicationRule::from_row,
        )
        .optional()?)
}

pub fn list_app_rules(conn: &Connection, child_id: i64) -> AppResult<Vec<ApplicationRule>> {
    let mut stmt = conn.prepare(&format!("{APP_RULE_SELECT} WHERE r.child_id = ?1 ORDER BY a.name COLLATE NOCASE"))?;
    let rows = stmt.query_map(params![child_id], ApplicationRule::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn delete_app_rule(conn: &Connection, child_id: i64, app_id: i64) -> AppResult<()> {
    conn.execute(
        "DELETE FROM application_rules WHERE child_id = ?1 AND app_id = ?2",
        params![child_id, app_id],
    )?;
    Ok(())
}

/// Parent-approved temporary access for a blocked app.
pub fn set_app_temporary_access(
    conn: &Connection,
    child_id: i64,
    app_id: i64,
    until_utc: Option<&str>,
) -> AppResult<()> {
    conn.execute(
        "UPDATE application_rules SET temporary_until = ?1, updated_at = ?2 WHERE child_id = ?3 AND app_id = ?4",
        params![until_utc, now_utc_string(), child_id, app_id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Website rules
// ---------------------------------------------------------------------------

pub fn upsert_website_rule(
    conn: &Connection,
    child_id: i64,
    pattern: &str,
    kind: WebsiteRuleKind,
    category: Option<&str>,
    note: Option<&str>,
) -> AppResult<WebsiteRule> {
    conn.execute(
        "INSERT INTO website_rules (child_id, pattern, kind, category, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(child_id, pattern) DO UPDATE SET
            kind = excluded.kind,
            category = excluded.category,
            note = excluded.note",
        params![child_id, pattern, kind.as_str(), category, note, now_utc_string()],
    )?;
    website_rule_by_pattern(conn, child_id, pattern)?
        .ok_or_else(|| AppError::Internal("website rule upsert failed".into()))
}

pub fn website_rule_by_pattern(conn: &Connection, child_id: i64, pattern: &str) -> AppResult<Option<WebsiteRule>> {
    Ok(conn
        .query_row(
            "SELECT * FROM website_rules WHERE child_id = ?1 AND pattern = ?2",
            params![child_id, pattern],
            WebsiteRule::from_row,
        )
        .optional()?)
}

pub fn list_website_rules(conn: &Connection, child_id: i64) -> AppResult<Vec<WebsiteRule>> {
    let mut stmt = conn.prepare("SELECT * FROM website_rules WHERE child_id = ?1 ORDER BY pattern")?;
    let rows = stmt.query_map(params![child_id], WebsiteRule::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn delete_website_rule(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM website_rules WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn set_website_temporary_exception(conn: &Connection, id: i64, until_utc: Option<&str>) -> AppResult<()> {
    conn.execute(
        "UPDATE website_rules SET temporary_until = ?1 WHERE id = ?2",
        params![until_utc, id],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Screen-time limits
// ---------------------------------------------------------------------------

pub fn set_limit(
    conn: &Connection,
    child_id: i64,
    kind: LimitKind,
    category: Option<&str>,
    minutes: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO screen_time_limits (child_id, kind, category, minutes, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(child_id, kind, category) DO UPDATE SET minutes = excluded.minutes, updated_at = excluded.updated_at",
        params![child_id, kind.as_str(), category.unwrap_or(""), minutes, now_utc_string()],
    )?;
    Ok(())
}

pub fn list_limits(conn: &Connection, child_id: i64) -> AppResult<Vec<ScreenTimeLimit>> {
    let mut stmt = conn.prepare("SELECT * FROM screen_time_limits WHERE child_id = ?1 ORDER BY kind")?;
    let rows = stmt.query_map(params![child_id], ScreenTimeLimit::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn delete_limit(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM screen_time_limits WHERE id = ?1", params![id])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Schedules
// ---------------------------------------------------------------------------

pub fn create_schedule(
    conn: &Connection,
    child_id: i64,
    name: &str,
    kind: ScheduleKind,
    days_mask: i64,
    start_min: i64,
    end_min: i64,
    enabled: bool,
    homework_profile_id: Option<i64>,
) -> AppResult<Schedule> {
    conn.execute(
        "INSERT INTO schedules (child_id, name, kind, days_mask, start_min, end_min, enabled, homework_profile_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            child_id,
            name,
            kind.as_str(),
            days_mask,
            start_min,
            end_min,
            enabled,
            homework_profile_id,
            now_utc_string()
        ],
    )?;
    get_schedule(conn, conn.last_insert_rowid())?.ok_or_else(|| AppError::Internal("schedule insert failed".into()))
}

pub fn get_schedule(conn: &Connection, id: i64) -> AppResult<Option<Schedule>> {
    Ok(conn
        .query_row("SELECT * FROM schedules WHERE id = ?1", params![id], Schedule::from_row)
        .optional()?)
}

pub fn list_schedules(conn: &Connection, child_id: i64) -> AppResult<Vec<Schedule>> {
    let mut stmt = conn.prepare("SELECT * FROM schedules WHERE child_id = ?1 ORDER BY start_min")?;
    let rows = stmt.query_map(params![child_id], Schedule::from_row)?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

pub fn update_schedule(conn: &Connection, s: &Schedule) -> AppResult<()> {
    conn.execute(
        "UPDATE schedules SET name=?1, kind=?2, days_mask=?3, start_min=?4, end_min=?5, enabled=?6, homework_profile_id=?7
         WHERE id=?8 AND child_id=?9",
        params![
            s.name,
            s.kind.as_str(),
            s.days_mask,
            s.start_min,
            s.end_min,
            s.enabled,
            s.homework_profile_id,
            s.id,
            s.child_id
        ],
    )?;
    Ok(())
}

pub fn delete_schedule(conn: &Connection, id: i64) -> AppResult<()> {
    conn.execute("DELETE FROM schedules WHERE id = ?1", params![id])?;
    Ok(())
}
