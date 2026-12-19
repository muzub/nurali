use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::page_readiness::{PageReadinessDto, PageReadinessRequest};
use crate::services::page_readiness as readiness_service;
use crate::support::AppError;

const MAX_BODY_BYTES: usize = 64 * 1024;

pub async fn check(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<PageReadinessDto>> {
    let asset_id = laravel::str::Uuid::parse_str(asset.trim())
        .map_err(|_| AppError::InvalidInput("Invalid asset identifier".to_owned()))?;
    let auth = principal.auth_user();
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidInput("Save the draft and provide its current revision".to_owned()).into());
    }
    let request: PageReadinessRequest = serde_json::from_slice(body.as_ref())
        .map_err(|_| AppError::InvalidInput("Save the draft and provide its current revision".to_owned()))?;
    Ok(Json(
        readiness_service::check_readiness(&auth, asset_id, request).await?,
    ))
}
