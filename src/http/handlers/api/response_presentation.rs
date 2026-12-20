use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::response_presentation::ResponsePresentationDto;
use crate::services::response_presentation as service;
use crate::support::{AppError, parse_uuid};

const MAX_BODY_BYTES: usize = 256 * 1024;

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<ResponsePresentationDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(service::get_presentation(&auth, asset_id).await?))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<ResponsePresentationDto>> {
    let asset_id = parse_uuid(&asset)?;
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidPresentation.into());
    }
    let input: serde_json::Value = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidPresentation)?;
    let auth = principal.auth_user();
    Ok(Json(service::save_presentation(&auth, asset_id, input).await?))
}
