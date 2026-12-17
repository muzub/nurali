use laravel::auth::Authenticatable;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::str::Uuid;

use crate::auth::AuthUser;
use crate::models::User;

/// Framework-facing session identity. It adapts the persisted user, membership, and role into
/// the neutral [`AuthUser`] that services and policies consume.
#[derive(Clone)]
pub struct Principal {
    pub user: User,
    pub workspace_id: Uuid,
    pub workspace_name: String,
    pub role_id: String,
    pub permissions: Vec<String>,
    pub assigned_project_ids: Vec<Uuid>,
    pub password: Option<PasswordHash>,
    pub remember_token: Option<String>,
}

impl Principal {
    pub fn auth_user(&self) -> AuthUser {
        AuthUser {
            id: self.user.id,
            workspace_id: self.workspace_id,
            role_id: self.role_id.clone(),
            permissions: self.permissions.clone(),
            assigned_project_ids: self.assigned_project_ids.clone(),
        }
    }
}

impl Authenticatable for Principal {
    type Id = Uuid;

    fn auth_id(&self) -> Self::Id {
        self.user.id
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        self.password.as_ref()
    }

    fn remember_token(&self) -> Option<&str> {
        self.remember_token.as_deref()
    }
}

impl From<&Principal> for Address {
    fn from(principal: &Principal) -> Self {
        Address::new(&principal.user.email).with_name(&principal.user.name)
    }
}
