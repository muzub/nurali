use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::master_data::{
    CreateDatasetInput, CreateDatasetRequest, CreateOptionListInput, CreateOptionListRequest, DatasetDetailDto,
    MasterDataPageQuery, PublishOptionListInput, PublishOptionListRequest, UpdateDatasetInput, UpdateDatasetRequest,
    UpdateOptionListInput, UpdateOptionListRequest,
};
use crate::dto::projects::ListProjectsInput;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::master_data as master_data_service;
use crate::services::projects as project_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<MasterDataPageQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let datasets = master_data_service::list_datasets(&auth, query.project_id.as_deref()).await?;
    let option_lists = master_data_service::list_option_lists(&auth, query.project_id.as_deref()).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let selected: Option<DatasetDetailDto> = match query
        .dataset
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => {
            let dataset_id = parse_uuid(raw)?;
            Some(master_data_service::get_dataset(&auth, dataset_id).await?)
        }
        None => None,
    };
    let tab = if query.tab.as_deref() == Some("options") {
        "options"
    } else {
        "datasets"
    };
    let abilities = master_data_service::abilities(&auth).await?;

    Ok(inertia::render(
        "MasterData/Index",
        props! {
            datasets => datasets.datasets,
            selected,
            option_lists => option_lists.option_lists,
            projects => projects.projects,
            tab => tab.to_owned(),
            abilities,
        },
    ))
}

pub async fn store_dataset(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreateDatasetRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let detail = master_data_service::create_dataset(&auth, CreateDatasetInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Dataset created.")?;

    Ok(Redirect::to(format!("/master-data?dataset={}", detail.dataset.id)))
}

pub async fn update_dataset(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();
    let request: UpdateDatasetRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let detail = master_data_service::update_dataset(&auth, dataset_id, UpdateDatasetInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Dataset updated.")?;

    Ok(Redirect::to(format!("/master-data?dataset={}", detail.dataset.id)))
}

pub async fn destroy_dataset(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
) -> laravel::Result<Redirect> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();
    master_data_service::archive_dataset(&auth, dataset_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Dataset archived.")?;

    Ok(Redirect::to("/master-data"))
}

pub async fn store_option_list(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreateOptionListRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    master_data_service::create_option_list(&auth, CreateOptionListInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Option list created.")?;

    Ok(Redirect::to("/master-data?tab=options"))
}

pub async fn update_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    let request: UpdateOptionListRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    master_data_service::update_option_list(&auth, option_list_id, UpdateOptionListInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Option list updated.")?;

    Ok(Redirect::to("/master-data?tab=options"))
}

pub async fn publish_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    let request: PublishOptionListRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    master_data_service::publish_option_list(&auth, option_list_id, PublishOptionListInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Publication updated.")?;

    Ok(Redirect::to("/master-data?tab=options"))
}

pub async fn destroy_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
) -> laravel::Result<Redirect> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    master_data_service::delete_option_list(&auth, option_list_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Option list deleted.")?;

    Ok(Redirect::to("/master-data?tab=options"))
}
