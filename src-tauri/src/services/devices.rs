//! Device registry. The local machine is registered as the primary device;
//! its key authenticates the remote management API and the service.

use crate::database::{self, Database};
use crate::error::{AppError, AppResult};
use crate::models::{now_utc_string, parse_utc, Device, Role};
use crate::security::crypto;
use crate::security::rbac::{self, Permission};
use crate::security::validation;
use crate::services::audit;

/// Ensure the local machine is registered. Returns the device row with the
/// decrypted device key available through `device_key_plain`.
pub fn ensure_local_device(db: &Database) -> AppResult<Device> {
    let conn = db.conn();
    let device = if let Some(d) = conn
        .query_row("SELECT * FROM devices WHERE is_primary = 1 LIMIT 1", [], Device::from_row)
        .ok()
    {
        d
    } else {
        let key = crate::security::random_hex(32);
        let encrypted = crypto::encrypt_string(&db.key, &key)?;
        let name = database::family::hostname();
        let os = format!("Windows ({})", device_os());
        database::family::create_device(&conn, &name, Some(&os), &encrypted, true)?
    };
    Ok(device)
}

fn device_os() -> String {
    #[cfg(windows)]
    {
        "Win32".to_string()
    }
    #[cfg(not(windows))]
    {
        std::env::consts::OS.to_string()
    }
}

/// Pairing key for the remote dashboard. Parent-only.
pub fn pairing_key(db: &Database, role: Role) -> AppResult<String> {
    rbac::require(role, Permission::ManageFamily)?;
    let device = ensure_local_device(db)?;
    crypto::decrypt_string(&db.key, &device.device_key)
}

/// List devices with live status derived from the service heartbeat.
pub fn list_devices(db: &Database) -> AppResult<Vec<Device>> {
    let conn = db.conn();
    let mut devices = database::family::list_devices(&conn)?;
    drop(conn);
    let heartbeat = crate::services::tamper::read_heartbeat(&db.data_dir);
    let now = chrono::Utc::now().timestamp();
    for d in &mut devices {
        if d.is_primary {
            let age = heartbeat.as_ref().map(|(ts, _)| now - ts);
            d.heartbeat_age_secs = age;
            d.service_running = age.map(|a| a <= 30).unwrap_or(false);
            d.last_seen_at = heartbeat
                .as_ref()
                .and_then(|(ts, _)| chrono::DateTime::from_timestamp(*ts, 0))
                .map(|dt| crate::models::utc_to_string(dt))
                .or_else(|| d.last_seen_at.clone());
        }
    }
    Ok(devices)
}

pub fn rename_device(db: &Database, role: Role, id: i64, name: &str) -> AppResult<Device> {
    rbac::require(role, Permission::ManageFamily)?;
    let name = validation::sanitize_text(name, 48);
    if name.is_empty() {
        return Err(AppError::Validation("device name must not be empty".into()));
    }
    {
        let conn = db.conn();
        let d = database::family::get_device(&conn, id)?
            .ok_or_else(|| database::not_found("device", id))?;
        database::family::update_device(&conn, id, &name, d.is_primary, d.protection_enabled)?;
    }
    audit::record(db, role.as_str(), "device.rename", &format!("device #{id} → {name}"));
    crate::services::screen_time::bump_config(db);
    Ok(list_devices(db)?
        .into_iter()
        .find(|d| d.id == id)
        .ok_or_else(|| database::not_found("device", id))?)
}

/// Enable or disable protection on this device (parent only).
pub fn set_protection(db: &Database, role: Role, id: i64, enabled: bool) -> AppResult<()> {
    rbac::require(role, Permission::ManageFamily)?;
    {
        let conn = db.conn();
        let d = database::family::get_device(&conn, id)?
            .ok_or_else(|| database::not_found("device", id))?;
        database::family::update_device(&conn, id, &d.name, d.is_primary, enabled)?;
    }
    audit::record(
        db,
        role.as_str(),
        if enabled { "protection.enable" } else { "protection.disable" },
        &format!("device #{id}"),
    );
    crate::services::screen_time::bump_config(db);
    Ok(())
}

pub fn remove_device(db: &Database, role: Role, id: i64) -> AppResult<()> {
    rbac::require(role, Permission::ManageFamily)?;
    {
        let conn = db.conn();
        let d = database::family::get_device(&conn, id)?
            .ok_or_else(|| database::not_found("device", id))?;
        if d.is_primary {
            return Err(AppError::Validation(
                "this PC is the primary device and cannot be removed here".into(),
            ));
        }
        database::family::delete_device(&conn, id)?;
    }
    audit::record(db, role.as_str(), "device.remove", &format!("device #{id}"));
    Ok(())
}

/// True when the local device is marked protected and the service heartbeat
/// is fresh. Used by dashboards and the child interface.
pub fn protection_active(db: &Database) -> bool {
    let protected: bool = db
        .conn()
        .query_row(
            "SELECT protection_enabled FROM devices WHERE is_primary = 1 LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(true);
    if !protected {
        return false;
    }
    match crate::services::tamper::read_heartbeat(&db.data_dir) {
        Some((ts, _)) => chrono::Utc::now().timestamp() - ts <= 30,
        None => false,
    }
}

/// Service last-seen bookkeeping (called by the service every tick).
pub fn touch_service_heartbeat(db: &Database, service_version: &str) -> AppResult<()> {
    let conn = db.conn();
    conn.execute(
        "UPDATE devices SET last_seen_at = ?1, service_version = ?2 WHERE is_primary = 1",
        rusqlite::params![now_utc_string(), service_version],
    )?;
    Ok(())
}

/// Seconds since the last heartbeat, or None when no heartbeat exists.
pub fn heartbeat_age_secs(db: &Database) -> Option<i64> {
    let (ts, _) = crate::services::tamper::read_heartbeat(&db.data_dir)?;
    Some(chrono::Utc::now().timestamp() - ts)
}

/// Describe when a stored grant expires (helper for the UI).
pub fn grant_expires_text(expires_at: Option<&str>) -> Option<String> {
    let t = parse_utc(expires_at?)?;
    let local = t.with_timezone(&chrono::Local);
    Some(local.format("%H:%M").to_string())
}
