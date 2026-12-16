use laravel::auth::Authenticated;
use laravel::http::Created;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::projects::{
    CreateProjectInput, ListProjectsInput, ProjectDto, ProjectIndexQuery, ProjectListDto, StoreProjectRequest,
    UpdateProjectInput, UpdateProjectRequest,
};
use crate::services::projects as project_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ProjectIndexQuery>,
) -> laravel::Result<Json<ProjectListDto>> {
    let auth = principal.auth_user();
    let list = project_service::list(
        &auth,
        ListProjectsInput {
            include_archived: query.include_archived.unwrap_or(true),
        },
    )
    .await?;

    Ok(Json(list))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
) -> laravel::Result<Json<ProjectDto>> {
    let project_id = parse_uuid(&project)?;
    let auth = principal.auth_user();

    Ok(Json(project_service::get(&auth, project_id).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreProjectRequest>,
) -> laravel::Result<Created<ProjectDto>> {
    let auth = principal.auth_user();

    Ok(Created(
        project_service::create(&auth, CreateProjectInput::from(request)).await?,
    ))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
    Valid(request): Valid<UpdateProjectRequest>,
) -> laravel::Result<Json<ProjectDto>> {
    let project_id = parse_uuid(&project)?;
    let auth = principal.auth_user();

    Ok(Json(
        project_service::update(&auth, project_id, UpdateProjectInput::from(request)).await?,
    ))
}

pub async fn archive(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
) -> laravel::Result<Json<ProjectDto>> {
    set_archived(principal, &project, true).await
}

pub async fn unarchive(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
) -> laravel::Result<Json<ProjectDto>> {
    set_archived(principal, &project, false).await
}

async fn set_archived(principal: Principal, project: &str, archived: bool) -> laravel::Result<Json<ProjectDto>> {
    let project_id = parse_uuid(project)?;
    let auth = principal.auth_user();

    Ok(Json(project_service::set_archived(&auth, project_id, archived).await?))
}
