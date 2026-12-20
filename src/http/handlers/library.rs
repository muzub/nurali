use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::library::{
    LibraryAssetDto, LibraryAssetEnvelopeDto, LibraryShareAccessDto, LibraryShareListDto, LibraryShareTargetsDto,
    LibraryUploadQuery, ReplaceLibrarySharesRequest, UpdateLibraryAssetRequest,
};
use crate::http::handlers::library_support;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::library as library_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = library_service::list_assets(&auth).await?;
    let abilities = library_service::abilities(&auth);
    let max_size_bytes = library_service::MAX_LIBRARY_BYTES;
    let share_targets = if abilities.share {
        library_service::share_targets(&auth).await.unwrap_or_default()
    } else {
        LibraryShareTargetsDto::default()
    };

    Ok(inertia::render(
        "Library/Index",
        props! {
            assets => list.assets,
            abilities,
            max_size_bytes,
            share_targets,
        },
    ))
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

pub async fn show_asset(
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
) -> laravel::Result<Redirect> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    library_service::delete_asset(&auth, asset_id).await?;

    inertia::flash("toast", "File deleted.")?;

    Ok(Redirect::to("/library"))
}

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

pub async fn share_access(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<LibraryShareAccessDto>> {
    let asset_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    Ok(Json(library_service::share_access(&auth, asset_id).await?))
}

pub async fn public_show(Params(slug): Params<String>) -> Page {
    inertia::render("Library/Public", props! { slug })
}
