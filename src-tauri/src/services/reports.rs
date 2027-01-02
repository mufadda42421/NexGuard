//! Activity reports and family summaries. Every number comes from measured
//! `activity_records`; nothing is estimated.

use std::collections::HashMap;

use chrono::{Duration, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::database::{self, Database};
use crate::error::AppResult;
use crate::models::{
    local_to_utc_string, utc_to_local, ActivityKind, ActivityRecord, ActivityReport, AppUsage,
    CategoryUsage, ChildStatus, DailyPoint, HourPoint, Role, WebsiteUsage,
};
use crate::security::rbac::{self, Permission};
use crate::services::tamper::ServiceHealth;

pub fn activity_report(
    db: &Database,
    role: Role,
    child_id: Option<i64>,
    days: i64,
    now: NaiveDateTime,
) -> AppResult<ActivityReport> {
    rbac::require(role, Permission::ViewReports)?;
    let days = days.clamp(1, 90);

    let today = now.date();
    let start_date = today - Duration::days(days - 1);
    let start_local = start_date.and_hms_opt(0, 0, 0).unwrap_or(now);
    let end_local = (today + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap_or(now);
    let prev_start_local = (start_date - Duration::days(days)).and_hms_opt(0, 0, 0).unwrap_or(now);
    let today_start = today.and_hms_opt(0, 0, 0).unwrap_or(now);

    let (from, to) = (local_to_utc_string(start_local), local_to_utc_string(end_local));
    let (_, prev_to) = (local_to_utc_string(prev_start_local), local_to_utc_string(start_local));
    let today_from = local_to_utc_string(today_start);

    let rows = {
        let conn = db.conn();
        database::activity::list_usage(&conn, child_id, &from, &to)?
    };
    let prev_rows = {
        let conn = db.conn();
        database::activity::list_usage(&conn, child_id, &local_to_utc_string(prev_start_local), &prev_to)?
    };

    let mut total_secs = 0i64;
    let mut today_secs = 0i64;
    let mut prev_secs = 0i64;
    let mut by_app: HashMap<(String, String), (String, i64)> = HashMap::new();
    let mut by_category: HashMap<String, i64> = HashMap::new();
    let mut daily: HashMap<String, (i64, i64)> = HashMap::new();
    let mut by_hour = [0i64; 24];
    let mut blocked_app = 0i64;
    let mut blocked_web = 0i64;
    let mut websites: HashMap<String, (i64, i64)> = HashMap::new();

    for date_offset in 0..days {
        let d = (start_date + Duration::days(date_offset)).format("%Y-%m-%d").to_string();
        daily.insert(d, (0, 0));
    }

    for row in &rows {
        let local = utc_to_local(&row.occurred_at);
        match row.kind {
            ActivityKind::App => {
                if row.duration_secs <= 0 {
                    continue;
                }
                total_secs += row.duration_secs;
                if row.occurred_at >= today_from {
                    today_secs += row.duration_secs;
                }
                let name = row.app_name.clone().unwrap_or_else(|| "Unknown app".into());
                let exe = row.exe_name.clone().unwrap_or_default();
                let cat = row.category.clone().unwrap_or_else(|| "unknown".into());
                let entry = by_app.entry((name, exe)).or_insert((cat.clone(), 0));
                entry.1 += row.duration_secs;
                *by_category.entry(cat).or_insert(0) += row.duration_secs;
                if let Some(local) = local {
                    use chrono::{Datelike, Timelike};
                    let key = local.date().format("%Y-%m-%d").to_string();
                    daily.entry(key).or_insert((0, 0)).0 += row.duration_secs;
                    by_hour[local.hour() as usize] += row.duration_secs;
                    let _ = local.weekday();
                }
            }
            ActivityKind::Website => {
                if row.duration_secs <= 0 {
                    continue;
                }
                if let Some(domain) = &row.domain {
                    websites.entry(domain.clone()).or_insert((0, 0)).0 += row.duration_secs;
                }
            }
            ActivityKind::BlockedApp => {
                blocked_app += 1;
                if let Some(local) = local {
                    let key = local.date().format("%Y-%m-%d").to_string();
                    daily.entry(key).or_insert((0, 0)).1 += 1;
                }
            }
            ActivityKind::BlockedWebsite => {
                blocked_web += 1;
                if let Some(domain) = &row.domain {
                    websites.entry(domain.clone()).or_insert((0, 0)).1 += 1;
                }
                if let Some(local) = local {
                    let key = local.date().format("%Y-%m-%d").to_string();
                    daily.entry(key).or_insert((0, 0)).1 += 1;
                }
            }
            ActivityKind::System => {}
        }
    }
    for row in &prev_rows {
        if row.kind == ActivityKind::App {
            prev_secs += row.duration_secs;
        }
    }

    let minutes = |secs: i64| secs / 60;
    let educational_secs = by_category.get("education").copied().unwrap_or(0);
    let game_secs = by_category.get("games").copied().unwrap_or(0);
    let entertainment_secs = by_category.get("entertainment").copied().unwrap_or(0);

    let mut apps: Vec<AppUsage> = by_app
        .into_iter()
        .map(|((app_name, exe_name), (category, secs))| AppUsage {
            app_name,
            exe_name,
            category,
            minutes: (secs + 59) / 60,
        })
        .filter(|a| a.minutes > 0)
        .collect();
    apps.sort_by(|a, b| b.minutes.cmp(&a.minutes));

    let mut categories: Vec<CategoryUsage> = by_category
        .into_iter()
        .map(|(category, secs)| CategoryUsage {
            category,
            minutes: minutes(secs),
        })
        .filter(|c| c.minutes > 0)
        .collect();
    categories.sort_by(|a, b| b.minutes.cmp(&a.minutes));

    let mut daily_points: Vec<DailyPoint> = daily
        .into_iter()
        .map(|(date, (secs, blocked))| DailyPoint {
            date,
            minutes: minutes(secs),
            blocked,
        })
        .collect();
    daily_points.sort_by(|a, b| a.date.cmp(&b.date));

    let hours: Vec<HourPoint> = by_hour
        .iter()
        .enumerate()
        .map(|(hour, secs)| HourPoint {
            hour: hour as i64,
            minutes: minutes(*secs),
        })
        .collect();

    let mut top_websites: Vec<WebsiteUsage> = websites
        .into_iter()
        .map(|(domain, (secs, blocked))| WebsiteUsage {
            domain,
            minutes: minutes(secs),
            blocked_attempts: blocked,
        })
        .collect();
    top_websites.sort_by(|a, b| b.blocked_attempts.cmp(&a.blocked_attempts).then(b.minutes.cmp(&a.minutes)));

    let recent_blocked = {
        let conn = db.conn();
        database::activity::recent_blocked(&conn, child_id, 25)?
    };

    Ok(ActivityReport {
        child_id,
        days,
        total_minutes: minutes(total_secs),
        previous_total_minutes: minutes(prev_secs),
        today_minutes: minutes(today_secs),
        avg_daily_minutes: minutes(total_secs) / days,
        educational_minutes: minutes(educational_secs),
        game_minutes: minutes(game_secs),
        entertainment_minutes: minutes(entertainment_secs),
        blocked_app_attempts: blocked_app,
        blocked_web_attempts: blocked_web,
        by_app: apps,
        by_category: categories,
        daily: daily_points,
        by_hour: hours,
        recent_blocked,
        top_websites,
    })
}

pub fn recent_activity(
    db: &Database,
    role: Role,
    child_id: Option<i64>,
    limit: i64,
) -> AppResult<Vec<ActivityRecord>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::activity::list_recent_records(&conn, child_id, limit.clamp(1, 200))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilySummary {
    pub family_name: String,
    pub generated_at: String,
    pub children: Vec<ChildStatus>,
    pub total_used_today_minutes: i64,
    pub total_used_week_minutes: i64,
    pub pending_requests: i64,
    pub unread_notifications: i64,
    pub protection_active: bool,
    pub service: ServiceHealth,
    pub devices: i64,
    pub blocked_app_attempts_today: i64,
}

pub fn family_summary(db: &Database, role: Role, now: NaiveDateTime) -> AppResult<FamilySummary> {
    rbac::require(role, Permission::ViewReports)?;
    let children = {
        let conn = db.conn();
        database::family::list_children(&conn)?
    };
    let mut statuses = Vec::new();
    let mut total_today = 0;
    let mut total_week = 0;
    for c in &children {
        let s = crate::services::screen_time::child_status(db, c, now)?;
        total_today += s.used_today_minutes;
        total_week += s.used_week_minutes;
        statuses.push(s);
    }

    let today_start = local_to_utc_string(now.date().and_hms_opt(0, 0, 0).unwrap_or(now));
    let tomorrow = local_to_utc_string((now.date() + Duration::days(1)).and_hms_opt(0, 0, 0).unwrap_or(now));
    let (pending, unread, devices, family, blocked_today) = {
        let conn = db.conn();
        let pending: i64 = conn.query_row(
            "SELECT count(*) FROM permission_requests WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )?;
        let unread = database::notifications::unread_notification_count(&conn)?;
        let devices: i64 = conn.query_row("SELECT count(*) FROM devices", [], |r| r.get(0))?;
        let family = database::notifications::get_setting(&conn, "family_name")?.unwrap_or_else(|| "My Family".into());
        let blocked_today: Option<i64> = conn.query_row(
            "SELECT count(*) FROM activity_records WHERE kind = 'blocked_app' AND occurred_at >= ?1 AND occurred_at < ?2",
            rusqlite::params![today_start, tomorrow],
            |r| r.get(0),
        )?;
        (pending, unread, devices, family, blocked_today.unwrap_or(0))
    };

    Ok(FamilySummary {
        family_name: family,
        generated_at: crate::models::now_utc_string(),
        children: statuses,
        total_used_today_minutes: total_today,
        total_used_week_minutes: total_week,
        pending_requests: pending,
        unread_notifications: unread,
        protection_active: crate::services::devices::protection_active(db),
        service: crate::services::tamper::service_health(db),
        devices,
        blocked_app_attempts_today: blocked_today,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;

    #[test]
    fn family_summary_with_a_child_returns_without_deadlock() {
        let db = Database::open_in_memory().unwrap();
        let parent = crate::services::auth::setup_parent(&db, "parent", "Parent", "Password1").unwrap();
        {
            let conn = db.conn();
            database::family::create_child(&conn, parent.user.id, "Sam", None, "shield", 60, 0, None, None, 30).unwrap();
        }
        let summary = family_summary(&db, Role::Parent, crate::models::now_local_naive()).unwrap();
        assert_eq!(summary.children.len(), 1);
        assert_eq!(summary.children[0].child.name, "Sam");
    }
}
