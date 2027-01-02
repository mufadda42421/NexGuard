use rusqlite::Row;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppCategory {
    Education,
    Entertainment,
    Games,
    Social,
    Productivity,
    Creativity,
    Communication,
    Utilities,
    Unknown,
}

impl AppCategory {
    pub const ALL: [AppCategory; 9] = [
        AppCategory::Education,
        AppCategory::Entertainment,
        AppCategory::Games,
        AppCategory::Social,
        AppCategory::Productivity,
        AppCategory::Creativity,
        AppCategory::Communication,
        AppCategory::Utilities,
        AppCategory::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AppCategory::Education => "education",
            AppCategory::Entertainment => "entertainment",
            AppCategory::Games => "games",
            AppCategory::Social => "social",
            AppCategory::Productivity => "productivity",
            AppCategory::Creativity => "creativity",
            AppCategory::Communication => "communication",
            AppCategory::Utilities => "utilities",
            AppCategory::Unknown => "unknown",
        }
    }

    pub fn parse(s: &str) -> Option<AppCategory> {
        match s.trim().to_lowercase().as_str() {
            "education" => Some(AppCategory::Education),
            "entertainment" => Some(AppCategory::Entertainment),
            "games" => Some(AppCategory::Games),
            "social" => Some(AppCategory::Social),
            "productivity" => Some(AppCategory::Productivity),
            "creativity" => Some(AppCategory::Creativity),
            "communication" => Some(AppCategory::Communication),
            "utilities" => Some(AppCategory::Utilities),
            "unknown" => Some(AppCategory::Unknown),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AppCategory::Education => "Education",
            AppCategory::Entertainment => "Entertainment",
            AppCategory::Games => "Games",
            AppCategory::Social => "Social",
            AppCategory::Productivity => "Productivity",
            AppCategory::Creativity => "Creativity",
            AppCategory::Communication => "Communication",
            AppCategory::Utilities => "Utilities",
            AppCategory::Unknown => "Unknown",
        }
    }
}

/// An application discovered on the device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    pub id: i64,
    pub name: String,
    /// Full executable path when known.
    pub exe_path: String,
    /// Lower-case executable file name, e.g. `chrome.exe`. Primary key for
    /// process matching.
    pub exe_name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub category: AppCategory,
    /// Path to the executable or shortcut icon, when Windows reports one.
    pub icon_path: Option<String>,
    /// True when Windows marks the app as a system component. System apps can
    /// never be terminated by the enforcement loop.
    pub is_system: bool,
    pub first_seen_at: String,
    pub last_seen_at: String,
}

impl Application {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let cat: String = row.get("category")?;
        Ok(Application {
            id: row.get("id")?,
            name: row.get("name")?,
            exe_path: row.get("exe_path")?,
            exe_name: row.get("exe_name")?,
            publisher: row.get("publisher")?,
            version: row.get("version")?,
            category: AppCategory::parse(&cat).unwrap_or(AppCategory::Unknown),
            icon_path: row.get("icon_path")?,
            is_system: row.get("is_system")?,
            first_seen_at: row.get("first_seen_at")?,
            last_seen_at: row.get("last_seen_at")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppRuleKind {
    Allow,
    Block,
}

impl AppRuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AppRuleKind::Allow => "allow",
            AppRuleKind::Block => "block",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "allow" => Some(AppRuleKind::Allow),
            "block" => Some(AppRuleKind::Block),
            _ => None,
        }
    }
}

/// Per-child rule for one application. `allow` rules can carry an individual
/// daily limit or a time window; `block` rules deny the app, unless a
/// temporary parent approval (`temporary_until`) is still valid.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationRule {
    pub id: i64,
    pub child_id: i64,
    pub app_id: i64,
    pub kind: AppRuleKind,
    pub daily_limit_minutes: Option<i64>,
    /// Optional access window `HH:MM-HH:MM` (local time).
    pub allowed_window: Option<String>,
    /// Parent-approved temporary access for a blocked app.
    pub temporary_until: Option<String>,
    pub updated_at: String,
    // Joined from `applications` for convenience.
    #[serde(default)]
    pub app_name: String,
    #[serde(default)]
    pub exe_name: String,
    pub category: AppCategory,
}

