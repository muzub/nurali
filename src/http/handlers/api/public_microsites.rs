use laravel::axum::body::Bytes;
use laravel::http::HeaderMap;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::http::handlers::master_data_support::decode_json;
use crate::services::microsites as microsite_service;
use crate::support::{AppError, ClientIp};

fn cookie_header(headers: &HeaderMap) -> Option<String> {
    let values: Vec<&str> = headers
        .get_all("cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(values.join("; "))
    }
}

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("microsite-show:{}:{slug}", request.ip()), 120).await?;
    let cookies = cookie_header(request.headers());
    let dto = microsite_service::public_microsite_for_visitor(&slug, cookies.as_deref()).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn unlock(
    ClientIp(ip): ClientIp,
    Params(slug): Params<String>,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug.into());
    }
    enforce_rate_limit(&format!("microsite-unlock:{slug}:{ip}"), 30).await?;
    let request: UnlockMicrositeRequest = decode_json(body.as_ref())?;
    let cookies = cookie_header(&headers);
    let unlocked =
        microsite_service::unlock_public_microsite(&slug, request.password.as_deref(), cookies.as_deref()).await?;
    let mut response = Json(unlocked.microsite).with_header("cache-control", "no-store");
    if let Some(cookie) = unlocked.set_cookie {
        response = response.with_header("set-cookie", cookie);
    }
    Ok(response)
}

#[derive(Debug, Default, serde::Deserialize)]
struct UnlockBlockRequest {
    #[serde(default)]
    passcode: Option<String>,
}

pub async fn unlock_block(
    ClientIp(ip): ClientIp,
    Params((slug, block_id)): Params<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug.into());
    }
    match rate_limit::attempt(&format!("microsite-block-unlock:{slug}:{ip}"), Limit::per_minute(10)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) => return Err(AppError::RateLimited.into()),
        Err(_) => return Err(AppError::UnlockUnavailable.into()),
    }
    let request: UnlockBlockRequest = decode_json(body.as_ref())?;
    let cookies = cookie_header(&headers);
    let unlocked =
        microsite_service::unlock_microsite_block(&slug, &block_id, request.passcode.as_deref(), cookies.as_deref())
            .await?;
    let mut response =
        Json(serde_json::json!({ "content": unlocked.content })).with_header("cache-control", "no-store");
    if let Some(cookie) = unlocked.set_cookie {
        response = response.with_header("set-cookie", cookie);
    }
    Ok(response)
}

pub async fn visitor_count(
    ClientIp(ip): ClientIp,
    Params(slug): Params<String>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if slug.is_empty() {
        return Err(crate::support::AppError::InvalidSlug.into());
    }
    enforce_rate_limit(&format!("microsite-views:{slug}:{ip}"), 120).await?;
    let cookies = cookie_header(&headers);
    let views = microsite_service::public_microsite_views_for_visitor(&slug, cookies.as_deref()).await?;
    Ok(Json(serde_json::json!({ "views": views })).with_header("cache-control", "no-store"))
}

#[derive(Debug, Default, serde::Deserialize)]
struct UnlockMicrositeRequest {
    #[serde(default)]
    password: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct MicrositeClickRequest {
    #[serde(rename = "blockId", alias = "block_id", default)]
    block_id: Option<String>,
}

pub async fn click(
    ClientIp(ip): ClientIp,
    Params(slug): Params<String>,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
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
    let cookies = cookie_header(&headers);
    microsite_service::record_microsite_click(&slug, &block_id, cookies.as_deref()).await?;
    Ok(Json(serde_json::json!({ "success": true, "accepted": true })).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
