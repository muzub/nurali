use laravel::auth::Authenticated;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::roles::{CreateRoleInput, RoleDto, RoleListDto, StoreRoleRequest, UpdateRoleInput, UpdateRoleRequest};
use crate::services::roles as role_service;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<RoleListDto>> {
    let auth = principal.auth_user();

    Ok(Json(role_service::list(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreRoleRequest>,
) -> laravel::Result<Created<RoleDto>> {
    let auth = principal.auth_user();

    Ok(Created(
        role_service::create(&auth, CreateRoleInput::from(request)).await?,
    ))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(role): Params<String>,
    Valid(request): Valid<UpdateRoleRequest>,
) -> laravel::Result<Json<RoleDto>> {
    let auth = principal.auth_user();

    Ok(Json(
        role_service::update(&auth, role.trim(), UpdateRoleInput::from(request)).await?,
    ))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(role): Params<String>,
) -> laravel::Result<NoContent> {
    let auth = principal.auth_user();
    role_service::delete(&auth, role.trim()).await?;

    Ok(NoContent)
}
