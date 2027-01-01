//! Tamper detection and service health. The service writes a heartbeat file
//! every few seconds; the desktop app treats a missing or stale heartbeat,
//! or a missing service, as a protection failure and notifies the parent.

use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::database::Database;
use crate::error::AppResult;
use crate::models::{NotificationKind, Role};
use crate::services::notifications;

pub const HEARTBEAT_FILE: &str = "service.heartbeat";
pub const HEARTBEAT_STALE_SECS: i64 = 30;
pub const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceHealth {
    pub platform_supported: bool,
    pub installed: bool,
    pub running: bool,
    pub heartbeat_age_secs: Option<i64>,
    pub healthy: bool,
    pub message: String,
}

/// Called by the service on every tick. Format: `<unix_seconds> <pid>`.
pub fn write_heartbeat(data_dir: &Path) -> AppResult<()> {
    std::fs::create_dir_all(data_dir)?;
    let ts = chrono::Utc::now().timestamp();
    let pid = std::process::id();
    std::fs::write(data_dir.join(HEARTBEAT_FILE), format!("{ts} {pid}"))?;
    Ok(())
}

/// Read the heartbeat: `(unix_seconds, pid)`.
pub fn read_heartbeat(data_dir: &Path) -> Option<(i64, u32)> {
    let raw = std::fs::read_to_string(data_dir.join(HEARTBEAT_FILE)).ok()?;
    let mut parts = raw.split_whitespace();
    let ts: i64 = parts.next()?.parse().ok()?;
    let pid: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    Some((ts, pid))
}

/// Remove the heartbeat (service stop / uninstall).
pub fn clear_heartbeat(data_dir: &Path) {
    let _ = std::fs::remove_file(data_dir.join(HEARTBEAT_FILE));
}

/// File modification time as unix seconds (fallback age check).
pub fn file_age_secs(path: &Path) -> Option<i64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let secs = modified.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(chrono::Utc::now().timestamp() - secs)
}

/// Current service state from the Service Control Manager plus heartbeat.
pub fn service_health(db: &Database) -> ServiceHealth {
    let svc = crate::windows::service_ctl::status();
    let heartbeat = read_heartbeat(&db.data_dir);
    let age = heartbeat
        .map(|(ts, _)| chrono::Utc::now().timestamp() - ts)
        .or_else(|| file_age_secs(&db.data_dir.join(HEARTBEAT_FILE)));

    if !svc.available {
        return ServiceHealth {
            platform_supported: false,
            installed: false,
            running: false,
            heartbeat_age_secs: None,
            healthy: false,
            message: "Windows service integration is not available on this platform.".into(),
        };
    }
    let fresh = age.map(|a| a <= HEARTBEAT_STALE_SECS).unwrap_or(false);
    let healthy = svc.installed && svc.running && fresh;
    let message = if healthy {
        "Protection service is running.".to_string()
    } else if !svc.installed {
        "Protection service is not installed. Rules are not enforced.".into()
    } else if !svc.running {
        "Protection service is installed but not running. Rules are not enforced.".into()
    } else {
        "Protection service is running but its heartbeat is stale. It may be hung.".into()
    };
    ServiceHealth {
        platform_supported: true,
        installed: svc.installed,
        running: svc.running,
        heartbeat_age_secs: age,
        healthy,
        message,
    }
}

/// Health check that also raises parent notifications and audit entries when
/// protection was expected but the service is missing or stopped/tampered.
pub fn check_and_notify(db: &Database, role: Role) -> AppResult<ServiceHealth> {
    let health = service_health(db);
    if health.platform_supported && !health.healthy {
        // Only alert when the parent expects protection on this device.
        let protected: bool = db
            .conn()
            .query_row(
                "SELECT protection_enabled FROM devices WHERE is_primary = 1 LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if protected {
            let (kind, title, body, severity) = if !health.installed {
                (
                    NotificationKind::Tamper,
                    "Protection service is missing",
                    "The NexGuard protection service is not installed. Someone may have removed it. Rules are not enforced.",
                    "critical",
                )
            } else if !health.running {
                (
                    NotificationKind::Tamper,
                    "Protection service stopped",
                    "The NexGuard protection service is not running. Someone may have stopped it. Rules are not enforced.",
                    "critical",
                )
            } else {
                (
                    NotificationKind::ServiceDown,
                    "Protection service not responding",
                    "The NexGuard protection service has not reported a heartbeat. It may be hung or blocked.",
                    "warning",
                )
            };
            if let Some(_) = notifications::notify(db, None, kind, title, body, severity)? {
                crate::services::audit::record(db, "system", "tamper.detected", &format!("{title}: {}", health.message));
            }
        }
    }
    let _ = role;
    Ok(health)
}

/// Harden the data directory: only SYSTEM and Administrators keep access, so
/// a standard user (including the child) cannot edit rules or the database.
/// Requires an elevated process. Returns a description of what was done.
pub fn harden_data_dir(data_dir: &Path) -> AppResult<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let dir = data_dir.to_string_lossy().to_string();
        let output = std::process::Command::new("icacls")
            .args([
                &dir,
                "/inheritance:r",
                "/grant:r",
                "SYSTEM:(OI)(CI)F",
                "/grant:r",
                "Administrators:(OI)(CI)F",
            ])
            .creation_flags(0x0800_0000)
            .output()?;
        if output.status.success() {
            Ok(format!("ACLs applied to {dir}: SYSTEM and Administrators only"))
        } else {
            Err(crate::error::AppError::Windows(format!(
                "icacls failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }
    #[cfg(not(windows))]
    {
        Ok(format!(
            "ACL hardening is Windows-only; skipped for {}",
            data_dir.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ng-hb-{}", crate::security::random_hex(4)));
        write_heartbeat(&dir).unwrap();
        let (ts, pid) = read_heartbeat(&dir).unwrap();
        assert!(ts > 0);
        assert_eq!(pid, std::process::id());
        clear_heartbeat(&dir);
        assert!(read_heartbeat(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
