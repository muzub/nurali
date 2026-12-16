use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::http::handlers::projects;
use crate::services::projects as project_service;
use crate::support::parse_uuid;

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
) -> laravel::Result<Redirect> {
    set_archived(principal, &project, true).await?;

    inertia::flash("toast", "Project archived.")?;

    Ok(redirect!(projects::index))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(project): Params<String>,
) -> laravel::Result<Redirect> {
    set_archived(principal, &project, false).await?;

    inertia::flash("toast", "Project restored.")?;

    Ok(redirect!(projects::index))
}

async fn set_archived(principal: Principal, project: &str, archived: bool) -> laravel::Result<()> {
    let project_id = parse_uuid(project)?;
    let auth = principal.auth_user();

    project_service::set_archived(&auth, project_id, archived)
        .await
        .map_err(Into::into)
        .map(|_| ())
}
