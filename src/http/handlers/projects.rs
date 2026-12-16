use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::projects::{
    CreateProjectInput, ListProjectsInput, ProjectIndexQuery, StoreProjectRequest, UpdateProjectInput,
    UpdateProjectRequest,
};
use crate::services::projects as project_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

#[laravel::auth::page(home)]
pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ProjectIndexQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = project_service::list(
        &auth,
        ListProjectsInput {
            include_archived: query.include_archived.unwrap_or(true),
        },
    )
    .await?;
    let abilities = project_service::abilities(&auth);

    Ok(inertia::render(
        "Projects/Index",
        props! {
            projects => list.projects,
            abilities,
        },
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreProjectRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    project_service::create(&auth, CreateProjectInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Project created.")?;

    Ok(redirect!(index))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
    Valid(request): Valid<UpdateProjectRequest>,
) -> laravel::Result<Redirect> {
    let project_id = parse_uuid(&project)?;
    let auth = principal.auth_user();
    project_service::update(&auth, project_id, UpdateProjectInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Project updated.")?;

    Ok(redirect!(index))
}
