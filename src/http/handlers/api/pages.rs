use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::pages::{CreatePageRequest, PageDetailDto, PageListDto, UpdatePageDraftRequest};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<PageListDto>> {
    let auth = principal.auth_user();
    Ok(Json(page_service::list_pages(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<PageDetailDto>> {
    let auth = principal.auth_user();
    let request: CreatePageRequest = decode_json(body.as_ref())?;
    Ok(Created(page_service::create_page(&auth, request).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    Ok(Json(page_service::get_page(&auth, page_id).await?))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: UpdatePageDraftRequest = decode_json(body.as_ref())?;
    Ok(Json(page_service::update_draft(&auth, page_id, request).await?))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    Ok(Json(page_service::publish_page(&auth, page_id).await?))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    Ok(Json(page_service::deactivate_page(&auth, page_id).await?))
}
