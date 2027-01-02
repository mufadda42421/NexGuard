//! The policy engine. Pure decision logic with no Windows calls and no I/O
//! beyond loading the rule set: given a child, the current time and the
//! measured usage, it answers "may this app / website run right now?".
//!
//! The Windows service, the desktop app, the child interface and the remote
//! API all use this same engine, so every surface gives the same answer.

use std::collections::HashMap;

use chrono::{NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::database::{self, Database};
use crate::error::AppResult;
use crate::models::{
    local_to_utc_string, parse_hhmm, parse_utc, weekday_index, ActivityKind, AppCategory,
    ApplicationRule, ChildProfile, HomeworkProfile, LimitKind, Schedule, ScheduleKind,
    ScreenTimeLimit, WebsiteRule, WebsiteRuleKind,
};

/// Allowed-by-default decision result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub allowed: bool,
    pub code: String,
    pub reason: String,
    pub category: Option<String>,
    pub remaining_secs: Option<i64>,
}

impl Decision {
    pub fn allow(code: &str, reason: &str) -> Self {
        Decision {
            allowed: true,
            code: code.into(),
            reason: reason.into(),
            category: None,
            remaining_secs: None,
        }
    }
    pub fn deny(code: &str, reason: &str) -> Self {
        Decision {
            allowed: false,
            code: code.into(),
            reason: reason.into(),
            category: None,
            remaining_secs: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageSnapshot {
    /// Measured foreground-app usage today (seconds).
    pub today_secs: i64,
    /// Measured foreground-app usage this week, Monday 00:00 local (seconds).
    pub week_secs: i64,
    /// Seconds per executable name today.
    pub per_app_secs: HashMap<String, i64>,
    /// Seconds per category today.
    pub per_category_secs: HashMap<String, i64>,
}

/// Owned snapshot of everything the engine needs.
#[derive(Debug, Clone)]
pub struct PolicyData {
    pub child: ChildProfile,
    pub limits: Vec<ScreenTimeLimit>,
    pub schedules: Vec<Schedule>,
    pub app_rules: Vec<ApplicationRule>,
    pub website_rules: Vec<WebsiteRule>,
    /// Homework profile active right now, if any.
    pub homework: Option<HomeworkProfile>,
    pub usage: UsageSnapshot,
    /// Extra minutes granted today (approved requests).
    pub extra_minutes: i64,
    /// Local wall-clock time used for all schedule decisions.
    pub now: NaiveDateTime,
}

impl PolicyData {
    /// Load rules and usage for a child at local time `now` and evaluate
    /// against the live database state.
    pub fn load(db: &Database, child: &ChildProfile, now: NaiveDateTime) -> AppResult<Self> {
        let conn = db.conn();
        let limits = database::rules::list_limits(&conn, child.id)?;
        let schedules = database::rules::list_schedules(&conn, child.id)?;
        let app_rules = database::rules::list_app_rules(&conn, child.id)?;
        let website_rules = database::rules::list_website_rules(&conn, child.id)?;

        // Active homework session → overlay profile.
        let mut homework = None;
        if let Some(session) = database::family::active_homework_session(&conn, child.id)? {
            let active = parse_utc(&session.ends_at)
                .map(|end| parse_utc(&local_to_utc_string(now)).map(|n| n < end).unwrap_or(false))
                .unwrap_or(false);
            if active {
                if let Some(p) = database::family::get_homework_profile(&conn, session.profile_id)? {
                    homework = Some(p);
                }
            }
        }

        // Usage for today and this week.
        let (today_start, today_end) = local_day_bounds_utc(now);
        let week_start = local_week_start_utc(now);
        let today_rows = database::activity::list_usage(&conn, Some(child.id), &today_start, &today_end)?;
        let mut usage = UsageSnapshot {
            today_secs: 0,
            week_secs: 0,
            per_app_secs: HashMap::new(),
            per_category_secs: HashMap::new(),
        };
        for row in &today_rows {
            if row.kind != ActivityKind::App {
                continue;
            }
            usage.today_secs += row.duration_secs;
            if let Some(exe) = &row.exe_name {
                *usage.per_app_secs.entry(exe.to_lowercase()).or_insert(0) += row.duration_secs;
            }
            if let Some(cat) = &row.category {
                *usage.per_category_secs.entry(cat.to_lowercase()).or_insert(0) += row.duration_secs;
            }
        }
        usage.week_secs = database::activity::sum_usage(
            &conn,
            child.id,
            &week_start,
            &today_end,
            ActivityKind::App,
        )?;
        let extra_minutes =
            database::requests::granted_minutes(&conn, child.id, &today_start, &today_end)?;

        Ok(PolicyData {
            child: child.clone(),
            limits,
            schedules,
            app_rules,
            website_rules,
            homework,
            usage,
            extra_minutes,
            now,
        })
    }

    pub fn minute_of_day(&self) -> i64 {
        use chrono::Timelike;
        (self.now.hour() as i64) * 60 + (self.now.minute() as i64)
    }

    fn limit_minutes(&self, kind: LimitKind) -> Option<i64> {
        self.limits
            .iter()
            .find(|l| l.kind == kind)
            .map(|l| l.minutes)
            .filter(|m| *m > 0)
    }

    /// Effective daily allowance in minutes including today's grants.
    /// `0` means unlimited.
    pub fn daily_cap_minutes(&self) -> i64 {
        let weekend = weekday_index(self.now) >= 5;
        let day_specific = if weekend {
            self.limit_minutes(LimitKind::Weekend)
        } else {
            self.limit_minutes(LimitKind::Weekday)
        };
        let base = day_specific.unwrap_or(self.child.daily_limit_minutes);
        if base <= 0 {
            0
        } else {
            base + self.extra_minutes.max(0)
        }
    }

    /// Effective weekly allowance in minutes. `0` means unlimited.
    pub fn weekly_cap_minutes(&self) -> i64 {
        self.child.weekly_limit_minutes.max(0)
    }

    /// Seconds left today. `None` when there is no daily cap.
    pub fn remaining_today_secs(&self) -> Option<i64> {
        let cap = self.daily_cap_minutes();
        if cap <= 0 {
            None
        } else {
            Some(cap * 60 - self.usage.today_secs)
        }
    }

    pub fn is_bedtime(&self) -> bool {
        let (Some(start), Some(end)) = (self.child.bedtime_start.as_deref(), self.child.bedtime_end.as_deref())
        else {
            return false;
        };
        let (Some(s), Some(e)) = (parse_hhmm(start), parse_hhmm(end)) else {
            return false;
        };
        let m = self.minute_of_day();
        if s == e {
            return false;
        }
        if s < e {
            m >= s && m < e
        } else {
            m >= s || m < e
        }
    }

    /// True during the wind-down window before bedtime starts.
    pub fn is_wind_down(&self) -> bool {
        if self.child.wind_down_minutes <= 0 || self.is_bedtime() {
            return false;
        }
        let Some(start) = self.child.bedtime_start.as_deref().and_then(parse_hhmm) else {
            return false;
        };
        let until = (start - self.minute_of_day()).rem_euclid(24 * 60);
        until > 0 && until <= self.child.wind_down_minutes
    }

    fn weekday(&self) -> usize {
        weekday_index(self.now)
    }

    /// A `kind == Block` schedule that is active now.
    pub fn active_block_schedule(&self) -> Option<&Schedule> {
        let m = self.minute_of_day();
        self.schedules
            .iter()
            .find(|s| s.enabled && s.kind == ScheduleKind::Block && s.is_active_on(self.weekday()) && s.contains_minute(m))
    }

    /// `kind == Allow` schedules for today, if the parent defined any.
    fn allow_schedules_today(&self) -> Vec<&Schedule> {
        self.schedules
            .iter()
            .filter(|s| s.enabled && s.kind == ScheduleKind::Allow && s.is_active_on(self.weekday()))
            .collect()
    }

    pub fn active_homework_schedule(&self) -> Option<&Schedule> {
        let m = self.minute_of_day();
        self.schedules
            .iter()
            .find(|s| s.enabled && s.kind == ScheduleKind::Homework && s.is_active_on(self.weekday()) && s.contains_minute(m))
    }

    /// Reason the child may not use the computer right now, ignoring homework
    /// overlays. Order: bedtime, blocked schedule, outside allow schedule,
    /// daily cap, weekly cap.
    pub fn time_restriction(&self) -> Option<Decision> {
        if self.is_bedtime() {
            return Some(Decision::deny("bedtime", "Bedtime is active"));
        }
        if let Some(s) = self.active_block_schedule() {
            return Some(Decision::deny(
                "schedule_block",
                &format!("Schedule '{}' blocks computer use now", s.name),
            ));
        }
        let allow = self.allow_schedules_today();
        if !allow.is_empty() {
            let m = self.minute_of_day();
            if !allow.iter().any(|s| s.contains_minute(m)) {
                return Some(Decision::deny(
                    "schedule_allow",
                    "Outside the allowed screen-time hours",
                ));
            }
        }
        if let Some(remaining) = self.remaining_today_secs() {
            if remaining <= 0 {
                return Some(Decision::deny("daily_limit", "Daily screen time limit reached"));
            }
        }
        let weekly_cap = self.weekly_cap_minutes();
        if weekly_cap > 0 && self.usage.week_secs >= weekly_cap * 60 {
            return Some(Decision::deny("weekly_limit", "Weekly screen time limit reached"));
        }
        None
    }

    fn category_limit_minutes(&self, category: &str) -> Option<i64> {
        self.limits
            .iter()
            .find(|l| {
                l.kind == LimitKind::Category
                    && l.category
                        .as_deref()
                        .map(|c| c.eq_ignore_ascii_case(category))
                        .unwrap_or(false)
            })
            .map(|l| l.minutes)
            .filter(|m| *m > 0)
    }

    fn now_utc_string(&self) -> String {
        local_to_utc_string(self.now)
    }

    fn is_temporary_valid(&self, until: Option<&str>) -> bool {
        let Some(until) = until else { return false };
        let (Some(t), Some(n)) = (parse_utc(until), parse_utc(&self.now_utc_string())) else {
            return false;
        };
        t > n
    }

    /// Decide whether `exe_name` (category `category`) may run now.
    pub fn evaluate_app(&self, exe_name: &str, category: AppCategory) -> Decision {
        let exe = exe_name.trim().to_lowercase();
        let m = self.minute_of_day();

        // 1. Homework Mode overlay.
        if let Some(hw) = &self.homework {
            if hw.blocked_app_list().iter().any(|b| b == &exe) {
                return Decision::deny(
                    "homework_app_blocked",
                    "This app is blocked during Homework Mode",
                );
            }
            let allowed_cats = hw.allowed_category_list();
            if allowed_cats.iter().any(|c| c == category.as_str()) || category == AppCategory::Education {
                return Decision::allow("homework_allowed", "Allowed: educational app in Homework Mode");
            }
            return Decision::deny("homework_blocked", "Homework Mode blocks entertainment apps");
        }

        // 2. Explicit app rule.
        let rule = self
            .app_rules
            .iter()
            .find(|r| r.exe_name.eq_ignore_ascii_case(&exe));
        let display = rule.map(|r| r.app_name.clone()).unwrap_or_else(|| exe.clone());
        if let Some(r) = rule {
            match r.kind {
                crate::models::AppRuleKind::Block => {
                    if self.is_temporary_valid(r.temporary_until.as_deref()) {
                        return Decision::allow("temporary_access", "Temporary parent-approved access");
                    }
                    return Decision::deny("app_blocked", &format!("{display} is blocked by a parent"));
                }
                crate::models::AppRuleKind::Allow => {
                    if let Some(limit) = r.daily_limit_minutes.filter(|v| *v > 0) {
                        let used = self.usage.per_app_secs.get(&exe).copied().unwrap_or(0);
                        if used >= limit * 60 {
                            return Decision::deny(
                                "app_limit",
                                &format!("Daily limit for {display} reached"),
                            );
                        }
                    }
                    if let Some(w) = &r.allowed_window {
                        if !window_contains(w, m) {
                            return Decision::deny(
                                "app_window",
                                &format!("{display} is only allowed during {w}"),
                            );
                        }
                    }
                }
            }
        }

        // 3. Global screen time.
        if let Some(d) = self.time_restriction() {
            return d;
        }

        // 4. Category limit.
        if let Some(limit) = self.category_limit_minutes(category.as_str()) {
            let used = self
                .usage
                .per_category_secs
                .get(category.as_str())
                .copied()
                .unwrap_or(0);
            if used >= limit * 60 {
                return Decision::deny(
                    "category_limit",
                    &format!("Daily limit for {} apps reached", category.label()),
                );
            }
        }

        // 5. Bedtime wind-down: entertainment, games and social are closed.
        if self.is_wind_down()
            && matches!(
                category,
                AppCategory::Entertainment | AppCategory::Games | AppCategory::Social
            )
        {
            return Decision::deny(
                "wind_down",
                "Wind-down time before bed: entertainment apps are paused",
            );
        }

        Decision::allow("ok", "Allowed")
    }

    /// Decide whether `domain` may be opened now.
    pub fn evaluate_website(&self, domain: &str) -> Decision {
        let domain = domain.trim().to_lowercase();

        // 1. Homework Mode website rules.
        if let Some(hw) = &self.homework {
            if hw.block_other_websites {
                let allowed = hw
                    .allowed_website_list()
                    .iter()
                    .any(|p| domain_matches(p, &domain));
                if !allowed {
                    return Decision::deny(
                        "homework_website",
                        "Only educational websites are allowed in Homework Mode",
                    );
                }
                // Educational sites stay reachable during a study session even
                // when the daily entertainment allowance is used up.
                return Decision::allow("homework_website_allowed", "Educational website allowed in Homework Mode");
            }
        }

        // 2. Parent allow rules win (permanent or temporary).
        let matching: Vec<&WebsiteRule> = self
            .website_rules
            .iter()
            .filter(|r| domain_matches(&r.pattern, &domain))
            .collect();
        if matching.iter().any(|r| r.kind == WebsiteRuleKind::Allow) {
            return Decision::allow("website_allowed", "Website is on the allow list");
        }
        for r in matching.iter().filter(|r| r.kind == WebsiteRuleKind::Block) {
            if self.is_temporary_valid(r.temporary_until.as_deref()) {
                return Decision::allow("temporary_exception", "Temporary parent-approved exception");
            }
            return Decision::deny(
                "website_blocked",
                &format!("{} is blocked by a parent", r.pattern),
            );
        }

        // 3. Global screen time still applies.
        if let Some(d) = self.time_restriction() {
            return d;
        }
        Decision::allow("ok", "Allowed")
    }
}

/// `HH:MM-HH:MM` window test (supports overnight windows).
pub fn window_contains(window: &str, minute_of_day: i64) -> bool {
    let Some((a, b)) = window.split_once('-') else {
        return true;
    };
    let (Some(start), Some(end)) = (parse_hhmm(a), parse_hhmm(b)) else {
        return true;
    };
    if start == end {
        return false;
    }
    if start < end {
        minute_of_day >= start && minute_of_day < end
    } else {
        minute_of_day >= start || minute_of_day < end
    }
}

/// Domain pattern matching. `example.com` matches the domain and all
/// subdomains, `*.example.com` matches subdomains, `www.` is ignored.
pub fn domain_matches(pattern: &str, domain: &str) -> bool {
    let p = pattern.trim().to_lowercase();
    let d = domain.trim().to_lowercase();
    let d = d.trim_end_matches('.');
    let d = d.strip_prefix("www.").unwrap_or(d);
    if let Some(base) = p.strip_prefix("*.") {
        let base = base.strip_prefix("www.").unwrap_or(base);
        d == base || d.ends_with(&format!(".{base}"))
    } else {
        let base = p.strip_prefix("www.").unwrap_or(&p);
        d == base || d.ends_with(&format!(".{base}"))
    }
}

/// Local midnight → UTC string of the same day's end (exclusive).
pub fn local_day_bounds_utc(now: NaiveDateTime) -> (String, String) {
    let day = now.date();
    let start = day.and_hms_opt(0, 0, 0).unwrap_or(now);
    let next = (day + chrono::Duration::days(1)).and_hms_opt(0, 0, 0).unwrap_or(now);
    (local_to_utc_string(start), local_to_utc_string(next))
}

/// Local Monday 00:00 of the week containing `now`, as a UTC string.
pub fn local_week_start_utc(now: NaiveDateTime) -> String {
    let idx = weekday_index(now) as i64;
    let monday = (now.date() - chrono::Duration::days(idx)).and_hms_opt(0, 0, 0).unwrap_or(now);
    local_to_utc_string(monday)
}

/// Current UTC time matching `now` (used by callers that need it).
pub fn now_utc() -> chrono::DateTime<Utc> {
    Utc::now()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;
    use chrono::NaiveDate;

    fn dt(h: u32, m: u32) -> NaiveDateTime {
        // Monday 2027-01-04
        NaiveDate::from_ymd_opt(2027, 1, 4).unwrap().and_hms_opt(h, m, 0).unwrap()
    }

    fn child() -> ChildProfile {
        ChildProfile {
            id: 1,
            parent_user_id: 1,
            name: "Alex".into(),
            birth_year: Some(2014),
            avatar: "shield".into(),
            daily_limit_minutes: 60,
            weekly_limit_minutes: 0,
            bedtime_start: Some("21:00".into()),
            bedtime_end: Some("07:00".into()),
            wind_down_minutes: 30,
            time_bank_minutes: 0,
            is_active: true,
            device_id: None,
            created_at: String::new(),
        }
    }

    fn data(now: NaiveDateTime) -> PolicyData {
        PolicyData {
            child: child(),
            limits: vec![],
            schedules: vec![],
            app_rules: vec![],
            website_rules: vec![],
            homework: None,
            usage: UsageSnapshot::default(),
            extra_minutes: 0,
            now,
        }
    }

    #[test]
    fn daily_limit_blocks_when_used_up() {
        let mut d = data(dt(15, 0));
        d.usage.today_secs = 3600;
        let dec = d.evaluate_app("game.exe", AppCategory::Games);
        assert!(!dec.allowed);
        assert_eq!(dec.code, "daily_limit");
        d.usage.today_secs = 3599;
        assert!(d.evaluate_app("game.exe", AppCategory::Games).allowed);
    }

    #[test]
    fn extra_minutes_extend_cap() {
        let mut d = data(dt(15, 0));
        d.usage.today_secs = 3600;
        d.extra_minutes = 15;
        assert_eq!(d.daily_cap_minutes(), 75);
        assert_eq!(d.remaining_today_secs(), Some(15 * 60));
        assert!(d.evaluate_app("game.exe", AppCategory::Games).allowed);
    }

    #[test]
    fn bedtime_wraps_midnight() {
        assert!(data(dt(22, 0)).is_bedtime());
        assert!(data(dt(2, 0)).is_bedtime());
        assert!(!data(dt(12, 0)).is_bedtime());
        assert_eq!(data(dt(23, 0)).evaluate_app("game.exe", AppCategory::Games).code, "bedtime");
    }

    #[test]
    fn wind_down_blocks_entertainment_only() {
        let d = data(dt(20, 45)); // 15 minutes before 21:00
        assert!(d.is_wind_down());
        let dec = d.evaluate_app("netflix.exe", AppCategory::Entertainment);
        assert_eq!(dec.code, "wind_down");
        assert!(d.evaluate_app("khan.exe", AppCategory::Education).allowed);
        assert!(!data(dt(19, 0)).is_wind_down());
    }

    #[test]
    fn blocked_app_and_temporary_access() {
        let mut d = data(dt(15, 0));
        d.app_rules.push(ApplicationRule {
            id: 1,
            child_id: 1,
            app_id: 1,
            kind: AppRuleKind::Block,
            daily_limit_minutes: None,
            allowed_window: None,
            temporary_until: None,
            updated_at: String::new(),
            app_name: "Roblox".into(),
            exe_name: "robloxplayerbeta.exe".into(),
            category: AppCategory::Games,
        });
        assert_eq!(d.evaluate_app("RobloxPlayerBeta.exe", AppCategory::Games).code, "app_blocked");
        d.app_rules[0].temporary_until = Some(local_to_utc_string(dt(16, 0)));
        assert_eq!(d.evaluate_app("robloxplayerbeta.exe", AppCategory::Games).code, "temporary_access");
    }

    #[test]
    fn app_and_category_limits() {
        let mut d = data(dt(15, 0));
        d.app_rules.push(ApplicationRule {
            id: 1, child_id: 1, app_id: 1, kind: AppRuleKind::Allow,
            daily_limit_minutes: Some(30), allowed_window: None, temporary_until: None,
            updated_at: String::new(), app_name: "YouTube".into(), exe_name: "youtube.exe".into(),
            category: AppCategory::Entertainment,
        });
        d.usage.per_app_secs.insert("youtube.exe".into(), 30 * 60);
        assert_eq!(d.evaluate_app("youtube.exe", AppCategory::Entertainment).code, "app_limit");

        let mut d = data(dt(15, 0));
        d.limits.push(ScreenTimeLimit {
            id: 1, child_id: 1, kind: LimitKind::Category, category: Some("games".into()),
            minutes: 20, updated_at: String::new(),
        });
        d.usage.per_category_secs.insert("games".into(), 20 * 60);
        assert_eq!(d.evaluate_app("game.exe", AppCategory::Games).code, "category_limit");
        assert!(d.evaluate_app("word.exe", AppCategory::Productivity).allowed);
    }

    #[test]
    fn schedules_allow_and_block() {
        let mut d = data(dt(10, 0));
        d.schedules.push(Schedule {
            id: 1, child_id: 1, name: "Evening".into(), kind: ScheduleKind::Allow,
            days_mask: 1, start_min: 16 * 60, end_min: 20 * 60, enabled: true,
            homework_profile_id: None, created_at: String::new(),
        });
        assert_eq!(d.evaluate_app("game.exe", AppCategory::Games).code, "schedule_allow");
        d.now = dt(17, 0);
        assert!(d.evaluate_app("game.exe", AppCategory::Games).allowed);

        let mut d = data(dt(10, 0));
        d.schedules.push(Schedule {
            id: 2, child_id: 1, name: "School".into(), kind: ScheduleKind::Block,
            days_mask: 1, start_min: 8 * 60, end_min: 15 * 60, enabled: true,
            homework_profile_id: None, created_at: String::new(),
        });
        assert_eq!(d.evaluate_app("game.exe", AppCategory::Games).code, "schedule_block");
        // Outside the block window on the same day: allowed.
        d.now = dt(17, 0);
        assert!(d.evaluate_app("game.exe", AppCategory::Games).allowed);
        // Wrong weekday: schedule is Monday only, now is Tuesday.
        d.now = NaiveDate::from_ymd_opt(2027, 1, 5).unwrap().and_hms_opt(10, 0, 0).unwrap();
        assert!(d.evaluate_app("game.exe", AppCategory::Games).allowed);
    }

    #[test]
    fn weekday_and_weekend_override() {
        let mut d = data(dt(15, 0)); // Monday
        d.limits.push(ScreenTimeLimit { id: 1, child_id: 1, kind: LimitKind::Weekday, category: None, minutes: 30, updated_at: String::new() });
        d.limits.push(ScreenTimeLimit { id: 2, child_id: 1, kind: LimitKind::Weekend, category: None, minutes: 180, updated_at: String::new() });
        assert_eq!(d.daily_cap_minutes(), 30);
        d.now = NaiveDate::from_ymd_opt(2027, 1, 9).unwrap().and_hms_opt(15, 0, 0).unwrap(); // Saturday
        assert_eq!(d.daily_cap_minutes(), 180);
    }

    #[test]
    fn homework_mode_overlay() {
        let mut d = data(dt(16, 0));
        d.usage.today_secs = 60 * 60; // daily cap reached
        d.homework = Some(HomeworkProfile {
            id: 1, child_id: 1, name: "Study".into(), duration_minutes: 45, break_interval_minutes: 15,
            allowed_categories: "education,productivity".into(), blocked_apps: "discord.exe".into(),
            allowed_websites: "khanacademy.org,wikipedia.org".into(), block_other_websites: true,
            created_at: String::new(),
        });
        assert!(d.evaluate_app("khan.exe", AppCategory::Education).allowed);
        assert!(d.evaluate_app("word.exe", AppCategory::Productivity).allowed);
        assert_eq!(d.evaluate_app("discord.exe", AppCategory::Communication).code, "homework_app_blocked");
        assert_eq!(d.evaluate_app("netflix.exe", AppCategory::Entertainment).code, "homework_blocked");
        // Even a blocked-by-parent educational app is force blocked.
        d.homework.as_mut().unwrap().blocked_apps = "khan.exe".into();
        assert_eq!(d.evaluate_app("khan.exe", AppCategory::Education).code, "homework_app_blocked");

        assert!(d.evaluate_website("www.khanacademy.org").allowed);
        assert_eq!(d.evaluate_website("store.steampowered.com").code, "homework_website");
    }

    #[test]
    fn website_rules_and_exceptions() {
        let mut d = data(dt(15, 0));
        d.website_rules.push(WebsiteRule {
            id: 1, child_id: 1, pattern: "roblox.com".into(), kind: WebsiteRuleKind::Block,
            category: Some("gaming".into()), temporary_until: None, note: None, created_at: String::new(),
        });
        assert_eq!(d.evaluate_website("www.roblox.com").code, "website_blocked");
        assert_eq!(d.evaluate_website("roblox.com").code, "website_blocked");
        assert!(d.evaluate_website("example.com").allowed);
        d.website_rules[0].temporary_until = Some(local_to_utc_string(dt(16, 0)));
        assert_eq!(d.evaluate_website("roblox.com").code, "temporary_exception");
        // An allow rule beats a block rule.
        d.website_rules.push(WebsiteRule {
            id: 2, child_id: 1, pattern: "education.roblox.com".into(), kind: WebsiteRuleKind::Allow,
            category: None, temporary_until: None, note: None, created_at: String::new(),
        });
        assert!(d.evaluate_website("education.roblox.com").allowed);
    }

    #[test]
    fn screen_time_blocks_websites_too() {
        let mut d = data(dt(15, 0));
        d.usage.today_secs = 3600;
        assert_eq!(d.evaluate_website("example.com").code, "daily_limit");
    }

    #[test]
    fn domain_wildcards() {
        assert!(domain_matches("*.roblox.com", "games.roblox.com"));
        assert!(domain_matches("*.roblox.com", "roblox.com"));
        assert!(!domain_matches("*.roblox.com", "notroblox.com"));
        assert!(domain_matches("www.example.com", "example.com"));
        assert!(domain_matches("example.com", "www.example.com"));
    }

    #[test]
    fn windows_handle_overnight() {
        assert!(window_contains("22:00-06:00", 23 * 60));
        assert!(window_contains("22:00-06:00", 5 * 60));
        assert!(!window_contains("22:00-06:00", 12 * 60));
        assert!(window_contains("bad", 0));
    }
}
