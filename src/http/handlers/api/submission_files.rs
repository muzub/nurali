use laravel::auth::Authenticated;
use laravel::http::{HeaderValue, IntoResponse, Response, StatusCode, UploadedFile, header};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::Valid;

use crate::auth::Principal;
use crate::http::handlers::library_support::safe_header_filename;
use crate::services::submission_files as file_service;
use crate::services::submission_files::{SignedDownloadDto, SubmissionFileRow};
use crate::support::{AppError, ClientIp};

#[laravel::input]
#[validate(anyone)]
pub struct PublicFileUploadForm {
    pub field_id: Option<String>,
    pub file: Option<UploadedFile>,
}

pub async fn upload_public(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    Valid(form): Valid<PublicFileUploadForm>,
) -> laravel::Result<Response> {
    match rate_limit::attempt(&format!("submission-upload:{ip}"), Limit::per_minute(15)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) => return Err(AppError::RateLimited.into()),
        Err(_) => return Err(AppError::RateLimitUnavailable.into()),
    }
    let field_id = form.field_id.unwrap_or_default();
    let Some(file) = form.file else {
        if slug.trim().is_empty() {
            return Err(AppError::InvalidSlug.into());
        }
        // Keep field validation order: missing field_id is reported before the missing file.
        if field_id.trim().is_empty() {
            return Err(AppError::MissingSubmissionFieldId.into());
        }
        return Err(AppError::MissingSubmissionFile.into());
    };
    let uploaded = file_service::upload_public_file(&slug, &field_id, file).await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "file": uploaded })))
        .with_header("cache-control", "private, no-store"))
}

pub async fn download(
    Authenticated(principal): Authenticated<Principal>,
    Params(file): Params<String>,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let (row, bytes) = file_service::download_staff_file(&auth, &file).await?;
    Ok(file_response(&row, bytes, false))
}

pub async fn signed_token(
    Authenticated(principal): Authenticated<Principal>,
    Params(file): Params<String>,
) -> laravel::Result<Json<SignedDownloadDto>> {
    let auth = principal.auth_user();
    Ok(Json(file_service::issue_signed_download(&auth, &file).await?))
}

pub async fn signed_download(Params(token): Params<String>) -> laravel::Result<Response> {
    let (row, bytes) = file_service::signed_download(&token).await?;
    Ok(file_response(&row, bytes, true))
}

fn file_response(row: &SubmissionFileRow, bytes: Vec<u8>, force_attachment: bool) -> Response {
    let content_length = bytes.len().to_string();
    let inline = !force_attachment && row.mime_type.starts_with("image/");
    let disposition = if inline {
        format!("inline; filename=\"{}\"", safe_header_filename(&row.original_name))
    } else {
        format!("attachment; filename=\"{}\"", safe_header_filename(&row.original_name))
    };
    let content_type =
        HeaderValue::from_str(&row.mime_type).unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}
