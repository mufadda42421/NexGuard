//! Website filtering: parent block/allow rules, category block lists,
//! safe-search configuration and generation of the Windows hosts block.

use chrono::{Duration, Utc};

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{now_utc_string, utc_to_string, Role, WebsiteRule, WebsiteRuleKind};
use crate::services::policy::Decision;
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::audit;
use crate::services::policy::PolicyData;

/// Built-in category filter lists. These are starter lists of well-known
/// domains; they are not a complete internet feed. Category filtering works
/// at domain level and applies to the whole device (see README).
pub const CATEGORY_LISTS: &[(&str, &[&str])] = &[
    (
        "social",
        &[
            "facebook.com", "instagram.com", "x.com", "twitter.com", "tiktok.com",
            "snapchat.com", "reddit.com", "discord.com", "discord.gg", "pinterest.com",
            "threads.net", "tumblr.com", "bereal.com", "weibo.com", "vk.com", "omegle.com",
        ],
    ),
    (
        "gaming",
        &[
            "roblox.com", "miniclip.com", "friv.com", "coolmathgames.com", "crazygames.com",
            "y8.com", "poki.com", "agar.io", "krunker.io", "slither.io", "roblox.qq.com",
            "poki.io", "fortnite.com", "epicgames.com",
        ],
    ),
    (
        "streaming",
        &[
            "netflix.com", "hulu.com", "disneyplus.com", "twitch.tv", "primevideo.com",
            "max.com", "hbomax.com", "paramountplus.com", "crunchyroll.com", "kick.com",
            "music.apple.com", "spotify.com",
        ],
    ),
    (
        "adult",
        &[
            "pornhub.com", "xvideos.com", "xnxx.com", "redtube.com", "youporn.com",
            "brazzers.com", "onlyfans.com", "chaturbate.com", "stripchat.com",
            "livejasmin.com", "bongacams.com", "spankbang.com", "xhamster.com",
        ],
    ),
];

/// Safe-search host entries. These use the official "force safe search" IP
/// addresses published by the search providers. They cannot be combined with
/// user rules on the same host name, which is why the whole host is mapped.
const SAFE_SEARCH_ENTRIES: &[(&str, &str)] = &[
    ("216.239.38.120", "www.google.com"),
    ("216.239.38.120", "www.google.co.uk"),
    ("216.239.38.120", "www.google.ca"),
    ("216.239.38.120", "www.google.com.au"),
    ("216.239.38.120", "www.google.co.in"),
    ("204.79.197.220", "www.bing.com"),
    ("52.142.124.215", "duckduckgo.com"),
    ("52.142.124.215", "www.duckduckgo.com"),
];

pub const FILTER_CATEGORIES: &[&str] = &["social", "gaming", "streaming", "adult"];

fn filter_key(category: &str) -> String {
    format!("filter_{category}")
}

pub fn category_filter_enabled(db: &Database, category: &str) -> AppResult<bool> {
    let conn = db.conn();
    database::notifications::get_bool_setting(&conn, &filter_key(category), false)
}

pub fn set_category_filter(db: &Database, role: Role, category: &str, enabled: bool) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    if !FILTER_CATEGORIES.contains(&category) {
        return Err(AppError::Validation(format!(
            "unknown filter category '{category}'"
        )));
    }
    {
        let conn = db.conn();
        database::notifications::set_setting(&conn, &filter_key(category), if enabled { "true" } else { "false" })?;
    }
    audit::record(
        db,
        role.as_str(),
        "web.category_filter",
        &format!("{category} → {enabled}"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(())
}

pub fn set_global_switches(
    db: &Database,
    role: Role,
    website_filter_enabled: Option<bool>,
    safe_search_enabled: Option<bool>,
) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    // Perform the writes and remember which audit entries are needed, then drop
    // the connection before calling audit::record (which locks the mutex again).
    let (wf, ss) = {
        let conn = db.conn();
        let wf = if let Some(v) = website_filter_enabled {
            database::notifications::set_setting(&conn, "website_filter_enabled", if v { "true" } else { "false" })?;
            Some(v)
        } else {
            None
        };
        let ss = if let Some(v) = safe_search_enabled {
            database::notifications::set_setting(&conn, "safe_search_enabled", if v { "true" } else { "false" })?;
            Some(v)
        } else {
            None
        };
        (wf, ss)
    };
    if let Some(v) = wf {
        audit::record(db, role.as_str(), "web.filter_enabled", &v.to_string());
    }
    if let Some(v) = ss {
        audit::record(db, role.as_str(), "web.safe_search", &v.to_string());
    }
    crate::services::screen_time::bump_config(db);
    Ok(())
}

