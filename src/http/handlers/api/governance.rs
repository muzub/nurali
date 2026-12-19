use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{HeaderValue, IntoResponse, Response, StatusCode, header};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::governance::{SnapshotDownload, SnapshotMetaDto, SnapshotStatusDto};
use crate::services::governance as governance_service;
use crate::support::parse_uuid;

fn attachment_response(download: SnapshotDownload) -> Response {
    let content_length = download.bytes.len().to_string();
    let disposition = format!("attachment; filename=\"{}\"", download.filename.replace('"', ""));
    let content_type = HeaderValue::from_str(download.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = download.bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}

pub async fn snapshots_status(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<SnapshotStatusDto>> {
    let auth = principal.auth_user();
    Ok(Json(governance_service::snapshot_status(&auth).await?))
}

pub async fn trigger_snapshot(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<SnapshotMetaDto>> {
    let auth = principal.auth_user();
    Ok(Json(governance_service::trigger_snapshot(&auth, body.as_ref()).await?))
}

pub async fn download_snapshot(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Response> {
    let snapshot_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let download = governance_service::download_snapshot(&auth, snapshot_id).await?;
    Ok(attachment_response(download))
}

pub async fn export_sql(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let download = governance_service::export_sql(&auth).await?;
    Ok(attachment_response(download))
}

pub async fn export_json(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let download = governance_service::export_json(&auth).await?;
    Ok(attachment_response(download))
}
