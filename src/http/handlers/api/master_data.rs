use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::master_data::{
    CreateDatasetInput, CreateDatasetRequest, CreateOptionListInput, CreateOptionListRequest, DatasetDetailDto,
    DatasetListDto, DatasetPageLinksDto, ImportPreviewDto, LookupQuery, LookupResultDto, MasterDataDatasetQuery,
    OptionListDto, OptionListListDto, OptionListQuery, PreviewImportRequest, PublishOptionListInput,
    PublishOptionListRequest, UpdateDatasetInput, UpdateDatasetRequest, UpdateOptionListInput, UpdateOptionListRequest,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::master_data as master_data_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<MasterDataDatasetQuery>,
) -> laravel::Result<Json<DatasetListDto>> {
    let auth = principal.auth_user();

    Ok(Json(
        master_data_service::list_datasets(&auth, query.project_id.as_deref()).await?,
    ))
}

pub async fn page_links(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<DatasetPageLinksDto>> {
    let auth = principal.auth_user();

    Ok(Json(master_data_service::list_dataset_page_links(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<DatasetDetailDto>> {
    let auth = principal.auth_user();
    let request: CreateDatasetRequest = decode_json(body.as_ref())?;

    Ok(Created(
        master_data_service::create_dataset(&auth, CreateDatasetInput::from(request)).await?,
    ))
}

pub async fn preview(
    Authenticated(_principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<ImportPreviewDto>> {
    let request: PreviewImportRequest = decode_json(body.as_ref())?;
    let raw_text = request
        .raw_text
        .filter(|value| !value.is_empty())
        .or(request.text)
        .unwrap_or_default();

    Ok(Json(master_data_service::preview_import(&raw_text)?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
) -> laravel::Result<Json<DatasetDetailDto>> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();

    Ok(Json(master_data_service::get_dataset(&auth, dataset_id).await?))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DatasetDetailDto>> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();
    let request: UpdateDatasetRequest = decode_json(body.as_ref())?;

    Ok(Json(
        master_data_service::update_dataset(&auth, dataset_id, UpdateDatasetInput::from(request)).await?,
    ))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
) -> laravel::Result<NoContent> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();
    master_data_service::archive_dataset(&auth, dataset_id).await?;

    Ok(NoContent)
}

pub async fn lookup(
    Authenticated(principal): Authenticated<Principal>,
    Params(dataset): Params<String>,
    Query(mut query): Query<LookupQuery>,
    request: Request,
) -> laravel::Result<Json<LookupResultDto>> {
    let dataset_id = parse_uuid(&dataset)?;
    let auth = principal.auth_user();
    if let Some(raw_query) = request.uri().query()
        && let Some((_, raw_key)) = url::form_urlencoded::parse(raw_query.as_bytes())
            .filter(|(name, _)| name == "key")
            .last()
    {
        query.key = Some(raw_key.into_owned());
    }

    Ok(Json(master_data_service::lookup_key(&auth, dataset_id, query).await?))
}

pub async fn option_lists(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<OptionListQuery>,
) -> laravel::Result<Json<OptionListListDto>> {
    let auth = principal.auth_user();

    Ok(Json(
        master_data_service::list_option_lists(&auth, query.project_id.as_deref()).await?,
    ))
}

pub async fn store_option_list(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<OptionListDto>> {
    let auth = principal.auth_user();
    let request: CreateOptionListRequest = decode_json(body.as_ref())?;

    Ok(Created(
        master_data_service::create_option_list(&auth, CreateOptionListInput::from(request)).await?,
    ))
}

pub async fn update_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<OptionListDto>> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    let request: UpdateOptionListRequest = decode_json(body.as_ref())?;

    Ok(Json(
        master_data_service::update_option_list(&auth, option_list_id, UpdateOptionListInput::from(request)).await?,
    ))
}

pub async fn publish_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<OptionListDto>> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    let request: PublishOptionListRequest = decode_json(body.as_ref())?;

    Ok(Json(
        master_data_service::publish_option_list(&auth, option_list_id, PublishOptionListInput::from(request)).await?,
    ))
}

pub async fn destroy_option_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(option_list): Params<String>,
) -> laravel::Result<NoContent> {
    let option_list_id = parse_uuid(&option_list)?;
    let auth = principal.auth_user();
    master_data_service::delete_option_list(&auth, option_list_id).await?;

    Ok(NoContent)
}
