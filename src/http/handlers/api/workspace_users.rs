use laravel::auth::Authenticated;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::workspace_users::{
    CreateWorkspaceUserInput, SetWorkspaceUserPasswordRequest, StoreWorkspaceUserRequest, UpdateWorkspaceUserInput,
    UpdateWorkspaceUserRequest, WorkspaceUserDto, WorkspaceUserListDto,
};
use crate::services::workspace_users as user_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<WorkspaceUserListDto>> {
    let auth = principal.auth_user();

    Ok(Json(user_service::list(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreWorkspaceUserRequest>,
) -> laravel::Result<Created<WorkspaceUserDto>> {
    let auth = principal.auth_user();

    Ok(Created(
        user_service::create(&auth, CreateWorkspaceUserInput::from(request)).await?,
    ))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(user): Params<String>,
    Valid(request): Valid<UpdateWorkspaceUserRequest>,
) -> laravel::Result<Json<WorkspaceUserDto>> {
    let user_id = parse_uuid(&user)?;
    let auth = principal.auth_user();

    Ok(Json(
        user_service::update(&auth, user_id, UpdateWorkspaceUserInput::from(request)).await?,
    ))
}

pub async fn set_password(
    Authenticated(principal): Authenticated<Principal>,
    Params(user): Params<String>,
    Valid(request): Valid<SetWorkspaceUserPasswordRequest>,
) -> laravel::Result<NoContent> {
    let user_id = parse_uuid(&user)?;
    let auth = principal.auth_user();
    user_service::set_password(&auth, user_id, request.password).await?;

    Ok(NoContent)
}
