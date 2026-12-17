use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::services::microsites as microsite_service;
use crate::support::AppError;

pub async fn show(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("microsite-show:{}:{slug}", request.ip()), 120).await?;
    let dto = microsite_service::public_microsite(&slug).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
