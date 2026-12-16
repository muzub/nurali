use laravel::str::Uuid;
use serde::Serialize;

use crate::auth::Principal;

#[derive(Debug, Clone, Serialize)]
pub struct AuthUserDto {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    pub workspace_id: Uuid,
    pub workspace_name: String,
    pub role_id: String,
    pub permissions: Vec<String>,
}

impl From<&Principal> for AuthUserDto {
    fn from(principal: &Principal) -> Self {
        Self {
            id: principal.user.id,
            email: principal.user.email.clone(),
            name: principal.user.name.clone(),
            workspace_id: principal.workspace_id,
            workspace_name: principal.workspace_name.clone(),
            role_id: principal.role_id.clone(),
            permissions: principal.permissions.clone(),
        }
    }
}
