use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, IntoResponse, Response, StatusCode, UploadedFile};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::Valid;

use crate::auth::Principal;
use crate::dto::clarifications::{ClarificationListDto, CreateClarificationResponseDto};
use crate::http::handlers::clarification_support::clarification_file_response;
use crate::services::clarifications as clarification_service;
use crate::support::{AppError, ClientIp, parse_uuid};

const NO_STORE: &str = "private, no-store";

#[laravel::input]
#[validate(anyone)]
pub struct ClarificationUploadForm {
    pub file: Option<UploadedFile>,
}

pub async fn list(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<ClarificationListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        clarification_service::list_clarifications(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Created<CreateClarificationResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request = clarification_service::decode_create_clarification_request(body.as_ref())?;
    Ok(Created(
        clarification_service::create_clarification(&auth, asset_id, submission_id, request).await?,
    ))
}

pub async fn download_file(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission, file)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let file_id = Uuid::parse_str(file.trim()).map_err(|_| AppError::InvalidFileId)?;
    let auth = principal.auth_user();
    let (file, bytes) =
        clarification_service::download_staff_clarification_file(&auth, asset_id, submission_id, file_id).await?;
    Ok(clarification_file_response(&file, bytes))
}

pub async fn public_detail(Params(token): Params<String>, ClientIp(ip): ClientIp) -> laravel::Result<Response> {
    let detail = clarification_service::get_public_clarification(&token, &ip.to_string()).await?;
    Ok(Json(detail).with_header("cache-control", NO_STORE))
}

pub async fn public_view(Params(token): Params<String>, ClientIp(ip): ClientIp) -> laravel::Result<Response> {
    let view = clarification_service::mark_public_clarification_viewed(&token, &ip.to_string()).await?;
    Ok(Json(view).with_header("cache-control", NO_STORE))
}

pub async fn public_upload(
    Params(token): Params<String>,
    ClientIp(ip): ClientIp,
    Valid(form): Valid<ClarificationUploadForm>,
) -> laravel::Result<Response> {
    let Some(file) = form.file else {
        return Err(AppError::ClarificationInvalidFile.into());
    };
    let uploaded = clarification_service::upload_public_clarification_file(&token, &ip.to_string(), file).await?;
    Ok((StatusCode::CREATED, Json(uploaded))
        .into_response()
        .with_header("cache-control", NO_STORE))
}

pub async fn public_reply(
    Params(token): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Response> {
    let response = clarification_service::reply_public_clarification(&token, &ip.to_string(), body.as_ref()).await?;
    Ok(Json(response).with_header("cache-control", NO_STORE))
}

pub async fn public_file(
    Params((token, file_id)): Params<(String, String)>,
    ClientIp(ip): ClientIp,
) -> laravel::Result<Response> {
    let (file, bytes) =
        clarification_service::download_public_clarification_file(&token, &file_id, &ip.to_string()).await?;
    Ok(clarification_file_response(&file, bytes))
}
