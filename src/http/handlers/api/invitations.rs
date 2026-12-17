use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use serde_json::json;

use crate::auth::Principal;
use crate::dto::invitations::{
    AcceptInvitationRequest, CreateInvitationRequest, CreateInvitationResponse, InvitationListDto,
};
use crate::services::invitations as invitation_service;
use crate::support::{AppError, ClientIp, parse_uuid};

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<InvitationListDto>> {
    let auth = principal.auth_user();
    Ok(Json(invitation_service::list_invitations(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<CreateInvitationResponse>> {
    let auth = principal.auth_user();
    let request: CreateInvitationRequest = decode_create_request(body.as_ref())?;
    Ok(Created(invitation_service::create_invitation(&auth, request).await?))
}

pub async fn resend(
    Authenticated(principal): Authenticated<Principal>,
    Params(invitation): Params<String>,
) -> laravel::Result<Created<CreateInvitationResponse>> {
    let invitation_id = parse_uuid(&invitation)?;
    let auth = principal.auth_user();
    Ok(Created(
        invitation_service::resend_invitation(&auth, invitation_id).await?,
    ))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(invitation): Params<String>,
) -> laravel::Result<Json<serde_json::Value>> {
    let invitation_id = parse_uuid(&invitation)?;
    let auth = principal.auth_user();
    invitation_service::revoke_invitation(&auth, invitation_id).await?;
    Ok(Json(json!({ "status": "ok" })))
}

pub async fn public_show(Params(token): Params<String>, request: Request) -> laravel::Result<Response> {
    enforce_rate_limit(&format!("invitation-show:{}:{}", request.ip(), token.trim()), 120).await?;
    let dto = invitation_service::get_public_invitation(&token).await?;
    Ok(Json(dto).with_header("cache-control", "no-store"))
}

pub async fn public_accept(
    Params(token): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Response> {
    enforce_rate_limit(&format!("invitation-accept:{ip}"), 10).await?;
    let payload: AcceptInvitationRequest = decode_accept_request(body.as_ref())?;
    let response = invitation_service::accept_invitation(&token, payload).await?;
    Ok(Json(response).with_header("cache-control", "no-store"))
}

fn decode_create_request(body: &[u8]) -> Result<CreateInvitationRequest, AppError> {
    serde_json::from_slice(body).map_err(|error| AppError::InvalidRequest(format!("invalid request body: {error}")))
}

fn decode_accept_request(body: &[u8]) -> Result<AcceptInvitationRequest, AppError> {
    serde_json::from_slice(body).map_err(|error| AppError::InvalidRequest(format!("invalid request body: {error}")))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
