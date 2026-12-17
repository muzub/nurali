use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::dto::shortlinks::{QrQuery, UnlockRequest};
use crate::http::handlers::shortlink_support;
use crate::services::shortlinks as shortlink_service;
use crate::support::AppError;

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    check_rate_limit(&format!("shortlink-show:{}:{slug}", request.ip()), 120).await?;
    let dto = shortlink_service::load_public_link(&slug).await?;
    if dto.available {
        let context = shortlink_support::traffic_context(&request);
        shortlink_service::record_view(&slug, &context).await?;
    }
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn unlock(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let body: UnlockRequest = shortlink_support::json_body(&request)?;
    let _ = shortlink_service::load_public_link(&slug).await?;
    let key = format!("shortlink-unlock:{}", request.ip());
    check_rate_limit(&key, 10).await?;
    let response = shortlink_service::unlock_link(&slug, body.password.as_deref()).await?;
    Ok(Json(response).with_header("cache-control", "no-store"))
}

pub async fn resolve(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let body: UnlockRequest = shortlink_support::json_body(&request)?;
    let dto = shortlink_service::load_public_link(&slug).await?;
    let key = if dto.protected {
        format!("shortlink-unlock:{}", request.ip())
    } else {
        format!("shortlink-follow:{}", request.ip())
    };
    let limit = if dto.protected { 10 } else { 300 };
    check_rate_limit(&key, limit).await?;
    let incoming = shortlink_support::query_pairs(&request);
    let context = shortlink_support::traffic_context(&request);
    let response = shortlink_service::resolve_link(&slug, body.password.as_deref(), &incoming, &context).await?;
    Ok(Json(response).with_header("cache-control", "no-store"))
}

pub async fn qr(
    Params(slug): Params<String>,
    Query(query): Query<QrQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    check_rate_limit(&format!("shortlink-qr:{}:{slug}", request.ip()), 60).await?;
    let (resolved_slug, title) = shortlink_service::public_qr_target(&slug).await?;
    let (host, tls) = shortlink_support::request_host_and_tls(&request);
    let base = laravel::config().app.url.clone();
    let url = shortlink_service::resolve_public_url(Some(&base), &host, tls, &resolved_slug);
    let title = if title.trim().is_empty() {
        resolved_slug.as_str()
    } else {
        title.as_str()
    };
    Ok(shortlink_support::render_qr_response(
        &url,
        title,
        &resolved_slug,
        &query,
    )?)
}

async fn check_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    let outcome = rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await?;
    if outcome.is_err() {
        return Err(AppError::RateLimited);
    }
    Ok(())
}
