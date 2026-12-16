use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::Sometimes;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceUserDto {
    pub id: Uuid,
    pub email: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    pub color: String,
    pub role_id: String,
    pub role_name: String,
    pub is_active: bool,
    pub joined_at: Timestamp,
    pub project_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceUserListDto {
    pub users: Vec<WorkspaceUserDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceUserAbilitiesDto {
    pub create: bool,
    pub update: bool,
}

#[derive(Debug, Clone)]
pub struct CreateWorkspaceUserInput {
    pub email: String,
    pub name: String,
    pub phone: Option<String>,
    pub color: Option<String>,
    pub role_id: String,
    pub password: Option<String>,
    pub project_ids: Vec<Uuid>,
}

#[derive(Debug, Clone)]
pub struct UpdateWorkspaceUserInput {
    pub name: Option<String>,
    pub phone: Option<String>,
    pub color: Option<String>,
    pub role_id: Option<String>,
    pub is_active: Option<bool>,
    pub project_ids: Option<Vec<Uuid>>,
    pub password: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreWorkspaceUserRequest {
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(64))]
    pub phone: Option<String>,
    #[validate(max_length(32))]
    pub color: Option<String>,
    #[validate(required, max_length(64))]
    pub role_id: String,
    pub password: Option<String>,
    pub project_ids: Option<Vec<Uuid>>,
}

impl From<StoreWorkspaceUserRequest> for CreateWorkspaceUserInput {
    fn from(request: StoreWorkspaceUserRequest) -> Self {
        Self {
            email: request.email,
            name: request.name,
            phone: request.phone,
            color: request.color,
            role_id: request.role_id,
            password: request.password,
            project_ids: request.project_ids.unwrap_or_default(),
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateWorkspaceUserRequest {
    #[validate(max_length(255))]
    pub name: Sometimes<Option<String>>,
    #[validate(max_length(64))]
    pub phone: Sometimes<Option<String>>,
    #[validate(max_length(32))]
    pub color: Sometimes<Option<String>>,
    #[validate(max_length(64))]
    pub role_id: Sometimes<Option<String>>,
    pub is_active: Option<bool>,
    pub project_ids: Option<Vec<Uuid>>,
    pub password: Option<String>,
}

fn present_or_clear(value: Sometimes<Option<String>>) -> Option<String> {
    match value {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(value.unwrap_or_default()),
    }
}

impl From<UpdateWorkspaceUserRequest> for UpdateWorkspaceUserInput {
    fn from(request: UpdateWorkspaceUserRequest) -> Self {
        Self {
            name: present_or_clear(request.name),
            phone: present_or_clear(request.phone),
            color: present_or_clear(request.color),
            role_id: present_or_clear(request.role_id),
            is_active: request.is_active,
            project_ids: request.project_ids,
            password: request.password,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct SetWorkspaceUserPasswordRequest {
    #[validate(required)]
    pub password: String,
}
