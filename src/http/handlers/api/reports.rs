use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Response, StatusCode};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::reports::{ExportJobListDto, ExportJobResponseDto, ExportSubmissionsQuery};
use crate::http::handlers::report_support;
use crate::services::reports as report_service;
use crate::support::parse_uuid;

pub async fn create_export_job(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<(StatusCode, Json<ExportJobResponseDto>)> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let request = report_support::decode_export_job_request(body.as_ref());
    let response = report_service::create_export_job(&auth, asset_id, request).await?;
    Ok((StatusCode::ACCEPTED, Json(response)))
}

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<ExportJobListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(report_service::list_export_jobs(&auth, asset_id).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, job)): Params<(String, String)>,
) -> laravel::Result<Json<ExportJobResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let job_id = parse_uuid(&job)?;
    let auth = principal.auth_user();
    Ok(Json(report_service::get_export_job(&auth, asset_id, job_id).await?))
}

pub async fn download(
    Authenticated(principal): Authenticated<Principal>,
    Params(token): Params<String>,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let file = report_service::download_export(&auth, &token).await?;
    Ok(report_support::file_response(file))
}

pub async fn export_submissions(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    Query(query): Query<ExportSubmissionsQuery>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let file = report_service::export_submissions_direct(&auth, asset_id, query.format.as_deref()).await?;
    Ok(report_support::file_response(file))
}
