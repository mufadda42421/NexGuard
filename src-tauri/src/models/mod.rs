//! Domain models shared by the desktop app, the Windows service and the
//! remote API. Plain data structures with serde support; persistence lives in
//! `database`.

pub mod activity;
pub mod family;
pub mod requests;
pub mod rules;
pub mod user;

pub use activity::*;
pub use family::*;
pub use requests::*;
pub use rules::*;
pub use user::*;

use chrono::{DateTime, Local, LocalResult, NaiveDateTime, TimeZone, Utc};

/// Current UTC time as `YYYY-MM-DDTHH:MM:SSZ` (the format stored in SQLite).
pub fn now_utc_string() -> String {
    Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Format a UTC instant the same way `now_utc_string` does.
pub fn utc_to_string(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn parse_utc(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

pub fn now_local_naive() -> NaiveDateTime {
    Local::now().naive_local()
}

/// Convert a local wall-clock time to the UTC string stored in the database.
pub fn local_to_utc_string(local: NaiveDateTime) -> String {
    let dt = match Local.from_local_datetime(&local) {
        LocalResult::Single(dt) => dt,
        LocalResult::Ambiguous(dt, _) => dt,
        LocalResult::None => return Utc.from_utc_datetime(&local).format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    };
    dt.with_timezone(&Utc).format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Convert a stored UTC string to local wall-clock time.
pub fn utc_to_local(s: &str) -> Option<NaiveDateTime> {
    parse_utc(s).map(|d| d.with_timezone(&Local).naive_local())
}

/// Parse `HH:MM` into minutes since midnight.
pub fn parse_hhmm(s: &str) -> Option<i64> {
    let (h, m) = s.trim().split_once(':')?;
    let h: i64 = h.parse().ok()?;
    let m: i64 = m.parse().ok()?;
    if !(0..24).contains(&h) || !(0..60).contains(&m) {
        return None;
    }
    Some(h * 60 + m)
}

/// Format minutes since midnight as `HH:MM`.
pub fn hhmm(minutes: i64) -> String {
    let m = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Weekday index: Monday = 0 .. Sunday = 6.
pub fn weekday_index(dt: NaiveDateTime) -> usize {
    use chrono::Datelike;
    dt.weekday().num_days_from_monday() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hhmm() {
        assert_eq!(parse_hhmm("07:30"), Some(450));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("bad"), None);
    }

    #[test]
    fn formats_hhmm() {
        assert_eq!(hhmm(450), "07:30");
        assert_eq!(hhmm(24 * 60 + 5), "00:05");
    }
}
