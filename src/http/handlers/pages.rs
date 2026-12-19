use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{AuthUser, Principal};
use crate::dto::master_data::{CreateDatasetInput, CreateDatasetRequest, DatasetDto};
use crate::dto::pages::{CreatePageRequest, PageDetailDto, UpdatePageDraftRequest};
use crate::dto::projects::ListProjectsInput;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::master_data;
use crate::services::pages as page_service;
use crate::services::projects as project_service;
use crate::support::AppError;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

async fn lookup_datasets(auth: &AuthUser) -> Result<Vec<DatasetDto>, AppError> {
    match master_data::list_datasets(auth, None).await {
        Ok(list) => Ok(list.datasets),
        Err(AppError::Forbidden) => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

fn render_index(
    pages: Vec<crate::dto::shortlinks::AssetDto>,
    selected: Option<PageDetailDto>,
    projects: Vec<crate::dto::projects::ProjectDto>,
    abilities: crate::dto::pages::PageAbilitiesDto,
    datasets: Vec<DatasetDto>,
) -> Page {
    inertia::render(
        "Pages/Index",
        props! {
            pages,
            selected,
            projects,
            abilities,
            datasets,
        },
    )
}

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = page_service::list_pages(&auth).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = page_service::abilities(&auth);
    let datasets = lookup_datasets(&auth).await.map_err(web_validation)?;

    Ok(render_index(list.pages, None, projects.projects, abilities, datasets))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Page> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let detail = page_service::get_page(&auth, page_id).await?;
    let list = page_service::list_pages(&auth).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = page_service::abilities(&auth);
    let datasets = lookup_datasets(&auth).await.map_err(web_validation)?;

    Ok(render_index(
        list.pages,
        Some(detail),
        projects.projects,
        abilities,
        datasets,
    ))
}

pub async fn create_lookup_dataset(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let request: CreateDatasetRequest = decode_json(body.as_ref())?;
    let detail = master_data::create_dataset(&auth, CreateDatasetInput::from(request)).await?;

    Ok(Json(detail.dataset).with_header("cache-control", "private, no-store"))
}

pub async fn store(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreatePageRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let detail = page_service::create_page(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page created.")?;

    Ok(Redirect::to(format!("/pages/{}", detail.asset.id)))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: UpdatePageDraftRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    page_service::update_draft(&auth, page_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Draft saved.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    page_service::publish_page(&auth, page_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page published.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    page_service::deactivate_page(&auth, page_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page deactivated.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}
