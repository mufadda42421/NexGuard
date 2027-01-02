use rusqlite::Row;
use serde::{Deserialize, Serialize};

/// A managed child profile. One child can be bound to one or more devices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChildProfile {
    pub id: i64,
    /// Owning parent account.
    pub parent_user_id: i64,
    pub name: String,
    pub birth_year: Option<i64>,
    pub avatar: String,
    /// Daily screen-time allowance in minutes (0 = no daily cap).
    pub daily_limit_minutes: i64,
    /// Weekly allowance in minutes (0 = no weekly cap).
    pub weekly_limit_minutes: i64,
    /// Bedtime window start/end as `HH:MM`. Overnight windows wrap midnight.
    pub bedtime_start: Option<String>,
    pub bedtime_end: Option<String>,
    /// Minutes before bedtime during which entertainment is restricted.
    pub wind_down_minutes: i64,
    /// App Time Bank: minutes a parent has banked for this child.
    pub time_bank_minutes: i64,
    pub is_active: bool,
    /// Device this child is currently signed in on (child interface).
    pub device_id: Option<i64>,
    pub created_at: String,
}

impl ChildProfile {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(ChildProfile {
            id: row.get("id")?,
            parent_user_id: row.get("parent_user_id")?,
            name: row.get("name")?,
            birth_year: row.get("birth_year")?,
            avatar: row.get("avatar")?,
            daily_limit_minutes: row.get("daily_limit_minutes")?,
            weekly_limit_minutes: row.get("weekly_limit_minutes")?,
            bedtime_start: row.get("bedtime_start")?,
            bedtime_end: row.get("bedtime_end")?,
            wind_down_minutes: row.get("wind_down_minutes")?,
            time_bank_minutes: row.get("time_bank_minutes")?,
            is_active: row.get("is_active")?,
            device_id: row.get("device_id")?,
            created_at: row.get("created_at")?,
        })
    }
}

/// Reusable configuration for Homework Mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeworkProfile {
    pub id: i64,
    pub child_id: i64,
    pub name: String,
    pub duration_minutes: i64,
    pub break_interval_minutes: i64,
    /// Comma separated `AppCategory` values that stay allowed.
    pub allowed_categories: String,
    /// Comma separated executable names that are force-blocked.
    pub blocked_apps: String,
    /// Comma separated domains allowed during homework. When `block_other_websites`
    /// is true, every other domain is blocked.
    pub allowed_websites: String,
    pub block_other_websites: bool,
    pub created_at: String,
}

impl HomeworkProfile {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(HomeworkProfile {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            name: row.get("name")?,
            duration_minutes: row.get("duration_minutes")?,
            break_interval_minutes: row.get("break_interval_minutes")?,
            allowed_categories: row.get("allowed_categories")?,
            blocked_apps: row.get("blocked_apps")?,
            allowed_websites: row.get("allowed_websites")?,
            block_other_websites: row.get("block_other_websites")?,
            created_at: row.get("created_at")?,
        })
    }

    pub fn allowed_category_list(&self) -> Vec<String> {
        split_csv(&self.allowed_categories)
    }

    pub fn allowed_website_list(&self) -> Vec<String> {
        split_csv(&self.allowed_websites)
    }

    pub fn blocked_app_list(&self) -> Vec<String> {
        split_csv(&self.blocked_apps)
    }
}

/// An active Homework Mode session. One open session per child at a time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeworkSession {
    pub id: i64,
    pub child_id: i64,
    pub profile_id: i64,
    pub started_at: String,
    pub ends_at: String,
    /// Next break reminder (UTC).
    pub next_break_at: Option<String>,
    pub ended_at: Option<String>,
    pub ended_reason: Option<String>,
}

impl HomeworkSession {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(HomeworkSession {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            profile_id: row.get("profile_id")?,
            started_at: row.get("started_at")?,
            ends_at: row.get("ends_at")?,
            next_break_at: row.get("next_break_at")?,
            ended_at: row.get("ended_at")?,
            ended_reason: row.get("ended_reason")?,
        })
    }
}

pub fn split_csv(s: &str) -> Vec<String> {
    s.split(',')
        .map(|p| p.trim().to_lowercase())
        .filter(|p| !p.is_empty())
        .collect()
}
