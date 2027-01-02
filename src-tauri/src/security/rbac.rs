//! Role based access control. Every service function that changes data takes
//! the caller's role and checks it here.

use crate::error::{AppError, AppResult};
use crate::models::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Manage child profiles, devices and schedules.
    ManageFamily,
    /// Change app, website and screen-time rules.
    EditRules,
    /// Read activity reports for any child.
    ViewReports,
    /// Approve or deny child requests.
    ApproveRequests,
    /// Change parent password and global settings.
    ChangeSettings,
    /// Install, repair or remove the protection service.
    ControlService,
    /// View own status, own allowed apps, own schedule.
    ViewOwnStatus,
    /// Ask for extra time, unblock requests.
    CreateRequest,
    /// Record activity (used by the Windows service).
    RecordActivity,
}

pub fn is_allowed(role: Role, permission: Permission) -> bool {
    use Permission::*;
    match role {
        Role::Parent => matches!(
            permission,
            ManageFamily
                | EditRules
                | ViewReports
                | ApproveRequests
                | ChangeSettings
                | ControlService
                | ViewOwnStatus
        ),
        Role::Child => matches!(permission, ViewOwnStatus | CreateRequest),
        Role::Service => matches!(permission, RecordActivity | ViewOwnStatus),
    }
}

pub fn require(role: Role, permission: Permission) -> AppResult<()> {
    if is_allowed(role, permission) {
        Ok(())
    } else {
        Err(AppError::Forbidden(format!(
            "role '{}' is not allowed to perform '{}'",
            role.as_str(),
            permission.as_str()
        )))
    }
}

impl Permission {
    pub fn as_str(self) -> &'static str {
        match self {
            Permission::ManageFamily => "manage_family",
            Permission::EditRules => "edit_rules",
            Permission::ViewReports => "view_reports",
            Permission::ApproveRequests => "approve_requests",
            Permission::ChangeSettings => "change_settings",
            Permission::ControlService => "control_service",
            Permission::ViewOwnStatus => "view_own_status",
            Permission::CreateRequest => "create_request",
            Permission::RecordActivity => "record_activity",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_cannot_edit_rules() {
        assert!(require(Role::Child, Permission::EditRules).is_err());
        assert!(require(Role::Child, Permission::CreateRequest).is_ok());
        assert!(require(Role::Parent, Permission::EditRules).is_ok());
        assert!(require(Role::Service, Permission::ViewReports).is_err());
        assert!(require(Role::Service, Permission::RecordActivity).is_ok());
    }
}
