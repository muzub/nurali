use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, IntoResponse, StatusCode};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::de::DeserializeOwned;

use crate::auth::Principal;
use crate::dto::ticket_sla::ServiceCalendarDto;
use crate::dto::tickets::{
    PublicTrackRecoveryRequest, PublicTrackRequest, StageTagCatalogDto, StageTagDetailDto, StageTagUpdateRequest,
};
use crate::services::ticket_sla as ticket_sla_service;
use crate::services::tickets as ticket_service;
use crate::support::{AppError, ClientIp, parse_uuid};

const MAX_TRACKING_BODY_BYTES: usize = 1024;
const MAX_STAGE_TAG_BODY_BYTES: usize = 4096;

fn decode_tracking_body<T: DeserializeOwned>(body: &[u8], message: &str) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_TRACKING_BODY_BYTES {
        return Err(AppError::InvalidBodyMessage(message.to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidBodyMessage(message.to_owned()))
}

fn decode_stage_tag_body(body: &[u8]) -> Result<StageTagUpdateRequest, AppError> {
    if body.is_empty() || body.len() > MAX_STAGE_TAG_BODY_BYTES {
        return Err(AppError::StageTagBadRequest);
    }
    let request: StageTagUpdateRequest = serde_json::from_slice(body).map_err(|_| AppError::StageTagBadRequest)?;
    if request.expected_revision.is_none_or(|revision| revision < 1) {
        return Err(AppError::StageTagBadRequest);
    }
    Ok(request)
}

fn parse_tag_id(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw.trim()).map_err(|_| AppError::StageTagNotFound)
}

pub async fn stage_tags_list(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<StageTagCatalogDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(ticket_service::list_stage_tags(&auth, asset_id).await?))
}

pub async fn stage_tag_show(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, tag)): Params<(String, String)>,
) -> laravel::Result<Json<StageTagDetailDto>> {
    let asset_id = parse_uuid(&asset)?;
    let tag_id = parse_tag_id(&tag)?;
    let auth = principal.auth_user();
    Ok(Json(ticket_service::get_stage_tag(&auth, asset_id, tag_id).await?))
}

pub async fn stage_tag_store(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Created<StageTagCatalogDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_body(body.as_ref())?;
    Ok(Created(
        ticket_service::create_stage_tag(&auth, asset_id, request).await?,
    ))
}

pub async fn stage_tag_update(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, tag)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<StageTagCatalogDto>> {
    let asset_id = parse_uuid(&asset)?;
    let tag_id = parse_tag_id(&tag)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_body(body.as_ref())?;
    Ok(Json(
        ticket_service::update_stage_tag(&auth, asset_id, tag_id, request).await?,
    ))
}

pub async fn stage_tag_destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, tag)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<StageTagCatalogDto>> {
    let asset_id = parse_uuid(&asset)?;
    let tag_id = parse_tag_id(&tag)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_body(body.as_ref())?;
    Ok(Json(
        ticket_service::delete_stage_tag(&auth, asset_id, tag_id, request).await?,
    ))
}

pub async fn ticket_sla_calendar_show(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<ServiceCalendarDto>> {
    let auth = principal.auth_user();
    Ok(Json(ticket_sla_service::get_service_calendar(&auth).await?))
}

pub async fn ticket_sla_calendar_update(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<ServiceCalendarDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        ticket_sla_service::set_service_calendar(&auth, body.as_ref()).await?,
    ))
}

pub async fn public_track(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Response> {
    let payload: PublicTrackRequest = decode_tracking_body(body.as_ref(), "Invalid tracking request")?;
    if payload.token.trim().is_empty() {
        return Err(AppError::InvalidBodyMessage("Invalid tracking request".to_owned()).into());
    }
    let tracking = ticket_service::track_request(&slug, &payload.token, &ip.to_string()).await?;
    Ok(Json(tracking).with_header("cache-control", "private, no-store"))
}

pub async fn public_track_recover(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Response> {
    let payload: PublicTrackRecoveryRequest =
        decode_tracking_body(body.as_ref(), "Enter a reference and original contact")?;
    let response =
        ticket_service::recover_tracking(&slug, &payload.reference, &payload.contact, &ip.to_string()).await?;
    Ok((StatusCode::ACCEPTED, Json(response))
        .into_response()
        .with_header("cache-control", "private, no-store"))
}