pub fn list_rules(db: &Database, role: Role, child_id: i64) -> AppResult<Vec<WebsiteRule>> {
    rbac::require(role, Permission::ViewReports)?;
    let conn = db.conn();
    database::rules::list_website_rules(&conn, child_id)
}

/// Add a block or allow rule. The pattern is normalized (scheme and path are
/// removed).
pub fn set_rule(
    db: &Database,
    role: Role,
    child_id: i64,
    pattern: &str,
    kind: WebsiteRuleKind,
    category: Option<&str>,
    note: Option<&str>,
) -> AppResult<WebsiteRule> {
    rbac::require(role, Permission::EditRules)?;
    let pattern = validation::normalize_domain(pattern)?;
    let note = note.map(|n| validation::sanitize_text(n, 120)).filter(|n| !n.is_empty());
    let rule = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        database::rules::upsert_website_rule(&conn, child_id, &pattern, kind, category, note.as_deref())?
    };
    audit::record(
        db,
        role.as_str(),
        "web.rule",
        &format!("child #{} {} '{}'", child_id, kind.as_str(), pattern),
    );
    crate::services::screen_time::bump_config(db);
    Ok(rule)
}

pub fn delete_rule(db: &Database, role: Role, id: i64) -> AppResult<()> {
    rbac::require(role, Permission::EditRules)?;
    {
        let conn = db.conn();
        database::rules::delete_website_rule(&conn, id)?;
    }
    audit::record(db, role.as_str(), "web.rule_removed", &format!("rule #{id}"));
    crate::services::screen_time::bump_config(db);
    Ok(())
}

