use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;

use crate::auth::{PERM_APPROVE, Principal};
use crate::dto::pages::{
    AddNoteRequest, AddNoteResponse, AnonymizeRequest, AnonymizeResponseDto, ReviewActionRequest, SubmissionDto,
    SubmissionListDto, SubmissionListQuery,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::services::submission_notes;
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
    let mut dto = page_service::get_submission(&auth, asset_id, submission_id).await?;
    if auth.has_permission(PERM_APPROVE) {
        dto.notes = Some(submission_notes::list_notes(auth.workspace_id, asset_id, submission_id).await?);
    }
    Ok(Json(dto))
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

pub async fn add_note(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Created<AddNoteResponse>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: AddNoteRequest = if body.is_empty() {
        AddNoteRequest::default()
    } else {
        serde_json::from_slice(body.as_ref()).map_err(|_| crate::support::AppError::InvalidBody)?
    };
    let note = submission_notes::add_note(&auth, asset_id, submission_id, request).await?;
    Ok(Created(AddNoteResponse { note }))
}
