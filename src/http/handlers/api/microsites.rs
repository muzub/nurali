use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::microsites::{
    CreateMicrositeRequest, MicrositeDetailDto, MicrositeListDto, MicrositeQuery, UpdateMicrositeDraftRequest,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::microsites as microsite_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<MicrositeQuery>,
) -> laravel::Result<Json<MicrositeListDto>> {
    let auth = principal.auth_user();
    Ok(Json(microsite_service::list_microsites(&auth, query).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<MicrositeDetailDto>> {
    let auth = principal.auth_user();
    let request: CreateMicrositeRequest = decode_json(body.as_ref())?;
    Ok(Created(microsite_service::create_microsite(&auth, request).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Json<MicrositeDetailDto>> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    Ok(Json(microsite_service::get_microsite(&auth, microsite_id).await?))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<MicrositeDetailDto>> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    let request: UpdateMicrositeDraftRequest = decode_json(body.as_ref())?;
    Ok(Json(
        microsite_service::update_draft(&auth, microsite_id, request).await?,
    ))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Json<MicrositeDetailDto>> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    Ok(Json(microsite_service::publish_microsite(&auth, microsite_id).await?))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
) -> laravel::Result<Json<MicrositeDetailDto>> {
    let microsite_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    Ok(Json(
        microsite_service::deactivate_microsite(&auth, microsite_id).await?,
    ))
}