impl ApplicationRule {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        let category: Option<String> = row.get("category").ok();
        Ok(ApplicationRule {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            app_id: row.get("app_id")?,
            kind: AppRuleKind::parse(&kind).unwrap_or(AppRuleKind::Block),
            daily_limit_minutes: row.get("daily_limit_minutes")?,
            allowed_window: row.get("allowed_window")?,
            temporary_until: row.get("temporary_until")?,
            updated_at: row.get("updated_at")?,
            app_name: row.get("app_name").unwrap_or_default(),
            exe_name: row.get("exe_name").unwrap_or_default(),
            category: category
                .and_then(|c| AppCategory::parse(&c))
                .unwrap_or(AppCategory::Unknown),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebsiteRuleKind {
    Block,
    Allow,
}

impl WebsiteRuleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            WebsiteRuleKind::Block => "block",
            WebsiteRuleKind::Allow => "allow",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "block" => Some(WebsiteRuleKind::Block),
            "allow" => Some(WebsiteRuleKind::Allow),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebsiteRule {
    pub id: i64,
    pub child_id: i64,
    /// Domain pattern such as `example.com` or `games.example.org`.
    pub pattern: String,
    pub kind: WebsiteRuleKind,
    /// Optional category label used for reporting.
    pub category: Option<String>,
    pub temporary_until: Option<String>,
    pub note: Option<String>,
    pub created_at: String,
}

impl WebsiteRule {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        Ok(WebsiteRule {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            pattern: row.get("pattern")?,
            kind: WebsiteRuleKind::parse(&kind).unwrap_or(WebsiteRuleKind::Block),
            category: row.get("category")?,
            temporary_until: row.get("temporary_until")?,
            note: row.get("note")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LimitKind {
    Daily,
    Weekly,
    Weekday,
    Weekend,
    Category,
}

impl LimitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LimitKind::Daily => "daily",
            LimitKind::Weekly => "weekly",
            LimitKind::Weekday => "weekday",
            LimitKind::Weekend => "weekend",
            LimitKind::Category => "category",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "daily" => Some(LimitKind::Daily),
            "weekly" => Some(LimitKind::Weekly),
            "weekday" => Some(LimitKind::Weekday),
            "weekend" => Some(LimitKind::Weekend),
            "category" => Some(LimitKind::Category),
            _ => None,
        }
    }
}

/// One row of the ScreenTimeLimits table. `minutes == 0` means "no limit".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenTimeLimit {
    pub id: i64,
    pub child_id: i64,
    pub kind: LimitKind,
    /// Set for `Category` limits.
    pub category: Option<String>,
    pub minutes: i64,
    pub updated_at: String,
}

impl ScreenTimeLimit {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        Ok(ScreenTimeLimit {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            kind: LimitKind::parse(&kind).unwrap_or(LimitKind::Daily),
            category: row.get("category")?,
            minutes: row.get("minutes")?,
            updated_at: row.get("updated_at")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScheduleKind {
    /// Access is allowed only inside the window.
    Allow,
    /// Access is blocked inside the window (e.g. school hours).
    Block,
    /// Homework Mode starts automatically inside the window.
    Homework,
}

impl ScheduleKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ScheduleKind::Allow => "allow",
            ScheduleKind::Block => "block",
            ScheduleKind::Homework => "homework",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "allow" => Some(ScheduleKind::Allow),
            "block" => Some(ScheduleKind::Block),
            "homework" => Some(ScheduleKind::Homework),
            _ => None,
        }
    }
}

/// A weekly recurring window in local time. `days_mask` uses bit 0 = Monday.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub id: i64,
    pub child_id: i64,
    pub name: String,
    pub kind: ScheduleKind,
    pub days_mask: i64,
    /// Minutes since midnight.
    pub start_min: i64,
    pub end_min: i64,
    pub enabled: bool,
    /// Optional Homework profile used when `kind == Homework`.
    pub homework_profile_id: Option<i64>,
    pub created_at: String,
}

impl Schedule {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        Ok(Schedule {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            name: row.get("name")?,
            kind: ScheduleKind::parse(&kind).unwrap_or(ScheduleKind::Allow),
            days_mask: row.get("days_mask")?,
            start_min: row.get("start_min")?,
            end_min: row.get("end_min")?,
            enabled: row.get("enabled")?,
            homework_profile_id: row.get("homework_profile_id")?,
            created_at: row.get("created_at")?,
        })
    }

    pub fn is_active_on(&self, weekday: usize) -> bool {
        self.days_mask & (1 << weekday) != 0
    }

    /// True when local `minute_of_day` is in the window (handles overnight windows).
    pub fn contains_minute(&self, minute_of_day: i64) -> bool {
        if self.start_min == self.end_min {
            return false;
        }
        if self.start_min < self.end_min {
            minute_of_day >= self.start_min && minute_of_day < self.end_min
        } else {
            minute_of_day >= self.start_min || minute_of_day < self.end_min
        }
    }
}
