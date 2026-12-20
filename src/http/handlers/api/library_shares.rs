use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::library::{
    LibraryAssetEnvelopeDto, LibraryShareAccessDto, LibraryShareListDto, ReplaceLibrarySharesRequest,
    TransferLibraryAssetRequest, UpdateLibraryAssetRequest,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::library as library_service;
use crate::support::parse_uuid;

pub async fn update_asset(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<LibraryAssetEnvelopeDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let request: UpdateLibraryAssetRequest = decode_json(body.as_ref())?;
    Ok(Json(library_service::update_asset(&auth, asset_id, request).await?))
}

pub async fn shares_index(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<LibraryShareListDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    Ok(Json(library_service::list_asset_shares(&auth, asset_id).await?))
}

pub async fn shares_replace(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<LibraryShareListDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let request: ReplaceLibrarySharesRequest = decode_json(body.as_ref())?;
    Ok(Json(
        library_service::replace_asset_shares(&auth, asset_id, request).await?,
    ))
}

pub async fn transfer(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<LibraryAssetEnvelopeDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let request: TransferLibraryAssetRequest = decode_json(body.as_ref())?;
    Ok(Json(library_service::transfer_asset(&auth, asset_id, request).await?))
}

pub async fn share_access(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<LibraryShareAccessDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    Ok(Json(library_service::share_access(&auth, asset_id).await?))
}
