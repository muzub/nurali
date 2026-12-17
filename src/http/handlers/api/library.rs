use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, Response};
use laravel::prelude::*;
use serde_json::json;

use crate::auth::Principal;
use crate::dto::library::{LibraryAssetDto, LibraryAssetListDto, LibraryUploadQuery};
use crate::http::handlers::library_support;
use crate::services::library as library_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<LibraryAssetListDto>> {
    let auth = principal.auth_user();

    Ok(Json(library_service::list_assets(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<LibraryUploadQuery>,
    body: Bytes,
) -> laravel::Result<Created<LibraryAssetDto>> {
    let auth = principal.auth_user();
    let asset = library_service::upload_asset(&auth, query.name.as_deref(), body.as_ref()).await?;

    Ok(Created(asset))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<LibraryAssetDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();

    Ok(Json(library_service::get_asset(&auth, asset_id).await?))
}

pub async fn download(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let (asset, bytes) = library_service::download_asset(&auth, asset_id).await?;

    Ok(library_support::file_response(&asset, bytes))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<serde_json::Value>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    library_service::delete_asset(&auth, asset_id).await?;

    Ok(Json(json!({ "status": "ok" })))
}
