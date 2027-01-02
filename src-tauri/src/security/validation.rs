//! Input validation. Every value that reaches the database or Windows APIs
//! passes through one of these functions.

use crate::error::{AppError, AppResult};

pub fn validate_username(name: &str) -> AppResult<String> {
    let name = name.trim();
    if !(3..=32).contains(&name.len()) {
        return Err(AppError::Validation("username must be 3-32 characters".into()));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(AppError::Validation(
            "username may only contain letters, digits, '.', '_' and '-'".into(),
        ));
    }
    Ok(name.to_lowercase())
}

pub fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < 8 {
        return Err(AppError::Validation("password must be at least 8 characters".into()));
    }
    if password.len() > 128 {
        return Err(AppError::Validation("password must be at most 128 characters".into()));
    }
    if !password.chars().any(|c| c.is_alphabetic()) || !password.chars().any(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation(
            "password must contain at least one letter and one digit".into(),
        ));
    }
    Ok(())
}

pub fn sanitize_text(input: &str, max_len: usize) -> String {
    input
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max_len)
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn validate_display_name(name: &str) -> AppResult<String> {
    let name = sanitize_text(name, 40);
    if name.is_empty() {
        return Err(AppError::Validation("name must not be empty".into()));
    }
    Ok(name)
}

pub fn validate_minutes(value: i64, max: i64, field: &str) -> AppResult<i64> {
    if !(0..=max).contains(&value) {
        return Err(AppError::Validation(format!(
            "{field} must be between 0 and {max} minutes"
        )));
    }
    Ok(value)
}

pub fn validate_hhmm(value: &str, field: &str) -> AppResult<String> {
    match crate::models::parse_hhmm(value) {
        Some(m) if (0..24 * 60).contains(&m) => Ok(crate::models::hhmm(m)),
        _ => Err(AppError::Validation(format!("{field} must use HH:MM (00:00-23:59)"))),
    }
}

/// Normalize a website pattern: lower-case, no scheme, no path, optional
/// leading `*.` wildcard for subdomains.
pub fn normalize_domain(input: &str) -> AppResult<String> {
    let mut s = input.trim().to_lowercase();
    for scheme in ["http://", "https://", "ftp://", "www."] {
        if let Some(rest) = s.strip_prefix(scheme) {
            s = rest.to_string();
        }
    }
    if let Some(idx) = s.find('/') {
        s.truncate(idx);
    }
    if let Some(idx) = s.find(':') {
        s.truncate(idx);
    }
    let s = s.trim_end_matches('.').to_string();
    if s.is_empty() || s.len() > 253 {
        return Err(AppError::Validation("invalid website domain".into()));
    }
    let core = s.strip_prefix("*.").unwrap_or(&s);
    if core.is_empty() || !core.contains('.') {
        return Err(AppError::Validation(
            "domain must contain a dot, for example example.com".into(),
        ));
    }
    if !core
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        || core.starts_with('.')
        || core.ends_with('.')
        || core.contains("..")
    {
        return Err(AppError::Validation("invalid website domain".into()));
    }
    Ok(s)
}

/// Validate a `HH:MM-HH:MM` window.
pub fn validate_window(input: &str) -> AppResult<String> {
    let (a, b) = input
        .split_once('-')
        .ok_or_else(|| AppError::Validation("window must look like 08:00-20:00".into()))?;
    let start = validate_hhmm(a.trim(), "window start")?;
    let end = validate_hhmm(b.trim(), "window end")?;
    if start == end {
        return Err(AppError::Validation("window start and end must differ".into()));
    }
    Ok(format!("{start}-{end}"))
}

/// Validate a days mask (bits 0..6 = Monday..Sunday).
pub fn validate_days_mask(mask: i64) -> AppResult<i64> {
    if !(1..=127).contains(&mask) {
        return Err(AppError::Validation("select at least one day of the week".into()));
    }
    Ok(mask)
}

/// Validate an executable name such as `chrome.exe`.
pub fn validate_exe_name(name: &str) -> AppResult<String> {
    let n = name.trim().to_lowercase();
    if n.is_empty()
        || n.len() > 120
        || !n.ends_with(".exe")
        || !n
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._- ".contains(c))
    {
        return Err(AppError::Validation("invalid executable name".into()));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains() {
        assert_eq!(normalize_domain("https://www.Example.com/path?x=1").unwrap(), "example.com");
        assert_eq!(normalize_domain("*.roblox.com").unwrap(), "*.roblox.com");
        assert!(normalize_domain("localhost").is_err());
        assert!(normalize_domain("bad domain.com").is_err());
    }

    #[test]
    fn windows_and_masks() {
        assert_eq!(validate_window("08:00-20:00").unwrap(), "08:00-20:00");
        assert!(validate_window("20:00-20:00").is_err());
        assert!(validate_days_mask(0).is_err());
        assert!(validate_days_mask(127).is_ok());
    }

    #[test]
    fn passwords() {
        assert!(validate_password("abc").is_err());
        assert!(validate_password("abcdefghij").is_err());
        assert!(validate_password("abcdefgh1").is_ok());
    }
}
