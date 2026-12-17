use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::microsites::{
    CreateMicrositeRequest, MicrositeAbilitiesDto, MicrositeDetailDto, MicrositeDto, MicrositeQuery,
    UpdateMicrositeDraftRequest,
};
use crate::dto::projects::ListProjectsInput;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::microsites as microsite_service;
use crate::services::projects as project_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

fn empty_query() -> MicrositeQuery {
    MicrositeQuery {
        project_id: None,
        status: None,
        q: None,
    }
}

fn render_index(
    microsites: Vec<MicrositeDto>,
    selected: Option<MicrositeDetailDto>,
    projects: Vec<crate::dto::projects::ProjectDto>,
    abilities: MicrositeAbilitiesDto,
) -> Page {
    inertia::render(
        "Microsites/Index",
        props! {
            microsites,
            selected,
            projects,
            abilities,
        },
    )
}

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = microsite_service::list_microsites(&auth, empty_query()).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = microsite_service::abilities(&auth).await;

    Ok(render_index(list.microsites, None, projects.projects, abilities))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Page> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    let detail = microsite_service::get_microsite(&auth, microsite_id).await?;
    let list = microsite_service::list_microsites(&auth, empty_query()).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = microsite_service::abilities(&auth).await;

    Ok(render_index(
        list.microsites,
        Some(detail),
        projects.projects,
        abilities,
    ))
}

pub async fn store(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreateMicrositeRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let detail = microsite_service::create_microsite(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Microsite created.")?;

    Ok(Redirect::to(format!("/microsites/{}", detail.microsite.id)))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    let request: UpdateMicrositeDraftRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    microsite_service::update_draft(&auth, microsite_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Draft saved.")?;

    Ok(Redirect::to(format!("/microsites/{microsite_id}")))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Redirect> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    microsite_service::publish_microsite(&auth, microsite_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Microsite published.")?;

    Ok(Redirect::to(format!("/microsites/{microsite_id}")))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Redirect> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    microsite_service::deactivate_microsite(&auth, microsite_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Microsite deactivated.")?;

    Ok(Redirect::to(format!("/microsites/{microsite_id}")))
}
