use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::pages::{
    AnonymizeRequest, AnonymizeResponseDto, ReviewActionRequest, SubmissionDto, SubmissionListDto, SubmissionListQuery,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    Query(query): Query<SubmissionListQuery>,
) -> laravel::Result<Json<SubmissionListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(page_service::list_submissions(&auth, asset_id, query).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<SubmissionDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        page_service::get_submission(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn update_status(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<SubmissionDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: ReviewActionRequest = decode_json(body.as_ref())?;
    Ok(Json(
        page_service::review_submission(&auth, asset_id, submission_id, request).await?,
    ))
}

pub async fn anonymize(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<AnonymizeResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    // LEGACY_QUIRK: malformed bodies are ignored and fall back to the default reason.
    let request: AnonymizeRequest = serde_json::from_slice(body.as_ref()).unwrap_or_default();
    Ok(Json(
        page_service::anonymize_submission(&auth, asset_id, submission_id, request.reason).await?,
    ))
}
