use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoleDto {
    pub id: String,
    pub workspace_id: Option<Uuid>,
    pub name: String,
    pub description: String,
    pub is_builtin: bool,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PermissionDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoleListDto {
    pub roles: Vec<RoleDto>,
    pub permission_catalog: Vec<PermissionDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RoleAbilitiesDto {
    pub manage: bool,
}

#[derive(Debug, Clone)]
pub struct CreateRoleInput {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateRoleInput {
    pub name: String,
    pub description: Option<String>,
    pub permissions: Vec<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRoleRequest {
    #[validate(max_length(64))]
    pub id: Option<String>,
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    pub permissions: Option<Vec<String>>,
}

impl From<StoreRoleRequest> for CreateRoleInput {
    fn from(request: StoreRoleRequest) -> Self {
        Self {
            id: request.id.unwrap_or_default(),
            name: request.name.unwrap_or_default(),
            description: request.description,
            permissions: request.permissions.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateRoleRequest {
    #[validate(max_length(100))]
    pub name: Option<String>,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    pub permissions: Option<Vec<String>>,
}

impl From<UpdateRoleRequest> for UpdateRoleInput {
    fn from(request: UpdateRoleRequest) -> Self {
        Self {
            name: request.name.unwrap_or_default(),
            description: request.description,
            permissions: request.permissions.unwrap_or_default(),
        }
    }
}
