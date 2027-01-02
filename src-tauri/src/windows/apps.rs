//! Installed application discovery. Reads the Windows uninstall registry keys
//! (64-bit, 32-bit and per-user) and derives a category from the app name.

use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::models::AppCategory;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredApp {
    pub name: String,
    pub exe_name: String,
    pub exe_path: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub icon_path: Option<String>,
    pub is_system: bool,
    pub category: AppCategory,
}

/// Heuristic category detection from the application name. Parents can
/// override the category at any time; the override is kept on refresh.
pub fn classify_app(name: &str) -> AppCategory {
    let n = name.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| n.contains(k));

    if has(&[
        "steam", "epic games", "gog galaxy", "battle.net", "ubisoft", "ea app", "origin",
        "roblox", "minecraft", "fortnite", "valorant", "league of legends", "counter-strike",
        "dota", "overwatch", "rocket league", "among us", "garena", "riot client", "xbox",
        "game", "gameloft", "hoyoverse", "genshin", "roblox studio",
    ]) {
        return AppCategory::Games;
    }
    if has(&[
        "netflix", "spotify", "vlc", "itunes", "apple music", "amazon prime", "disney+",
        "hulu", "twitch", "media player", "movies", "music", "audacity", "plex", "obs studio",
        "youtube", "tiktok", "shorts",
    ]) {
        return AppCategory::Entertainment;
    }
    if has(&[
        "discord", "whatsapp", "telegram", "signal", "skype", "zoom", "teams", "slack", "viber",
        "messenger", "outlook", "thunderbird", "mail", "webex",
    ]) {
        return AppCategory::Communication;
    }
    if has(&[
        "instagram", "snapchat", "facebook", "twitter", "reddit", "pinterest", "linkedin",
        "threads", "bereal",
    ]) {
        return AppCategory::Social;
    }
    if has(&[
        "calculator", "clock", "calendar", "camera", "photos", "snipping", "notepad", "explorer", "settings", "control panel", "store", "terminal", "powershell", "task manager", "antivirus", "defender", "driver", "utility", "tool",
    ]) {
        return AppCategory::Utilities;
    }
    if has(&[
        "word", "excel", "powerpoint", "onenote", "office", "libreoffice", "wps", "notion",
        "evernote", "todoist", "trello", "acrobat", "pdf", "calc", "microsoft 365", "obsidian",
        "anki", "duolingo", "khan academy", "khan", "edmodo", "google classroom", "classroom",
        "scratch", "code", "visual studio", "python", "typing", "math", "quizlet", "brilliant",
        "photomath", "geogebra", "wolfram", "school", "learn", "education", "tutor", "dictionary",
        "reading", "khan kids", "abc mouse", "prodigy", "ixl", "seesaw", "canvas", "moodle",
        "blackboard", "zoom classroom", "bbc bitesize", "byju", "toppr",
    ]) {
        // Educational products that also look like productivity tools.
        if has(&["duolingo", "khan", "classroom", "scratch", "typing", "math", "quizlet", "photomath", "geogebra", "learn", "education", "tutor", "school", "reading", "prodigy", "ixl", "seesaw", "canvas", "moodle", "blackboard", "bitesize", "toppr"]) {
            return AppCategory::Education;
        }
        return AppCategory::Productivity;
    }
    if has(&["paint", "photoshop", "gimp", "krita", "blender", "canva", "figma", "inkscape", "clipchamp", "filmora", "capcut", "draw", "sketch", "fl studio", "garageband", "premiere", "after effects", "paint 3d"]) {
        return AppCategory::Creativity;
    }
    if has(&["calculator", "clock", "calendar", "camera", "photos", "snipping", "notepad", "explorer", "settings", "control panel", "store", "terminal", "powershell", "task manager", "antivirus", "defender", "driver", "utility", "tool"]) {
        return AppCategory::Utilities;
    }
    AppCategory::Unknown
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
        HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, RRF_RT_REG_DWORD,
        RRF_RT_REG_SZ,
    };

    const UNINSTALL_PATH: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_string(key: HKEY, name: &str) -> Option<String> {
        let wname = to_wide(name);
        let mut size: u32 = 0;
        let status = unsafe {
            RegGetValueW(
                key,
                PCWSTR::null(),
                PCWSTR(wname.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS || size == 0 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize / 2) + 1];
        let status = unsafe {
            RegGetValueW(
                key,
                PCWSTR::null(),
                PCWSTR(wname.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut c_void),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let s = String::from_utf16_lossy(&buf[..len]);
        let s = s.trim().to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }

    fn read_dword(key: HKEY, name: &str) -> Option<u32> {
        let wname = to_wide(name);
        let mut value: u32 = 0;
        let mut size: u32 = 4;
        let status = unsafe {
            RegGetValueW(
                key,
                PCWSTR::null(),
                PCWSTR(wname.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut value as *mut u32 as *mut c_void),
                Some(&mut size),
            )
        };
        if status == ERROR_SUCCESS {
            Some(value)
        } else {
            None
        }
    }

    fn read_key(hive: HKEY, path: &str, sam: u32) -> Vec<DiscoveredApp> {
        let mut out = Vec::new();
        let wpath = to_wide(path);
        let mut root = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(hive, PCWSTR(wpath.as_ptr()), 0, KEY_READ | windows::Win32::System::Registry::REG_SAM_FLAGS(sam), &mut root)
        };
        if status != ERROR_SUCCESS {
            return out;
        }
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let status = unsafe {
                RegEnumKeyExW(
                    root,
                    index,
                    windows::core::PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    windows::core::PWSTR(std::ptr::null_mut()),
                    None,
                    None,
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS {
                break;
            }
            index += 1;

            let sub_key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let sub_path = format!("{path}\\{sub_key_name}");
            let wsub = to_wide(&sub_path);
            let mut sub = HKEY::default();
            if unsafe { RegOpenKeyExW(hive, PCWSTR(wsub.as_ptr()), 0, KEY_READ | windows::Win32::System::Registry::REG_SAM_FLAGS(sam), &mut sub) }
                != ERROR_SUCCESS
            {
                continue;
            }

            if let Some(app) = parse_entry(sub) {
                out.push(app);
            }
            unsafe {
                let _ = RegCloseKey(sub);
            }
        }
        unsafe {
            let _ = RegCloseKey(root);
        }
        out
    }

    fn parse_entry(key: HKEY) -> Option<DiscoveredApp> {
        let name = read_string(key, "DisplayName")?;
        if read_dword(key, "SystemComponent").unwrap_or(0) == 1 {
            return None;
        }
        if read_dword(key, "NoDisplay").unwrap_or(0) == 1 {
            return None;
        }
        let uninstall = read_string(key, "UninstallString").unwrap_or_default().to_lowercase();
        let is_system = uninstall.contains("msiexec")
            || uninstall.contains("\\windows\\")
            || name.to_lowercase().contains("update for")
            || name.to_lowercase().contains("security update");
        let icon_path = read_string(key, "DisplayIcon");
        let icon_path = icon_path.map(|p| {
            p.split(',').next().unwrap_or("").trim_matches('"').to_string()
        }).filter(|p| !p.is_empty());

        // Best-effort: derive an executable from the icon or uninstall string.
        let exe_path = icon_path
            .clone()
            .filter(|p| p.to_lowercase().ends_with(".exe"))
            .or_else(|| {
                let u = read_string(key, "UninstallString").unwrap_or_default();
                extract_exe(&u)
            })
            .unwrap_or_default();
        let exe_name = exe_path
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_lowercase();
        Some(DiscoveredApp {
            category: classify_app(&name),
            name,
            exe_name,
            exe_path,
            publisher: read_string(key, "Publisher"),
            version: read_string(key, "DisplayVersion"),
            icon_path,
            is_system,
        })
    }

    fn extract_exe(s: &str) -> Option<String> {
        let lower = s.to_lowercase();
        let idx = lower.find(".exe")?;
        let end = idx + 4;
        let mut start = 0usize;
        for (i, ch) in s[..end].char_indices() {
            if ch == '"' || ch == ' ' {
                start = i + 1;
                if ch == '"' {
                    // Quoted path starts after the opening quote.
                }
            }
        }
        let candidate = s[start..end].trim_matches('"').to_string();
        if candidate.to_lowercase().ends_with(".exe") && !candidate.contains(' ') {
            Some(candidate)
        } else {
            let trimmed = s[..end].trim_matches('"').to_string();
            Some(trimmed)
        }
    }

    /// Enumerate installed desktop applications. Returns an empty list only
    /// when the registry cannot be read at all.
    pub fn discover_installed() -> Vec<DiscoveredApp> {
        let mut apps = Vec::new();
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            for sam in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
                apps.extend(read_key(hive, UNINSTALL_PATH, sam.0));
            }
        }
        // De-duplicate on executable name (or display name when there is no exe).
        let mut seen = std::collections::HashSet::new();
        apps.retain(|a| {
            let key = if a.exe_name.is_empty() {
                a.name.to_lowercase()
            } else {
                a.exe_name.clone()
            };
            seen.insert(key)
        });
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        apps
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    /// Registry discovery is Windows-only. Returns an empty list.
    pub fn discover_installed() -> Vec<DiscoveredApp> {
        Vec::new()
    }
}

pub use imp::discover_installed;

/// Running processes that are not protected, as fallback app candidates.
pub fn running_user_processes() -> Vec<DiscoveredApp> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for p in crate::windows::process::list_processes() {
        if p.name.is_empty() || crate::windows::is_protected_process(&p.name, p.exe_path.as_deref()) {
            continue;
        }
        if !seen.insert(p.name.clone()) {
            continue;
        }
        let display = p
            .name
            .trim_end_matches(".exe")
            .split(['-', '_'])
            .map(|w| {
                let mut c = w.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        out.push(DiscoveredApp {
            category: classify_app(&display),
            name: display,
            exe_name: p.name.clone(),
            exe_path: p.exe_path.unwrap_or_default(),
            publisher: None,
            version: None,
            icon_path: None,
            is_system: false,
        });
    }
    out
}

/// Refresh the `applications` table from Windows discovery. Returns the total
/// number of applications known after the refresh.
pub fn refresh_installed_apps(db: &crate::database::Database) -> AppResult<usize> {
    let mut discovered = discover_installed();
    discovered.extend(running_user_processes());
    let conn = db.conn();
    for app in &discovered {
        if app.exe_name.is_empty() {
            // Keep the app as a named entry keyed by a synthetic exe name so
            // parents can still see it; it will not match any process.
            let synthetic = format!("{}.exe", crate::security::random_hex(6));
            crate::database::rules::upsert_application(
                &conn,
                &app.name,
                &app.exe_path,
                &synthetic,
                app.publisher.as_deref(),
                app.version.as_deref(),
                app.category,
                app.icon_path.as_deref(),
                app.is_system,
                false,
            )?;
            continue;
        }
        crate::database::rules::upsert_application(
            &conn,
            &app.name,
            &app.exe_path,
            &app.exe_name,
            app.publisher.as_deref(),
            app.version.as_deref(),
            app.category,
            app.icon_path.as_deref(),
            app.is_system,
            false,
        )?;
    }
    Ok(discovered.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_apps() {
        assert_eq!(classify_app("Roblox Player"), AppCategory::Games);
        assert_eq!(classify_app("Netflix"), AppCategory::Entertainment);
        assert_eq!(classify_app("Discord"), AppCategory::Communication);
        assert_eq!(classify_app("Khan Academy"), AppCategory::Education);
        assert_eq!(classify_app("Microsoft Word"), AppCategory::Productivity);
        assert_eq!(classify_app("Krita"), AppCategory::Creativity);
        assert_eq!(classify_app("Some Random Program"), AppCategory::Unknown);
        assert_eq!(classify_app("Windows Calculator"), AppCategory::Utilities);
    }
}
