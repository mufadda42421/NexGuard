//! Application blocking through Windows Defender Firewall outbound rules.
//!
//! Used as a second enforcement layer next to process termination: a blocked
//! application that is restarted again and again is also denied network
//! access, and network-based apps cannot bypass the block.

use std::path::Path;

use crate::error::AppResult;

/// Apply outbound block rules so exactly `blocked_exe_paths` are blocked.
/// Returns the number of active NexGuard rules after the sync.
pub fn sync_blocked_executables(data_dir: &Path, blocked_exe_paths: &[String]) -> AppResult<usize> {
    let state_file = data_dir.join("firewall_rules.txt");
    let previous: Vec<String> = std::fs::read_to_string(&state_file)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    let wanted: Vec<String> = blocked_exe_paths
        .iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty() && Path::new(p).is_absolute())
        .collect();

    // Remove rules that are no longer needed.
    for old in &previous {
        if !wanted.contains(old) {
            run_netsh(&["advfirewall", "firewall", "delete", "rule", &rule_name(old)]);
        }
    }
    // Add missing rules.
    for path in &wanted {
        if !previous.contains(path) {
            let name = rule_name(path);
            run_netsh(&[
                "advfirewall",
                "firewall",
                "add",
                "rule",
                &format!("name={name}"),
                "dir=out",
                &format!("program={path}"),
                "action=block",
                "enable=yes",
                "profile=any",
            ]);
        }
    }
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(&state_file, wanted.join("\n"))?;
    Ok(wanted.len())
}

fn rule_name(exe_path: &str) -> String {
    let base = exe_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_path)
        .to_lowercase();
    format!("NexGuard Block {base}")
}

#[cfg(windows)]
fn run_netsh(args: &[&str]) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("netsh")
        .args(args)
        .creation_flags(0x0800_0000)
        .output();
}

#[cfg(not(windows))]
fn run_netsh(_args: &[&str]) {
    // No Windows Firewall outside Windows. `firewall_rules.txt` still records
    // what would have been applied, which is useful for diagnostics.
}

/// Remove all NexGuard firewall rules (uninstall / recovery).
pub fn clear(data_dir: &Path) -> AppResult<()> {
    let state_file = data_dir.join("firewall_rules.txt");
    let previous: Vec<String> = std::fs::read_to_string(&state_file)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    for old in previous {
        run_netsh(&["advfirewall", "firewall", "delete", "rule", &rule_name(&old)]);
    }
    let _ = std::fs::remove_file(state_file);
    Ok(())
}
