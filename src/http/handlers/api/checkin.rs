use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde_json::json;

use crate::auth::Principal;
use crate::dto::checkin::{CheckInRequest, CheckInResultDto, RevokeTicketResultDto};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::checkin as checkin_service;
use crate::support::{AppError, ClientIp, parse_uuid};

pub async fn public_receipt(
    Params((slug, receipt)): Params<(String, String)>,
    ClientIp(ip): ClientIp,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("page-receipt:{ip}:{slug}"), 120).await?;
    let dto = checkin_service::verify_public_receipt(&slug, &receipt).await?;
    Ok(Json(json!({ "receipt": dto })).with_header("cache-control", "no-store"))
}

pub async fn public_ticket(
    Params((slug, token)): Params<(String, String)>,
    ClientIp(ip): ClientIp,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    enforce_rate_limit(&format!("page-ticket:{ip}:{slug}"), 120).await?;
    let dto = checkin_service::verify_public_ticket(&slug, &token).await?;
    Ok(Json(json!({ "ticket": dto })).with_header("cache-control", "no-store"))
}

pub async fn revoke_ticket(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<RevokeTicketResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        checkin_service::revoke_ticket(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn check_in_submission(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Json<CheckInResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let payload: CheckInRequest = decode_json(body.as_ref())?;
    let result = checkin_service::check_in(
        &auth,
        asset_id,
        Some(submission_id),
        payload.ticket_token.as_deref(),
        &payload.pin,
        &ip.to_string(),
    )
    .await?;
    Ok(Json(result))
}

pub async fn check_in_ticket(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Json<CheckInResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let payload: CheckInRequest = decode_json(body.as_ref())?;
    let result = checkin_service::check_in(
        &auth,
        asset_id,
        None,
        payload.ticket_token.as_deref(),
        &payload.pin,
        &ip.to_string(),
    )
    .await?;
    Ok(Json(result))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
