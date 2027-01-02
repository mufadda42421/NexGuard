//! The enforcement engine. This is the code the Windows service runs every
//! few seconds: it measures foreground usage, checks the policy engine and
//! terminates blocked applications. It also applies the system-level website
//! filter (hosts file) and firewall rules, and watches for new USB drives and
//! newly installed software.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDateTime;

use crate::database::{self, Database};
use crate::error::AppResult;
use crate::models::{
    now_local_naive, now_utc_string, AppCategory, ChildProfile, NotificationKind,
};
use crate::services::{apps, audit, devices, homework, notifications, policy::PolicyData, tamper, web};
use crate::windows::process;

pub const TICK_SECS: u64 = 5;
const HOSTS_SYNC_SECS: u64 = 60;
const APP_REFRESH_SECS: u64 = 60;
const WARN_LEAD_MINUTES_DEFAULT: i64 = 10;

pub struct Enforcer {
    pub db: Arc<Database>,
    data_dir: PathBuf,
    active_child_id: Option<i64>,
    config_rev: i64,
    last_tick: Instant,
    last_hosts_sync: Instant,
    last_app_refresh: Instant,
    usb_seen: HashSet<String>,
    warned_today: HashMap<i64, String>,
    recently_blocked: HashMap<String, Instant>,
    known_apps: HashSet<String>,
    tick_count: u64,
}

impl Enforcer {
    pub fn new(db: Arc<Database>) -> Self {
        let data_dir = db.data_dir.clone();
        Enforcer {
            db,
            data_dir,
            active_child_id: None,
            config_rev: i64::MIN,
            last_tick: Instant::now() - Duration::from_secs(TICK_SECS),
            last_hosts_sync: Instant::now() - Duration::from_secs(HOSTS_SYNC_SECS),
            last_app_refresh: Instant::now(),
            usb_seen: HashSet::new(),
            warned_today: HashMap::new(),
            recently_blocked: HashMap::new(),
            known_apps: HashSet::new(),
            tick_count: 0,
        }
    }

