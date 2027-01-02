use rusqlite::Row;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestKind {
    /// Extra time taken from the child's App Time Bank.
    ExtraTime,
    /// Urgent short unlock that does not need the time bank.
    EmergencyTime,
    UnblockApp,
    UnblockWebsite,
    HomeworkPause,
}

impl RequestKind {
    pub fn as_str(self) -> &'static str {
        match self {
            RequestKind::ExtraTime => "extra_time",
            RequestKind::EmergencyTime => "emergency_time",
            RequestKind::UnblockApp => "unblock_app",
            RequestKind::UnblockWebsite => "unblock_website",
            RequestKind::HomeworkPause => "homework_pause",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "extra_time" => Some(RequestKind::ExtraTime),
            "emergency_time" => Some(RequestKind::EmergencyTime),
            "unblock_app" => Some(RequestKind::UnblockApp),
            "unblock_website" => Some(RequestKind::UnblockWebsite),
            "homework_pause" => Some(RequestKind::HomeworkPause),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RequestStatus {
    Pending,
    Approved,
    Denied,
    Expired,
}

impl RequestStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RequestStatus::Pending => "pending",
            RequestStatus::Approved => "approved",
            RequestStatus::Denied => "denied",
            RequestStatus::Expired => "expired",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pending" => Some(RequestStatus::Pending),
            "approved" => Some(RequestStatus::Approved),
            "denied" => Some(RequestStatus::Denied),
            "expired" => Some(RequestStatus::Expired),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionRequest {
    pub id: i64,
    pub child_id: i64,
    pub kind: RequestKind,
    pub message: Option<String>,
    pub amount_minutes: i64,
    /// App exe name or website domain the request refers to.
    pub target: Option<String>,
    pub status: RequestStatus,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub decided_by: Option<i64>,
    /// When an approved grant stops being valid.
    pub expires_at: Option<String>,
    #[serde(default)]
    pub child_name: String,
}

impl PermissionRequest {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        let status: String = row.get("status")?;
        Ok(PermissionRequest {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            kind: RequestKind::parse(&kind).unwrap_or(RequestKind::ExtraTime),
            message: row.get("message")?,
            amount_minutes: row.get("amount_minutes")?,
            target: row.get("target")?,
            status: RequestStatus::parse(&status).unwrap_or(RequestStatus::Pending),
            created_at: row.get("created_at")?,
            decided_at: row.get("decided_at")?,
            decided_by: row.get("decided_by")?,
            expires_at: row.get("expires_at")?,
            child_name: row.get("child_name").unwrap_or_default(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    Request,
    LimitWarning,
    Tamper,
    ServiceDown,
    UsbDevice,
    SoftwareInstall,
    Homework,
    System,
    Summary,
}

impl NotificationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            NotificationKind::Request => "request",
            NotificationKind::LimitWarning => "limit_warning",
            NotificationKind::Tamper => "tamper",
            NotificationKind::ServiceDown => "service_down",
            NotificationKind::UsbDevice => "usb_device",
            NotificationKind::SoftwareInstall => "software_install",
            NotificationKind::Homework => "homework",
            NotificationKind::System => "system",
            NotificationKind::Summary => "summary",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "request" => Some(NotificationKind::Request),
            "limit_warning" => Some(NotificationKind::LimitWarning),
            "tamper" => Some(NotificationKind::Tamper),
            "service_down" => Some(NotificationKind::ServiceDown),
            "usb_device" => Some(NotificationKind::UsbDevice),
            "software_install" => Some(NotificationKind::SoftwareInstall),
            "homework" => Some(NotificationKind::Homework),
            "system" => Some(NotificationKind::System),
            "summary" => Some(NotificationKind::Summary),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: i64,
    pub child_id: Option<i64>,
    pub kind: NotificationKind,
    pub title: String,
    pub body: String,
    /// "info" | "warning" | "critical" | "success"
    pub severity: String,
    pub is_read: bool,
    pub created_at: String,
    #[serde(default)]
    pub child_name: Option<String>,
}

impl Notification {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let kind: String = row.get("kind")?;
        Ok(Notification {
            id: row.get("id")?,
            child_id: row.get("child_id")?,
            kind: NotificationKind::parse(&kind).unwrap_or(NotificationKind::System),
            title: row.get("title")?,
            body: row.get("body")?,
            severity: row.get("severity")?,
            is_read: row.get("is_read")?,
            created_at: row.get("created_at")?,
            child_name: row.get("child_name").ok(),
        })
    }
}

/// Append-only audit log. Every administrative action and protection change
/// is recorded here.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: i64,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub created_at: String,
}

impl AuditEntry {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(AuditEntry {
            id: row.get("id")?,
            actor: row.get("actor")?,
            action: row.get("action")?,
            detail: row.get("detail")?,
            created_at: row.get("created_at")?,
        })
    }
}
