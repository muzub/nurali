use std::net::SocketAddr;

use laravel::axum::body::Bytes;
use laravel::axum::extract::ConnectInfo;
use laravel::http::{Created, HeaderMap};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::dto::pages::{SubmitRequest, UnlockPageRequest};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::services::pages::SubmissionContext;
use crate::support::AppError;

pub async fn show(Params(slug): Params<String>) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let dto = page_service::public_page(&slug).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn unlock(
    Params(slug): Params<String>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let request: UnlockPageRequest = decode_json(body.as_ref())?;
    enforce_rate_limit(&format!("page-unlock:{}", peer.ip()), 5).await?;
    let response = page_service::unlock_page(&slug, request.password.as_deref()).await?;
    Ok(Json(response).with_header("cache-control", "no-store"))
}

pub async fn submit(
    Params(slug): Params<String>,
    headers: HeaderMap,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let ip = peer.ip();
    enforce_rate_limit(&format!("page-submit:{ip}"), 20).await?;
    let request: SubmitRequest = decode_json(body.as_ref())?;
    let idempotency_key = headers.get("idempotency-key").and_then(|value| value.to_str().ok());
    let user_agent = headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let context = SubmissionContext {
        client_ip: ip.to_string(),
        user_agent,
    };
    let response = page_service::submit_page(&slug, request, idempotency_key, context).await?;
    Ok(Created(response).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
