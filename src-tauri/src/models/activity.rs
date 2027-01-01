use rusqlite::Row;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    /// Measured foreground application usage (duration > 0).
    App,
    /// Measured website usage (duration > 0).
    Website,
    /// A blocked launch attempt (duration 0).
    BlockedApp,
    /// A blocked website request (duration 0).
    BlockedWebsite,
    /// System events such as service start/stop or USB insertion.
    System,
}

impl ActivityKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ActivityKind::App => "app",
            ActivityKind::Website => "website",
            ActivityKind::BlockedApp => "blocked_app",
            ActivityKind::BlockedWebsite => "blocked_website",
            ActivityKind::System => "system",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "app" => Some(ActivityKind::App),
            "website" => Some(ActivityKind::Website),
            "blocked_app" => Some(ActivityKind::BlockedApp),
            "blocked_website" => Some(ActivityKind::BlockedWebsite),
            "system" => Some(ActivityKind::System),
            _ => None,
        }
    }
}

/// One measured activity slice. The service writes usage in short chunks
/// (default 30 s), so summing `duration_secs` is the source of truth for all
/// screen-time accounting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityRecord {
    pub id: i64,
    pub child_id: i64,
    pub device_id: Option<i64>,
    pub kind: ActivityKind,
    pub app_name: Option<String>,
    pub exe_path: Option<String>,
    pub category: Option<String>,
    pub domain: Option<String>,
    pub detail: Option<String>,
    pub duration_secs: i64,
    pub blocked: bool,
    pub occurred_at: String,
}

impl ActivityRecord {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        Ok(ActivityRecord {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            device_id: row.get("device_id")?,
            kind: ActivityKind::parse(&kind).unwrap_or(ActivityKind::System),
            app_name: row.get("app_name")?,
            exe_path: row.get("exe_path")?,
            category: row.get("category")?,
            domain: row.get("domain")?,
            detail: row.get("detail")?,
            duration_secs: row.get("duration_secs")?,
            blocked: row.get("blocked")?,
            occurred_at: row.get("occurred_at")?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyPoint {
    /// Local date `YYYY-MM-DD`.
    pub date: String,
    pub minutes: i64,
    pub blocked: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppUsage {
    pub app_name: String,
    pub exe_name: String,
    pub category: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryUsage {
    pub category: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourPoint {
    /// Local hour 0..23.
    pub hour: i64,
    pub minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockedAttempt {
    pub occurred_at: String,
    pub app_name: Option<String>,
    pub domain: Option<String>,
    pub detail: Option<String>,
}

/// Aggregated report for one child (or the whole family when `child_id` is None).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityReport {
    pub child_id: Option<i64>,
    pub days: i64,
    pub total_minutes: i64,
    pub previous_total_minutes: i64,
    pub today_minutes: i64,
    pub avg_daily_minutes: i64,
    pub educational_minutes: i64,
    pub game_minutes: i64,
    pub entertainment_minutes: i64,
    pub blocked_app_attempts: i64,
    pub blocked_web_attempts: i64,
    pub by_app: Vec<AppUsage>,
    pub by_category: Vec<CategoryUsage>,
    pub daily: Vec<DailyPoint>,
    pub by_hour: Vec<HourPoint>,
    pub recent_blocked: Vec<BlockedAttempt>,
    pub top_websites: Vec<WebsiteUsage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebsiteUsage {
    pub domain: String,
    pub minutes: i64,
    pub blocked_attempts: i64,
}

/// Lightweight per-child status used by dashboards and the child interface.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChildStatus {
    pub child: super::family::ChildProfile,
    pub remaining_today_minutes: i64,
    pub used_today_minutes: i64,
    pub daily_limit_minutes: i64,
    pub remaining_week_minutes: i64,
    pub used_week_minutes: i64,
    pub weekly_limit_minutes: i64,
    pub extra_minutes_granted: i64,
    pub in_bedtime: bool,
    pub wind_down_active: bool,
    pub homework: Option<super::family::HomeworkSession>,
    pub blocked_apps: Vec<String>,
    pub allowed_apps: Vec<String>,
    pub scheduled_restrictions: Vec<super::rules::Schedule>,
    pub protection_active: bool,
    pub pending_requests: i64,
    pub warning: Option<String>,
}
