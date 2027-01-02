//! Authentication and session management. Passwords are Argon2id hashes,
//! session tokens are 256-bit random values and only their SHA-256 hashes are
//! stored in the database.

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::database::{self, users as repo, Database};
use crate::error::{AppError, AppResult};
use crate::models::{now_utc_string, utc_to_string, Role, Session, User};
use crate::security::rbac::{self, Permission};
use crate::security::{hash_token, password, random_hex, validation};
use crate::services::audit;

pub const SESSION_HOURS: i64 = 12;
const MAX_FAILED_ATTEMPTS: i64 = 5;
const LOCKOUT_MINUTES: i64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResult {
    /// Raw session token. Sent to the frontend once; never stored in clear.
    pub token: String,
    pub user: User,
    pub role: Role,
    pub child_profile_id: Option<i64>,
    pub expires_at: String,
}

pub fn needs_setup(db: &Database) -> AppResult<bool> {
    db.is_empty()
}

/// First-run: create the parent account. Only allowed while no user exists.
pub fn setup_parent(
    db: &Database,
    username: &str,
    display_name: &str,
    password: &str,
) -> AppResult<AuthResult> {
    if !db.is_empty()? {
        return Err(AppError::Forbidden("NexGuard is already set up".into()));
    }
    let username = validation::validate_username(username)?;
    let display_name = validation::validate_display_name(display_name)?;
    validation::validate_password(password)?;
    let hash = password::hash_password(password)?;
    let user = {
        let conn = db.conn();
        repo::create_user(&conn, &username, &display_name, Role::Parent, &hash)?
    };
    audit::record(db, &username, "parent.setup", "Parent account created");
    create_session(db, &user, None)
}

/// Log in with username and password. Locks the account for five minutes
/// after five failed attempts.
pub fn login(db: &Database, username: &str, password: &str) -> AppResult<AuthResult> {
    let username = username.trim().to_lowercase();
    // Keep the connection guard inside this block and return only the user, so
    // the mutex is released before create_session takes it again.
    let user = {
        let conn = db.conn();
        let Some((failed, locked_until)) = repo::login_state(&conn, &username)? else {
            // Same error for unknown users to avoid account enumeration.
            return Err(AppError::Auth("invalid username or password".into()));
        };
        if let Some(until) = locked_until {
            if let Some(t) = crate::models::parse_utc(&until) {
                if t > Utc::now() {
                    return Err(AppError::Auth(
                        "too many failed attempts. Try again in a few minutes".into(),
                    ));
                }
            }
        }
        let Some(user) = repo::find_user_by_username(&conn, &username)? else {
            return Err(AppError::Auth("invalid username or password".into()));
        };
        if !matches!(user.role, Role::Parent) {
            return Err(AppError::Auth("this account cannot sign in here".into()));
        }
        if password::verify_password(&user.password_hash, password) {
            repo::touch_login(&conn, user.id)?;
        } else {
            let attempts = failed + 1;
            let lock = if attempts >= MAX_FAILED_ATTEMPTS {
                Some(utc_to_string(Utc::now() + Duration::minutes(LOCKOUT_MINUTES)))
            } else {
                None
            };
            repo::set_lockout(&conn, user.id, if lock.is_some() { 0 } else { attempts }, lock.as_deref())?;
            let _ = crate::database::notifications::insert_audit(&conn, &username, "auth.login_failed", "Wrong password");
            return Err(AppError::Auth(if lock.is_some() {
                "too many failed attempts. Account locked for 5 minutes".into()
            } else {
                "invalid username or password".into()
            }));
        }
        let user = repo::find_user_by_id(&conn, user.id)?.unwrap_or(user);
        let _ = crate::database::notifications::insert_audit(&conn, &username, "auth.login", "Parent signed in");
        user
    };
    create_session(db, &user, None)
}

fn create_session(db: &Database, user: &User, child_profile_id: Option<i64>) -> AppResult<AuthResult> {
    let token = random_hex(32);
    let expires_at = utc_to_string(Utc::now() + Duration::hours(SESSION_HOURS));
    {
        let conn = db.conn();
        repo::delete_expired_sessions(&conn, &now_utc_string())?;
        let h = hash_token(&token);
        repo::create_session(&conn, &h, user.id, user.role, child_profile_id, &expires_at)?;
    }
    Ok(AuthResult {
        token,
        user: user.clone(),
        role: user.role,
        child_profile_id,
        expires_at,
    })
}

