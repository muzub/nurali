use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::response_dashboard::DashboardAggregateDto;
use crate::services::response_dashboard as service;
use crate::support::{AppError, parse_uuid};

const MAX_BODY_BYTES: usize = 256 * 1024;

pub async fn query(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DashboardAggregateDto>> {
    let asset_id = parse_uuid(&asset)?;
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidDashboard.into());
    }
    let input: serde_json::Value = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidDashboard)?;
    let auth = principal.auth_user();
    Ok(Json(service::query_dashboard(&auth, asset_id, input).await?))
}
