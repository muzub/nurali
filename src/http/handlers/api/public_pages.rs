use laravel::axum::body::Bytes;
use laravel::http::{Created, HeaderMap};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::dto::pages::{SubmitRequest, UnlockPageRequest};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::services::pages::SubmissionContext;
use crate::support::{AppError, ClientIp};

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("page-show:{}:{slug}", request.ip()), 120).await?;
    let dto = page_service::public_page(&slug).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn unlock(Params(slug): Params<String>, ClientIp(ip): ClientIp, body: Bytes) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("page-unlock:{ip}"), 5).await?;
    let payload: UnlockPageRequest = decode_json(body.as_ref())?;
    let response = page_service::unlock_page(&slug, payload.password.as_deref()).await?;
    Ok(Json(response).with_header("cache-control", "no-store"))
}

pub async fn submit(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("page-submit:{ip}"), 20).await?;
    let payload: SubmitRequest = decode_json(body.as_ref())?;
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
    let response = page_service::submit_page(&slug, payload, idempotency_key, context).await?;
    Ok(Created(response).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
