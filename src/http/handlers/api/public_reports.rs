use laravel::axum::body::Bytes;
use laravel::http::HeaderMap;
use laravel::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::dto::reports::ReportDownloadDto;
use crate::dto::shared_reports::{PublicReportDataQuery, PublicReportExportRequest, UnlockReportRequest};
use crate::http::handlers::report_support;
use crate::services::shared_reports as shared_report_service;
use crate::support::{AppError, ClientIp};

const MAX_PUBLIC_BODY_BYTES: usize = 16 * 1024;

fn invalid_payload() -> AppError {
    AppError::InvalidBodyMessage("Invalid JSON payload".to_owned())
}

fn decode_public_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.len() > MAX_PUBLIC_BODY_BYTES {
        return Err(invalid_payload());
    }
    serde_json::from_slice(body).map_err(|_| invalid_payload())
}

fn resolve_grant(query_grant: Option<&str>, headers: &HeaderMap) -> Option<String> {
    if let Some(value) = query_grant.map(str::trim).filter(|value| !value.is_empty()) {
        return Some(value.to_owned());
    }
    headers
        .get("x-report-grant")
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

pub async fn meta(Params(slug): Params<String>) -> laravel::Result<Response> {
    let meta = shared_report_service::public_meta(&slug).await?;
    Ok(Json(meta).with_header("cache-control", "private, no-store"))
}

pub async fn show(
    Params(slug): Params<String>,
    Query(query): Query<PublicReportDataQuery>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let grant = resolve_grant(query.grant.as_deref(), &headers);
    let report =
        shared_report_service::public_report(&slug, query.password.as_deref(), grant.as_deref(), &ip.to_string())
            .await?;
    Ok(Json(json!({ "report": report })).with_header("cache-control", "private, no-store"))
}

pub async fn unlock(Params(slug): Params<String>, ClientIp(ip): ClientIp, body: Bytes) -> laravel::Result<Response> {
    let payload: UnlockReportRequest = decode_public_body(body.as_ref())?;
    let outcome = shared_report_service::unlock_report(
        &slug,
        &payload.password,
        payload.grant.as_deref(),
        payload.identity.as_deref(),
        &ip.to_string(),
    )
    .await?;
    let body = match outcome.grant {
        Some(grant) => json!({ "grant": grant, "report": outcome.report }),
        None => json!({ "report": outcome.report }),
    };
    Ok(Json(body).with_header("cache-control", "private, no-store"))
}

pub async fn export(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
    let payload: PublicReportExportRequest = decode_public_body(body.as_ref())?;
    let grant = resolve_grant(payload.grant.as_deref(), &headers);
    let file = shared_report_service::export_public_report(
        &slug,
        payload.password.as_deref(),
        grant.as_deref(),
        &payload.format,
        payload.date_from.as_deref(),
        payload.date_to.as_deref(),
        &ip.to_string(),
    )
    .await?;
    Ok(report_support::file_response(ReportDownloadDto {
        file_name: file.file_name,
        content_type: file.content_type.to_owned(),
        bytes: file.bytes,
    }))
}
