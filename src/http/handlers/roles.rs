use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::roles::{CreateRoleInput, StoreRoleRequest, UpdateRoleInput, UpdateRoleRequest};
use crate::services::roles as role_service;
use crate::support::errors::web_validation;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = role_service::list(&auth).await?;
    let abilities = role_service::abilities(&auth);

    Ok(inertia::render(
        "People/Roles",
        props! {
            roles => list.roles,
            permission_catalog => list.permission_catalog,
            abilities,
        },
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<StoreRoleRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    role_service::create(&auth, CreateRoleInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Role created.")?;

    Ok(redirect!(index))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(role): Params<String>,
    Valid(request): Valid<UpdateRoleRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    role_service::update(&auth, role.trim(), UpdateRoleInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Role updated.")?;

    Ok(redirect!(index))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(role): Params<String>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    role_service::delete(&auth, role.trim()).await.map_err(web_validation)?;

    inertia::flash("toast", "Role deleted.")?;

    Ok(redirect!(index))
}
