use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{HeaderMap, HeaderValue, IntoResponse, Response, StatusCode, header};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::governance::{
    BulkCommitResultDto, FactoryResetResponseDto, SnapshotDownload, SnapshotMetaDto, SnapshotStatusDto,
    StagingPreviewRequest, StagingReportDto,
};
use crate::services::governance as governance_service;
use crate::support::{AppError, parse_uuid};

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

fn find_subslice(data: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || data.len() < needle.len() {
        return None;
    }
    data.windows(needle.len()).position(|window| window == needle)
}

fn split_on_subslice<'a>(data: &'a [u8], separator: &[u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    while let Some(relative) = find_subslice(&data[start..], separator) {
        let index = start + relative;
        parts.push(&data[start..index]);
        start = index + separator.len();
    }
    parts.push(&data[start..]);
    parts
}

fn quoted_param(header: &str, key: &str) -> Option<String> {
    let lower = header.to_ascii_lowercase();
    let marker = format!("{key}=\"");
    let start = lower.find(&marker)? + marker.len();
    let rest = &header[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

fn parse_multipart_preview(content_type: &str, body: &[u8]) -> Result<(String, Vec<u8>), AppError> {
    if body.len() > 15 * 1024 * 1024 {
        return Err(AppError::InvalidForm);
    }
    let boundary = content_type
        .split(';')
        .skip(1)
        .find_map(|part| {
            let trimmed = part.trim();
            trimmed
                .strip_prefix("boundary=")
                .map(|value| value.trim_matches('"').to_owned())
        })
        .filter(|value| !value.is_empty())
        .ok_or(AppError::InvalidForm)?;
    let marker = format!("--{boundary}");
    let mut entity: Option<String> = None;
    let mut file: Option<Vec<u8>> = None;
    for part in split_on_subslice(body, marker.as_bytes()).into_iter().skip(1) {
        if part.starts_with(b"--") || part.is_empty() {
            continue;
        }
        let mut part = part;
        if part.starts_with(b"\r\n") {
            part = &part[2..];
        }
        if part.ends_with(b"\r\n") {
            part = &part[..part.len() - 2];
        }
        let Some(header_end) = find_subslice(part, b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&part[..header_end]);
        let content = &part[header_end + 4..];
        let disposition = headers
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with("content-disposition:"))
            .unwrap_or("");
        let Some(name) = quoted_param(disposition, "name") else {
            continue;
        };
        match name.as_str() {
            "entity" => {
                entity = Some(String::from_utf8(content.to_vec()).map_err(|_| AppError::InvalidForm)?);
            }
            "file" => {
                file = Some(content.to_vec());
            }
            _ => {}
        }
    }
    let Some(entity) = entity else {
        return Err(AppError::InvalidForm);
    };
    let Some(file) = file else {
        return Err(AppError::FileRequired);
    };
    Ok((entity, file))
}

pub async fn staging_preview(
    Authenticated(principal): Authenticated<Principal>,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Json<StagingReportDto>> {
    let auth = principal.auth_user();
    let content_type = headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if content_type.to_ascii_lowercase().starts_with("multipart/form-data") {
        let (entity, file) = parse_multipart_preview(content_type, body.as_ref())?;
        let raw_csv = String::from_utf8(file).map_err(|_| AppError::FileReadError)?;
        Ok(Json(
            governance_service::preview_staging_from_csv(&auth, &entity, &raw_csv).await?,
        ))
    } else {
        if body.is_empty() {
            return Err(AppError::InvalidJson.into());
        }
        let request: StagingPreviewRequest =
            serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidJson)?;
        Ok(Json(
            governance_service::preview_staging_from_json(&auth, request).await?,
        ))
    }
}

pub async fn staging_commit(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<BulkCommitResultDto>> {
    let auth = principal.auth_user();
    Ok(Json(governance_service::commit_staging(&auth, body.as_ref()).await?))
}

pub async fn factory_reset(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<FactoryResetResponseDto>> {
    let auth = principal.auth_user();
    Ok(Json(governance_service::factory_reset(&auth, body.as_ref()).await?))
}

pub async fn sample_csv(
    Authenticated(_principal): Authenticated<Principal>,
    Params(entity): Params<String>,
) -> laravel::Result<Response> {
    let (filename, content) = governance_service::sample_csv(&entity)?;
    let disposition = format!("attachment; filename=\"{filename}\"");
    Ok(content
        .as_bytes()
        .to_vec()
        .into_response()
        .with_status(StatusCode::OK)
        .with_header("content-type", "text/csv; charset=utf-8")
        .with_header("content-disposition", disposition)
        .with_header("cache-control", "private, no-store")
        .with_header("x-content-type-options", "nosniff"))
}
