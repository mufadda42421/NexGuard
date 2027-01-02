//! Windows platform integration.
//!
//! Every submodule has a real `#[cfg(windows)]` implementation that calls the
//! Win32 API, and a small non-Windows fallback so the core library can be
//! type-checked and unit-tested on other operating systems. The fallbacks
//! never pretend to enforce anything: they return
//! `AppError::Windows("... is only available on Windows")` or empty results.

pub mod apps;
pub mod dpapi;
pub mod firewall;
pub mod hosts;
pub mod process;
pub mod service_ctl;
pub mod usb;

pub const SERVICE_NAME: &str = "NexGuardProtection";
pub const SERVICE_DISPLAY_NAME: &str = "NexGuard Protection Service";
pub const SERVICE_DESCRIPTION: &str =
    "Enforces the screen-time, application and website rules configured in NexGuard.";
pub const SERVICE_BINARY_NAME: &str = "nexguard-service.exe";
pub const APP_BINARY_NAME: &str = "nexguard.exe";

/// Processes that the enforcement loop must never terminate: Windows core
/// processes, the shell, accessibility tools and security software.
pub const PROTECTED_PROCESSES: &[&str] = &[
    "system",
    "system idle process",
    "registry",
    "memory compression",
    "secure system",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "svchost.exe",
    "dwm.exe",
    "explorer.exe",
    "fontdrvhost.exe",
    "spoolsv.exe",
    "taskhostw.exe",
    "ctfmon.exe",
    "sihost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "searchhost.exe",
    "searchapp.exe",
    "applicationframehost.exe",
    "lockapp.exe",
    "logonui.exe",
    "consent.exe",
    "runtimebroker.exe",
    "backgroundtaskhost.exe",
    "textinputhost.exe",
    "conhost.exe",
    "audiodg.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "mpdefendercoreservice.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "widgets.exe",
    "widgetservice.exe",
    "screenclippinghost.exe",
    "narrator.exe",
    "magnify.exe",
    "osk.exe",
    "utilman.exe",
    "sethc.exe",
    // NexGuard itself.
    "nexguard.exe",
    "nexguard-service.exe",
];

/// True when the executable must never be terminated or blocked. Checks the
/// protected name list, Windows system directories, security software
/// directories and Microsoft-signed system locations.
pub fn is_protected_process(exe_name: &str, exe_path: Option<&str>) -> bool {
    let name = exe_name.to_lowercase();
    let name = name.trim();
    if PROTECTED_PROCESSES.contains(&name) {
        return true;
    }
    if let Some(path) = exe_path {
        let lower = path.to_lowercase().replace('/', "\\");
        if lower.starts_with("c:\\windows\\") || lower.contains("\\windowsapps\\") {
            return true;
        }
        if lower.contains("\\windows defender\\")
            || lower.contains("\\microsoft security client\\")
            || lower.contains("\\common files\\microsoft shared\\")
        {
            return true;
        }
    }
    false
}

pub fn platform_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else {
        "non-windows"
    }
}

/// True when real system integration is available in this build/OS.
pub fn enforcement_available() -> bool {
    cfg!(windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_system_and_security_processes() {
        assert!(is_protected_process("explorer.exe", None));
        assert!(is_protected_process("MsMpEng.exe", None));
        assert!(is_protected_process("lsass.exe", None));
        assert!(is_protected_process("NexGuard-Service.exe", None));
        assert!(is_protected_process("someapp.exe", Some("C:\\Windows\\System32\\someapp.exe")));
        assert!(!is_protected_process("chrome.exe", Some("C:\\Program Files\\Google\\Chrome\\chrome.exe")));
        assert!(!is_protected_process("RobloxPlayerBeta.exe", Some("C:\\Users\\kid\\AppData\\Local\\Roblox\\RobloxPlayerBeta.exe")));
    }
}
