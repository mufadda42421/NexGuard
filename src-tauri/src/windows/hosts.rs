//! Website filtering at system level through the Windows hosts file and DNS
//! cache flush. Works for every browser because name resolution is shared by
//! the whole operating system.
//!
//! Limitations (documented in the README): the hosts file cannot filter by
//! HTTPS path or page content, does not apply to browsers with a built-in
//! DNS-over-HTTPS resolver that bypasses the OS resolver, and applies to the
//! whole device rather than per child profile.

use std::path::PathBuf;

use crate::error::AppResult;

pub const BLOCK_BEGIN: &str = "# NEXGUARD-BLOCK-BEGIN";
pub const BLOCK_END: &str = "# NEXGUARD-BLOCK-END";

pub fn hosts_path() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(root) = std::env::var("SystemRoot") {
            return PathBuf::from(root).join("System32\\drivers\\etc\\hosts");
        }
        PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts")
    }
    #[cfg(not(windows))]
    {
        crate::database::default_data_dir().join("hosts.preview")
    }
}

/// Merge the NexGuard block into the existing hosts file content, keeping all
/// other lines exactly as they were.
pub fn merge_hosts(existing: &str, block_body: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed == BLOCK_BEGIN {
            skipping = true;
            continue;
        }
        if trimmed == BLOCK_END {
            skipping = false;
            continue;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    let body = block_body.trim_end();
    if !body.is_empty() {
        out.push_str(BLOCK_BEGIN);
        out.push('\n');
        out.push_str(body);
        out.push('\n');
        out.push_str(BLOCK_END);
        out.push('\n');
    }
    out
}

/// Write the block to the hosts file. Returns the number of entries written.
pub fn apply(block_body: &str) -> AppResult<usize> {
    let path = hosts_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let merged = merge_hosts(&existing, block_body);
    let changed = merged != existing;
    if changed {
        std::fs::write(&path, merged)?;
        flush_dns();
    }
    Ok(block_body.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count())
}

/// Remove the NexGuard block from the hosts file.
pub fn clear() -> AppResult<()> {
    let path = hosts_path();
    if !path.exists() {
        return Ok(());
    }
    let existing = std::fs::read_to_string(&path)?;
    if !existing.contains(BLOCK_BEGIN) {
        return Ok(());
    }
    let merged = merge_hosts(&existing, "");
    std::fs::write(&path, merged)?;
    flush_dns();
    Ok(())
}

/// Flush the Windows DNS resolver cache so hosts changes apply immediately.
pub fn flush_dns() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("ipconfig")
            .arg("/flushdns")
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_is_idempotent_and_preserves_lines() {
        let existing = "127.0.0.1 localhost\n# my comment\n";
        let block = "0.0.0.0 example.com\n0.0.0.0 games.example.org";
        let once = merge_hosts(existing, block);
        assert!(once.contains("127.0.0.1 localhost"));
        assert!(once.contains(BLOCK_BEGIN));
        assert!(once.contains("0.0.0.0 example.com"));
        let twice = merge_hosts(&once, block);
        assert_eq!(once, twice);
        assert_eq!(once.matches(BLOCK_BEGIN).count(), 1);

        let cleared = merge_hosts(&once, "");
        assert!(!cleared.contains("example.com"));
        assert!(cleared.contains("127.0.0.1 localhost"));
    }
}
