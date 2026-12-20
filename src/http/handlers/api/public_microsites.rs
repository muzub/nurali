use laravel::axum::body::Bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::services::microsites as microsite_service;
use crate::support::{AppError, ClientIp};

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("microsite-show:{}:{slug}", request.ip()), 120).await?;
    let dto = microsite_service::public_microsite(&slug).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn visitor_count(ClientIp(ip): ClientIp, Params(slug): Params<String>) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if slug.is_empty() {
        return Err(crate::support::AppError::InvalidSlug.into());
    }
    enforce_rate_limit(&format!("microsite-views:{slug}:{ip}"), 120).await?;
    let views = microsite_service::public_microsite_views(&slug).await?;
    Ok(Json(serde_json::json!({ "views": views })).with_header("cache-control", "no-store"))
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MicrositeClickRequest {
    #[serde(rename = "blockId", alias = "block_id", default)]
    block_id: Option<String>,
}

pub async fn click(ClientIp(ip): ClientIp, Params(slug): Params<String>, body: Bytes) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug.into());
    }
    let request: MicrositeClickRequest = if body.is_empty() {
        MicrositeClickRequest { block_id: None }
    } else {
        serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidJson)?
    };
    let block_id = request.block_id.unwrap_or_default().trim().to_owned();
    if block_id.is_empty() {
        return Err(AppError::MissingBlockId.into());
    }
    enforce_rate_limit(&format!("microsite-click:{slug}:{block_id}:{ip}"), 60)
        .await
        .map_err(|error| match error {
            AppError::RateLimited => AppError::ClickRateLimited,
            other => other,
        })?;
    microsite_service::record_microsite_click(&slug, &block_id).await?;
    Ok(Json(serde_json::json!({ "success": true, "accepted": true })).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