/// Validate a session token and return the session.
pub fn authenticate(db: &Database, token: &str) -> AppResult<Session> {
    if token.trim().is_empty() {
        return Err(AppError::Auth("not signed in".into()));
    }
    let conn = db.conn();
    let hash = hash_token(token);
    let Some(session) = repo::find_session(&conn, &hash)? else {
        return Err(AppError::Auth("session is not valid".into()));
    };
    let expired = crate::models::parse_utc(&session.expires_at)
        .map(|t| t <= Utc::now())
        .unwrap_or(true);
    if expired {
        let _ = repo::delete_session(&conn, &hash);
        return Err(AppError::Auth("session expired. Sign in again".into()));
    }
    Ok(session)
}

/// Authenticate and check a permission in one step.
pub fn authorize(db: &Database, token: &str, permission: Permission) -> AppResult<Session> {
    let session = authenticate(db, token)?;
    rbac::require(session.role, permission)?;
    Ok(session)
}

pub fn logout(db: &Database, token: &str) -> AppResult<()> {
    let conn = db.conn();
    repo::delete_session(&conn, &hash_token(token))?;
    Ok(())
}

pub fn change_password(
    db: &Database,
    token: &str,
    current_password: &str,
    new_password: &str,
) -> AppResult<()> {
    let session = authorize(db, token, Permission::ChangeSettings)?;
    validation::validate_password(new_password)?;
    let user = {
        let conn = db.conn();
        database::users::find_user_by_id(&conn, session.user_id)?
            .ok_or_else(|| AppError::Auth("account no longer exists".into()))?
    };
    if !password::verify_password(&user.password_hash, current_password) {
        audit::record(db, &user.username, "auth.password_change_failed", "Wrong current password");
        return Err(AppError::Auth("current password is wrong".into()));
    }
    let hash = password::hash_password(new_password)?;
    {
        let conn = db.conn();
        repo::update_password(&conn, user.id, &hash)?;
    }
    audit::record(db, &user.username, "auth.password_change", "Parent password changed");
    Ok(())
}

/// Switch this device into the child interface for `child_id`. Requires a
/// parent session and the parent password, and binds the child to the local
/// device so the protection service enforces rules for that child here.
pub fn start_child_session(
    db: &Database,
    token: &str,
    child_id: i64,
    parent_password: &str,
) -> AppResult<AuthResult> {
    let session = authorize(db, token, Permission::ManageFamily)?;
    let parent = {
        let conn = db.conn();
        database::users::find_user_by_id(&conn, session.user_id)?
            .ok_or_else(|| AppError::Auth("account no longer exists".into()))?
    };
    if !password::verify_password(&parent.password_hash, parent_password) {
        return Err(AppError::Auth("parent password is wrong".into()));
    }
    let child = {
        let conn = db.conn();
        database::family::require_child(&conn, child_id)?
    };
    let device = devices::ensure_local_device(db)?;
    {
        let conn = db.conn();
        let mut child = child.clone();
        child.device_id = Some(device.id);
        database::family::update_child(&conn, &child)?;
        let mut child_user = parent.clone();
        child_user.id = parent.id;
        let _ = child_user;
    }
    let child_user = User {
        id: parent.id,
        username: format!("child:{}", child.id),
        display_name: child.name.clone(),
        role: Role::Child,
        password_hash: String::new(),
        created_at: parent.created_at.clone(),
        last_login_at: None,
    };
    audit::record(db, &parent.username, "child.session_start", &format!("Child mode started for {}", child.name));
    create_session(db, &child_user, Some(child.id))
}

use crate::services::devices;

/// Return the parent account that owns the family (used to re-authenticate
/// from the child interface without knowing the username).
pub fn parent_lock(db: &Database, token: &str, parent_password: &str) -> AppResult<AuthResult> {
    let session = authenticate(db, token)?;
    if !matches!(session.role, Role::Child) {
        return Err(AppError::Validation("not in child mode".into()));
    }
    let parent = {
        let conn = db.conn();
        conn.query_row(
            "SELECT * FROM users WHERE role = 'parent' ORDER BY id LIMIT 1",
            [],
            crate::models::User::from_row,
        )
        .map_err(|_| AppError::Internal("parent account missing".into()))?
    };
    if !password::verify_password(&parent.password_hash, parent_password) {
        audit::record(db, "child-ui", "auth.parent_unlock_failed", "Wrong parent password");
        return Err(AppError::Auth("parent password is wrong".into()));
    }
    audit::record(db, &parent.username, "auth.parent_unlock", "Parent unlocked the child interface");
    create_session(db, &parent, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_returns_a_session_and_rejects_a_wrong_password() {
        let db = Database::open_in_memory().unwrap();
        setup_parent(&db, "parent", "Parent", "Password1").unwrap();
        let ok = login(&db, "parent", "Password1").unwrap();
        assert!(matches!(ok.role, Role::Parent));
        assert!(!ok.token.is_empty());
        assert!(login(&db, "parent", "WrongPass1").is_err());
    }
}
