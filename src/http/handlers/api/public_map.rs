use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::services::map_resolver;
use crate::support::{AppError, ClientIp};

#[laravel::query]
#[derive(Debug, Default)]
pub struct ResolveMapQuery {
    pub url: Option<String>,
}

pub async fn resolve(ClientIp(ip): ClientIp, Query(query): Query<ResolveMapQuery>) -> laravel::Result<Response> {
    enforce_rate_limit(&format!("resolve-map:{ip}"), 15).await?;
    let raw = query.url.unwrap_or_default();
    if raw.trim().is_empty() {
        return Err(AppError::MissingMapUrl.into());
    }
    let result = map_resolver::resolve_google_maps_url(&raw).await?;
    Ok(Json(result).with_header("cache-control", "no-store"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) | Err(_) => Err(AppError::MapRateLimited),
    }
}
