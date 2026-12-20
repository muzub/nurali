use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::response_dashboard::DashboardAggregateDto;
use crate::dto::response_presentation::ResponsePresentationDto;
use crate::dto::response_query::ResponseQueryResultDto;
use crate::services::{response_dashboard, response_presentation, response_query};
use crate::support::{AppError, parse_uuid};

const MAX_BODY_BYTES: usize = 256 * 1024;

pub async fn presentation_show(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Json<ResponsePresentationDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    Ok(Json(response_presentation::get_presentation(&auth, page_id).await?))
}

pub async fn presentation_update(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<ResponsePresentationDto>> {
    let page_id = parse_uuid(&page)?;
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidPresentation.into());
    }
    let input: serde_json::Value = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidPresentation)?;
    let auth = principal.auth_user();
    Ok(Json(
        response_presentation::save_presentation(&auth, page_id, input).await?,
    ))
}

pub async fn query(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DashboardAggregateDto>> {
    let page_id = parse_uuid(&page)?;
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidDashboard.into());
    }
    let input: serde_json::Value = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidDashboard)?;
    let auth = principal.auth_user();
    Ok(Json(response_dashboard::query_dashboard(&auth, page_id, input).await?))
}

pub async fn query_responses(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<ResponseQueryResultDto>> {
    let page_id = parse_uuid(&page)?;
    if body.is_empty() || body.len() > response_query::MAX_QUERY_BODY_BYTES {
        return Err(AppError::InvalidQuery.into());
    }
    let input: serde_json::Value = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidQuery)?;
    let auth = principal.auth_user();
    Ok(Json(response_query::query_responses(&auth, page_id, input).await?))
}
