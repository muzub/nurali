use laravel::db;
use laravel::model::{create, update};
use laravel::str::Uuid;

use crate::auth::{AuthUser, PERM_CREATE, PERM_SETTINGS};
use crate::dto::projects::{
    CreateProjectInput, ListProjectsInput, ProjectAbilitiesDto, ProjectDto, ProjectListDto, UpdateProjectInput,
};
use crate::models::Project;
use crate::support::AppError;

pub const DEFAULT_PROJECT_COLOR: &str = "#10b981";

pub async fn list(auth: &AuthUser, input: ListProjectsInput) -> Result<ProjectListDto, AppError> {
    let mut query = Project::query().filter(Project::workspace_id.eq(auth.workspace_id));

    if !auth.has_all_projects() {
        query = query.filter(Project::id.is_in(auth.assigned_project_ids.clone()));
    }
    if !input.include_archived {
        query = query.filter(Project::is_archived.eq(false));
    }

    let projects = query
        .order_by(Project::created_at.asc())
        .order_by(Project::id.asc())
        .get()
        .await?;

    Ok(ProjectListDto {
        projects: projects.into_iter().map(ProjectDto::from).collect(),
    })
}

pub async fn get(auth: &AuthUser, project_id: Uuid) -> Result<ProjectDto, AppError> {
    let project = find_accessible_project(auth, project_id).await?;

    Ok(ProjectDto::from(project))
}

pub async fn create(auth: &AuthUser, input: CreateProjectInput) -> Result<ProjectDto, AppError> {
    if !auth.has_permission(PERM_CREATE) {
        return Err(AppError::Forbidden);
    }

    let name = normalize_name(&input.name)?;
    let description = normalize_description(input.description.as_deref())?;
    let color = normalize_color(input.color.as_deref())?;
    let workspace_id = auth.workspace_id;
    let creator_id = auth.id;

    let project = db::transaction(async |_| {
        let project = create!(Project {
            workspace_id,
            name: &name,
            description: &description,
            color: &color,
            is_archived: false,
        })
        .await?;

        let project_id = project.id;
        db::query!(
            "INSERT INTO project_memberships (project_id, user_id, workspace_id)
             VALUES ({project_id}, {creator_id}, {workspace_id})"
        )
        .insert()
        .await?;

        Ok(project)
    })
    .await?;

    Ok(ProjectDto::from(project))
}

pub async fn update(auth: &AuthUser, project_id: Uuid, input: UpdateProjectInput) -> Result<ProjectDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let mut project = find_accessible_project(auth, project_id).await?;

    let name = normalize_name(&input.name)?;
    let description = normalize_description(input.description.as_deref())?;
    let color = normalize_color(input.color.as_deref())?;

    update!(project {
        name: &name,
        description: &description,
        color: &color,
    })
    .await?;

    Ok(ProjectDto::from(project))
}

pub async fn set_archived(auth: &AuthUser, project_id: Uuid, archived: bool) -> Result<ProjectDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let mut project = find_accessible_project(auth, project_id).await?;
    update!(project { is_archived: archived }).await?;

    Ok(ProjectDto::from(project))
}

pub fn abilities(auth: &AuthUser) -> ProjectAbilitiesDto {
    let update = auth.has_permission(PERM_SETTINGS);

    ProjectAbilitiesDto {
        create: auth.has_permission(PERM_CREATE),
        update,
        archive: update,
    }
}

async fn find_accessible_project(auth: &AuthUser, project_id: Uuid) -> Result<Project, AppError> {
    let project = Project::query()
        .filter(Project::workspace_id.eq(auth.workspace_id))
        .filter(Project::id.eq(project_id))
        .first()
        .await?
        .ok_or(AppError::ProjectNotFound)?;

    if !auth.can_access_project(project.id) {
        return Err(AppError::Forbidden);
    }

    Ok(project)
}

fn normalize_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();

    if name.is_empty() {
        return Err(AppError::Validation {
            field: "name",
            message: "project name is required".to_owned(),
        });
    }
    if name.chars().count() > 255 {
        return Err(AppError::Validation {
            field: "name",
            message: "project name may not be greater than 255 characters".to_owned(),
        });
    }

    Ok(name.to_owned())
}

fn normalize_description(raw: Option<&str>) -> Result<String, AppError> {
    let description = raw.unwrap_or_default().trim();

    if description.chars().count() > 1000 {
        return Err(AppError::Validation {
            field: "description",
            message: "description may not be greater than 1000 characters".to_owned(),
        });
    }

    Ok(description.to_owned())
}

fn normalize_color(raw: Option<&str>) -> Result<String, AppError> {
    let color = raw.unwrap_or_default().trim();

    if color.is_empty() {
        return Ok(DEFAULT_PROJECT_COLOR.to_owned());
    }
    if !is_hex_color(color) {
        return Err(AppError::Validation {
            field: "color",
            message: "color must be a hex color such as #10b981".to_owned(),
        });
    }

    Ok(color.to_owned())
}

fn is_hex_color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].chars().all(|character| character.is_ascii_hexdigit())
}
