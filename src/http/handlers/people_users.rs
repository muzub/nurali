use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::projects::ListProjectsInput;
use crate::dto::workspace_users::{
    CreateWorkspaceUserInput, StoreWorkspaceUserRequest, UpdateWorkspaceUserInput, UpdateWorkspaceUserRequest,
};
use crate::services::{projects as project_service, roles as role_service, workspace_users as user_service};
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let users = user_service::list(&auth).await?;
    let roles = role_service::list(&auth).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = user_service::abilities(&auth);

    Ok(inertia::render(
        "People/Users",
        props! {
            users => users.users,
            roles => roles.roles,
            projects => projects.projects,
            abilities,
        },
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreWorkspaceUserRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    user_service::create(&auth, CreateWorkspaceUserInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "User created.")?;

    Ok(redirect!(index))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(user): Params<String>,
    Valid(request): Valid<UpdateWorkspaceUserRequest>,
) -> laravel::Result<Redirect> {
    let user_id = parse_uuid(&user)?;
    let auth = principal.auth_user();
    user_service::update(&auth, user_id, UpdateWorkspaceUserInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "User updated.")?;

    Ok(redirect!(index))
}
