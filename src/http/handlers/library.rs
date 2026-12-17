use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, Response};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::library::{LibraryAssetDto, LibraryUploadQuery};
use crate::http::handlers::library_support;
use crate::services::library as library_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = library_service::list_assets(&auth).await?;
    let abilities = library_service::abilities(&auth);
    let max_size_bytes = library_service::MAX_LIBRARY_BYTES;

    Ok(inertia::render(
        "Library/Index",
        props! {
            assets => list.assets,
            abilities,
            max_size_bytes,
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
