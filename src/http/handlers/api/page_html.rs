use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::html_sandbox::{ActivatePageHtmlRequest, DeletePageHtmlQuery, SavePageHtmlRequest};
use crate::dto::pages::PageDetailDto;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::support::parse_uuid;

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: SavePageHtmlRequest = decode_json(body.as_ref())?;
    Ok(Json(
        page_service::save_page_html(
            &auth,
            page_id,
            request.expected_revision,
            request.file_name.as_deref(),
            request.html.as_deref(),
        )
        .await?,
    ))
}

pub async fn activate(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: ActivatePageHtmlRequest = decode_json(body.as_ref())?;
    Ok(Json(
        page_service::set_page_html_active(
            &auth,
            page_id,
            request.expected_revision,
            request.active.unwrap_or(true),
        )
        .await?,
    ))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    Query(query): Query<DeletePageHtmlQuery>,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let expected_revision = page_service::parse_expected_revision(query.expected_revision.as_deref())?;
    Ok(Json(
        page_service::remove_page_html(&auth, page_id, Some(expected_revision)).await?,
    ))
}
