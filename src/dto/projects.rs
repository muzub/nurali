use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Project;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub name: String,
    pub description: String,
    pub color: String,
    pub is_archived: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<Project> for ProjectDto {
    fn from(project: Project) -> Self {
        Self {
            id: project.id,
            workspace_id: project.workspace_id,
            name: project.name,
            description: project.description,
            color: project.color,
            is_archived: project.is_archived,
            created_at: project.created_at,
            updated_at: project.updated_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectListDto {
    pub projects: Vec<ProjectDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectAbilitiesDto {
    pub create: bool,
    pub update: bool,
    pub archive: bool,
}

#[derive(Debug, Clone)]
pub struct CreateProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct ListProjectsInput {
    pub include_archived: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreProjectRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(max_length(32))]
    pub color: Option<String>,
}

impl From<StoreProjectRequest> for CreateProjectInput {
    fn from(request: StoreProjectRequest) -> Self {
        Self {
            name: request.name,
            description: request.description,
            color: request.color,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateProjectRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(max_length(32))]
    pub color: Option<String>,
}

impl From<UpdateProjectRequest> for UpdateProjectInput {
    fn from(request: UpdateProjectRequest) -> Self {
        Self {
            name: request.name,
            description: request.description,
            color: request.color,
        }
    }
}

#[laravel::query]
pub struct ProjectIndexQuery {
    pub include_archived: Option<bool>,
}
