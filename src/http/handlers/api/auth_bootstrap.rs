use laravel::axum::body::Bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::services::auth_bootstrap;
use crate::support::{AppError, ClientIp};

pub async fn status() -> laravel::Result<Response> {
    let bootstrap_needed = auth_bootstrap::bootstrap_needed().await?;
    Ok(Json(auth_bootstrap::BootstrapStatusDto { bootstrap_needed }).with_header("cache-control", "no-store"))
}

pub async fn store(ClientIp(ip): ClientIp, body: Bytes) -> laravel::Result<Response> {
    match rate_limit::attempt(&format!("bootstrap:{ip}"), Limit::per_minute(5)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) => return Err(AppError::RateLimited.into()),
        Err(_) => return Err(AppError::ServiceUnavailable.into()),
    }

    let request: auth_bootstrap::BootstrapRequest = serde_json::from_slice(body.as_ref())
        .map_err(|_| AppError::InvalidRequest("invalid bootstrap request".to_owned()))?;
    let created = auth_bootstrap::bootstrap(request).await?;
    Ok(Json(created.into_response())
        .with_status(201)
        .with_header("cache-control", "no-store"))
}
