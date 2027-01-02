use rusqlite::Row;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Parent,
    Child,
    Service,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Parent => "parent",
            Role::Child => "child",
            Role::Service => "service",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "parent" => Some(Role::Parent),
            "child" => Some(Role::Child),
            "service" => Some(Role::Service),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    /// Argon2id PHC string. Never serialized to the frontend.
    #[serde(skip)]
    pub password_hash: String,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

impl User {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        let role: String = row.get("role")?;
        Ok(User {
            id: row.get("id")?,
            username: row.get("username")?,
            display_name: row.get("display_name")?,
            role: Role::parse(&role).unwrap_or(Role::Child),
            password_hash: row.get("password_hash")?,
            created_at: row.get("created_at")?,
            last_login_at: row.get("last_login_at")?,
        })
    }
}

/// An authenticated desktop session. Tokens are random 256-bit values; only
/// the SHA-256 hash of a token is stored in the database.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub user_id: i64,
    pub role: Role,
    /// Set when a child is signed in on the child interface.
    pub child_profile_id: Option<i64>,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: i64,
    pub name: String,
    pub os_version: Option<String>,
    /// Shared secret used by the service and the remote API. Not serialized.
    #[serde(skip)]
    pub device_key: String,
    pub is_primary: bool,
    pub last_seen_at: Option<String>,
    pub service_version: Option<String>,
    pub protection_enabled: bool,
    pub created_at: String,
    /// Local-only runtime status filled by the service.
    #[serde(default)]
    pub service_running: bool,
    #[serde(default)]
    pub heartbeat_age_secs: Option<i64>,
}

impl Device {
    pub fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Device {
            id: row.get("id")?,
            name: row.get("name")?,
            os_version: row.get("os_version")?,
            device_key: row.get("device_key")?,
            is_primary: row.get("is_primary")?,
            last_seen_at: row.get("last_seen_at")?,
            service_version: row.get("service_version")?,
            protection_enabled: row.get("protection_enabled")?,
            created_at: row.get("created_at")?,
            service_running: false,
            heartbeat_age_secs: None,
        })
    }
}