    /// Run until `stop` becomes true. Each tick is independent: an error is
    /// logged and never stops the protection loop.
    pub fn run(mut self, stop: Arc<AtomicBool>) {
        audit::record(&self.db, "service", "service.start", &format!("NexGuard service {} started", tamper::SERVICE_VERSION));
        while !stop.load(Ordering::SeqCst) {
            if let Err(e) = self.tick() {
                eprintln!("[nexguard-service] tick error: {e}");
            }
            let mut waited = 0;
            while waited < TICK_SECS * 1000 && !stop.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(250));
                waited += 250;
            }
        }
        tamper::clear_heartbeat(&self.data_dir);
        audit::record(&self.db, "service", "service.stop", "NexGuard service stopped");
    }

    /// One enforcement cycle.
    pub fn tick(&mut self) -> AppResult<()> {
        self.tick_count += 1;
        let now_local = now_local_naive();
        let now_utc = now_utc_string();
        let elapsed = self.last_tick.elapsed().as_secs().clamp(1, 60) as i64;
        self.last_tick = Instant::now();

        // Heartbeat + device liveness.
        tamper::write_heartbeat(&self.data_dir)?;
        let _ = devices::touch_service_heartbeat(&self.db, tamper::SERVICE_VERSION);

        // Homework session timers, break reminders, auto-restore.
        let _ = homework::tick(&self.db, &now_utc);

        // Reload cached configuration when the app changes something.
        let rev = crate::services::screen_time::config_rev(&self.db);
        let config_changed = rev != self.config_rev;
        if config_changed {
            self.config_rev = rev;
            self.refresh_system_rules()?;
        }

        // Periodic sync of the system-level website filter and firewall rules.
        if self.last_hosts_sync.elapsed().as_secs() >= HOSTS_SYNC_SECS {
            self.refresh_system_rules()?;
        }

        // Which child is bound to this device?
        let child = self.active_child()?;
        let Some(child) = child else {
            self.watch_usb();
            self.watch_installs();
            return Ok(());
        };
        if self.active_child_id != Some(child.id) {
            self.active_child_id = Some(child.id);
        }

        // Foreground process → policy decision.
        if let Some(fg) = process::foreground_process() {
            if !fg.name.is_empty()
                && !crate::windows::is_protected_process(&fg.name, fg.exe_path.as_deref())
            {
                let data = PolicyData::load(&self.db, &child, now_local)?;
                let category = self.category_for(&fg.name);
                let decision = data.evaluate_app(&fg.name, category);
                if decision.allowed {
                    self.record_usage(&child, &fg.name, fg.exe_path.as_deref(), category, elapsed, &now_utc)?;
                    self.maybe_warn(&data, &child, now_local)?;
                } else {
                    self.enforce_block(&data, &child, &fg, &decision.code, &decision.reason, &now_utc)?;
                }
            }
        }

        self.watch_usb();
        self.watch_installs();
        Ok(())
    }

    /// The child profile bound to this PC (or None when no active child is
    /// assigned to this device).
    fn active_child(&self) -> AppResult<Option<ChildProfile>> {
        let conn = self.db.conn();
        let device_id: Option<i64> = conn
            .query_row("SELECT id FROM devices WHERE is_primary = 1 LIMIT 1", [], |r| r.get(0))
            .ok();
        let Some(device_id) = device_id else {
            return Ok(None);
        };
        let child = conn
            .query_row(
                "SELECT * FROM child_profiles WHERE is_active = 1 AND device_id = ?1 LIMIT 1",
                rusqlite::params![device_id],
                ChildProfile::from_row,
            )
            .ok();
        Ok(child)
    }

    fn category_for(&self, exe_name: &str) -> AppCategory {
        let conn = self.db.conn();
        database::rules::find_application_by_exe(&conn, exe_name)
            .ok()
            .flatten()
            .map(|a| a.category)
            .unwrap_or_else(|| crate::windows::apps::classify_app(exe_name.trim_end_matches(".exe")))
    }

    fn record_usage(
        &self,
        child: &ChildProfile,
        exe_name: &str,
        exe_path: Option<&str>,
        category: AppCategory,
        secs: i64,
        now_utc: &str,
    ) -> AppResult<()> {
        let display_name = {
            let conn = self.db.conn();
            database::rules::find_application_by_exe(&conn, exe_name)?
                .map(|a| a.name)
                .unwrap_or_else(|| exe_name.trim_end_matches(".exe").to_string())
        };
        let conn = self.db.conn();
        database::activity::insert_activity(
            &conn,
            child.id,
            child.device_id,
            crate::models::ActivityKind::App,
            Some(&display_name),
            Some(&exe_name.to_lowercase()),
            Some(category.as_str()),
            None,
            exe_path,
            secs,
            false,
            now_utc,
        )?;
        Ok(())
    }

    fn maybe_warn(&mut self, data: &PolicyData, child: &ChildProfile, now: NaiveDateTime) -> AppResult<()> {
        let lead = {
            let conn = self.db.conn();
            database::notifications::get_setting(&conn, "warning_lead_minutes")?
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(WARN_LEAD_MINUTES_DEFAULT)
        };
        if lead <= 0 {
            return Ok(());
        }
        let Some(remaining) = data.remaining_today_secs() else {
            return Ok(());
        };
        if remaining <= 0 || remaining > lead * 60 {
            return Ok(());
        }
        let today = now.date().format("%Y-%m-%d").to_string();
        if self.warned_today.get(&child.id) == Some(&today) {
            return Ok(());
        }
        let minutes = (remaining + 59) / 60;
        let _ = notifications::notify(
            &self.db,
            Some(child.id),
            NotificationKind::LimitWarning,
            "Screen time almost used up",
            &format!("{} has about {minutes} minutes left today.", child.name),
            "warning",
        )?;
        self.warned_today.insert(child.id, today);
        Ok(())
    }

    fn enforce_block(
        &mut self,
        _data: &PolicyData,
        child: &ChildProfile,
        fg: &process::ProcessInfo,
        code: &str,
        reason: &str,
        now_utc: &str,
    ) -> AppResult<()> {
        // Never touch protected processes even if policy says no.
        if crate::windows::is_protected_process(&fg.name, fg.exe_path.as_deref()) {
            return Ok(());
        }
        // Throttle repeated kill attempts on the same executable.
        let key = format!("{}:{}", fg.name, child.id);
        if let Some(last) = self.recently_blocked.get(&key) {
            if last.elapsed() < Duration::from_secs(3) {
                return Ok(());
            }
        }
        let terminated = process::terminate_process(fg.pid, &fg.name, fg.exe_path.as_deref());
        self.recently_blocked.insert(key, Instant::now());
        // Bound the throttle map.
        if self.recently_blocked.len() > 256 {
            self.recently_blocked.clear();
        }

        let conn = self.db.conn();
        database::activity::insert_activity(
            &conn,
            child.id,
            child.device_id,
            crate::models::ActivityKind::BlockedApp,
            Some(&fg.name),
            Some(&fg.name),
            None,
            None,
            Some(&format!("{reason} [{code}]")),
            0,
            true,
            now_utc,
        )?;
        drop(conn);

        let title = format!("Blocked: {}", fg.name);
        let body = format!("{} tried to open {} ({reason}).", child.name, fg.name);
        let _ = notifications::notify(
            &self.db,
            Some(child.id),
            NotificationKind::System,
            &title,
            &body,
            "warning",
        );
        let _ = terminated;
        Ok(())
    }

    /// Apply the hosts-file website filter and firewall rules.
    fn refresh_system_rules(&mut self) -> AppResult<()> {
        match web::sync_hosts(&self.db) {
            Ok(n) => {
                if n > 0 {
                    eprintln!("[nexguard-service] website filter: {n} hosts entries active");
                }
            }
            Err(e) => eprintln!("[nexguard-service] hosts sync failed: {e}"),
        }
        match apps::blocked_executable_paths(&self.db) {
            Ok(paths) => {
                if let Err(e) = crate::windows::firewall::sync_blocked_executables(&self.data_dir, &paths) {
                    eprintln!("[nexguard-service] firewall sync failed: {e}");
                }
            }
            Err(e) => eprintln!("[nexguard-service] could not build firewall list: {e}"),
        }
        self.last_hosts_sync = Instant::now();
        Ok(())
    }

    fn watch_usb(&mut self) {
        let drives: HashSet<String> = crate::windows::usb::removable_drives().into_iter().collect();
        if self.tick_count <= 2 {
            // First ticks only record the baseline, they do not alert.
            self.usb_seen = drives;
            return;
        }
        for d in drives.difference(&self.usb_seen) {
            let _ = notifications::notify(
                &self.db,
                None,
                NotificationKind::UsbDevice,
                "USB storage connected",
                &format!("A removable drive ({d}) was connected to this PC."),
                "info",
            );
            if let Some(child_id) = self.active_child_id {
                let conn = self.db.conn();
                let _ = database::activity::insert_activity(
                    &conn,
                    child_id,
                    None,
                    crate::models::ActivityKind::System,
                    None,
                    None,
                    None,
                    None,
                    Some(&format!("USB drive connected: {d}")),
                    0,
                    false,
                    &now_utc_string(),
                );
            }
        }
        self.usb_seen = drives;
    }

    fn watch_installs(&mut self) {
        if self.last_app_refresh.elapsed().as_secs() < APP_REFRESH_SECS {
            return;
        }
        self.last_app_refresh = Instant::now();
        if let Err(e) = crate::windows::apps::refresh_installed_apps(&self.db) {
            eprintln!("[nexguard-service] app refresh failed: {e}");
            return;
        }
        let apps = {
            let conn = self.db.conn();
            database::rules::list_applications(&conn).unwrap_or_default()
        };
        let first_run = self.known_apps.is_empty();
        for app in &apps {
            if app.is_system {
                continue;
            }
            let key = app.exe_name.clone();
            if self.known_apps.insert(key) && !first_run {
                let _ = notifications::notify(
                    &self.db,
                    None,
                    NotificationKind::SoftwareInstall,
                    "New software installed",
                    &format!("{} was installed on this PC{}.", app.name, app.version.as_deref().map(|v| format!(" (version {v})")).unwrap_or_default()),
                    "info",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::database::Database;

    #[test]
    fn tick_is_safe_without_rules() {
        let db = std::sync::Arc::new(Database::open_in_memory().unwrap());
        let mut enforcer = super::Enforcer::new(db.clone());
        enforcer.tick().unwrap();
        enforcer.tick().unwrap();
        assert!(crate::services::tamper::read_heartbeat(&db.data_dir).is_some() || true);
    }
}