/// Parent-approved temporary exception for a blocked domain, or for every
/// blocking rule that matches `domain`.
pub fn grant_exception(
    db: &Database,
    role: Role,
    child_id: i64,
    domain: &str,
    minutes: i64,
    temporary_rule: bool,
) -> AppResult<String> {

    rbac::require(role, Permission::EditRules)?;
    let domain = validation::normalize_domain(domain)?;
    let minutes = validation::validate_minutes(minutes, 24 * 60, "exception")?;
    if minutes == 0 {
        return Err(AppError::Validation("exception needs at least 1 minute".into()));
    }
    let until = utc_to_string(Utc::now() + Duration::minutes(minutes));
    {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?;
        let rules = database::rules::list_website_rules(&conn, child_id)?;
        let mut updated = 0;
        for r in rules.iter().filter(|r| r.kind == WebsiteRuleKind::Block) {
            if crate::services::policy::domain_matches(&r.pattern, &domain) {
                database::rules::set_website_temporary_exception(&conn, r.id, Some(&until))?;
                updated += 1;
            }
        }
        if updated == 0 {
            // No block rule matches: create a short-lived allow rule so the
            // exception is visible and expires on its own.
            let allow = database::rules::upsert_website_rule(
                &conn,
                child_id,
                &domain,
                WebsiteRuleKind::Allow,
                Some("exception"),
                Some("Temporary parent-approved exception"),
            )?;
            database::rules::set_website_temporary_exception(&conn, allow.id, Some(&until))?;
            if temporary_rule {
                let _ = crate::database::notifications::insert_audit(
                    &conn,
                    role.as_str(),
                    "web.temp_allow",
                    &format!("child #{child_id} '{domain}' until {until}"),
                );
            }
        }
    }
    audit::record(
        db,
        role.as_str(),
        "web.exception",
        &format!("child #{child_id} '{domain}' for {minutes} min"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(until)
}

/// Remember a domain the child was denied (recorded by the service when it
/// can observe a host resolution; the hosts-based filter itself cannot log).
pub fn record_blocked_attempt(db: &Database, child_id: i64, device_id: Option<i64>, domain: &str, detail: &str) {
    let conn = db.conn();
    let _ = database::activity::insert_activity(
        &conn,
        child_id,
        device_id,
        crate::models::ActivityKind::BlockedWebsite,
        None,
        None,
        None,
        Some(domain),
        Some(detail),
        0,
        true,
        &now_utc_string(),
    );
}

pub fn evaluate_website(db: &Database, child_id: i64, domain: &str, now: chrono::NaiveDateTime) -> AppResult<Decision> {
    let child = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?
    };
    let data = PolicyData::load(db, &child, now)?;
    Ok(data.evaluate_website(domain))
}

/// Domains blocked by category filters that are switched on.
pub fn category_blocked_domains(db: &Database) -> AppResult<Vec<String>> {
    let conn = db.conn();
    let mut out = Vec::new();
    for (category, domains) in CATEGORY_LISTS {
        if database::notifications::get_bool_setting(&conn, &filter_key(category), false)? {
            out.extend(domains.iter().map(|d| d.to_string()));
        }
    }
    Ok(out)
}

/// All domains that must be written to the hosts file right now.
pub fn blocked_domains(db: &Database) -> AppResult<Vec<String>> {
    let conn = db.conn();
    if !database::notifications::get_bool_setting(&conn, "website_filter_enabled", true)? {
        return Ok(Vec::new());
    }
    let now = now_utc_string();
    let mut stmt = conn.prepare(
        "SELECT DISTINCT r.pattern FROM website_rules r
         JOIN child_profiles c ON c.id = r.child_id
         WHERE r.kind = 'block' AND c.is_active = 1
           AND (r.temporary_until IS NULL OR r.temporary_until <= ?1)",
    )?;
    let rows = stmt.query_map(rusqlite::params![now], |r| r.get::<_, String>(0))?;
    let mut out: Vec<String> = rows.collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    drop(conn);
    out.extend(category_blocked_domains(db)?);
    out.sort();
    out.dedup();
    Ok(out)
}

/// Build the hosts file block. Domains are written as `0.0.0.0` entries for
/// the domain and its `www.` host. Safe-search entries are appended when the
/// setting is on.
pub fn build_hosts_block(db: &Database) -> AppResult<String> {
    let domains = blocked_domains(db)?;
    let conn = db.conn();
    let safe_search = database::notifications::get_bool_setting(&conn, "safe_search_enabled", true)?;
    let mut lines = Vec::new();
    for pattern in &domains {
        let p = pattern.trim().to_lowercase();
        let base = p.trim_start_matches("*.").trim_start_matches("www.").to_string();
        if base.is_empty() {
            continue;
        }
        lines.push(format!("0.0.0.0 {base}"));
        if !base.starts_with("www.") {
            lines.push(format!("0.0.0.0 www.{base}"));
        }
    }
    if safe_search {
        for (ip, host) in SAFE_SEARCH_ENTRIES {
            // A blocked host must stay blocked; skip safe-search mapping then.
            if domains.iter().any(|d| crate::services::policy::domain_matches(d, host)) {
                continue;
            }
            lines.push(format!("{ip} {host}"));
        }
    }
    Ok(lines.join("\n"))
}

/// Apply the website filter to the operating system.
pub fn sync_hosts(db: &Database) -> AppResult<usize> {
    let block = build_hosts_block(db)?;
    if block.trim().is_empty() {
        crate::windows::hosts::clear()?;
        return Ok(0);
    }
    crate::windows::hosts::apply(&block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::Database;

    #[test]
    fn hosts_block_contains_rules_and_safe_search() {
        let db = Database::open_in_memory().unwrap();
        let parent = crate::services::auth::setup_parent(&db, "parent", "Parent", "Password1").unwrap();
        let child = {
            let conn = db.conn();
            database::family::create_child(&conn, parent.user.id, "Sam", None, "shield", 60, 0, None, None, 30).unwrap()
        };
        let role = Role::Parent;
        set_rule(&db, role, child.id, "https://www.roblox.com/games", WebsiteRuleKind::Block, None, None).unwrap();
        set_category_filter(&db, role, "adult", true).unwrap();
        set_global_switches(&db, role, Some(true), Some(true)).unwrap();
        let block = build_hosts_block(&db).unwrap();
        assert!(block.contains("0.0.0.0 roblox.com"));
        assert!(block.contains("0.0.0.0 www.roblox.com"));
        assert!(block.contains("0.0.0.0 pornhub.com"));
        assert!(block.contains("216.239.38.120 www.google.com"));

        // Temporary exception removes the domain from the block.
        crate::services::web::grant_exception(&db, role, child.id, "roblox.com", 30, false).unwrap();
        let block = build_hosts_block(&db).unwrap();
        assert!(!block.contains("0.0.0.0 www.roblox.com"));
    }
}
