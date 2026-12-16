mod api_tokens;
pub mod permissions;
mod principal;
mod provider;

pub use api_tokens::ApiTokens;
pub use permissions::{
    PERM_APPROVE, PERM_CHECKIN, PERM_CREATE, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, PERM_EXPORT,
    PERM_FEATURES, PERM_MASTER, PERM_PUBLISH, PERM_RESPONSES, PERM_SENSITIVE, PERM_SETTINGS, PERM_USERS,
    PERMISSION_CATALOG, canonical_permission,
};
pub use principal::Principal;
pub use provider::NuralinkUsers;

use laravel::str::Uuid;

pub const ROLE_SUPER_ADMIN: &str = "super_admin";
pub const ROLE_ADMIN: &str = "admin";

/// Transport-neutral identity handed to services and policies.
///
/// It carries no session, cookie, or HTTP types so a future stateless mobile API can reuse the
/// exact same authorization rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub role_id: String,
    pub permissions: Vec<String>,
    pub assigned_project_ids: Vec<Uuid>,
}

impl AuthUser {
    pub fn has_permission(&self, permission: &str) -> bool {
        self.role_id == ROLE_SUPER_ADMIN
            || self
                .permissions
                .iter()
                .any(|granted| granted.eq_ignore_ascii_case(permission))
    }

    pub fn has_all_projects(&self) -> bool {
        matches!(self.role_id.as_str(), ROLE_SUPER_ADMIN | ROLE_ADMIN)
    }

    pub fn can_access_project(&self, project_id: Uuid) -> bool {
        self.has_all_projects() || self.assigned_project_ids.contains(&project_id)
    }
}
