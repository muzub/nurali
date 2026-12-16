use laravel::auth::Authenticated;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::auth::Principal;
use crate::dto::shortlinks::{
    AssetAnalyticsDto, AssetDetailDto, AssetListDto, AssetQuery, CreateAssetRequest, QrQuery, UpdateDraftRequest,
};
use crate::http::handlers::shortlink_support;
use crate::services::shortlinks as shortlink_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<AssetQuery>,
) -> laravel::Result<Json<AssetListDto>> {
    let auth = principal.auth_user();
    Ok(Json(shortlink_service::list_assets(&auth, query).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<CreateAssetRequest>,
) -> laravel::Result<Created<AssetDetailDto>> {
    let auth = principal.auth_user();
    Ok(Created(shortlink_service::create_asset(&auth, request).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<AssetDetailDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(shortlink_service::get_asset(&auth, asset_id).await?))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    input: ValidRequest<UpdateDraftRequest>,
) -> laravel::Result<Json<AssetDetailDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let (mut request, raw_request) = input.into_parts();
    shortlink_support::apply_explicit_clears(&raw_request, &mut request);
    Ok(Json(shortlink_service::update_draft(&auth, asset_id, request).await?))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<AssetDetailDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(shortlink_service::publish_asset(&auth, asset_id).await?))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<AssetDetailDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(shortlink_service::deactivate_asset(&auth, asset_id).await?))
}

pub async fn analytics(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<AssetAnalyticsDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(shortlink_service::get_analytics(&auth, asset_id).await?))
}

pub async fn qr(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    Query(query): Query<QrQuery>,
    request: Request,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let detail = shortlink_service::get_asset(&auth, asset_id).await?;
    let (host, tls) = shortlink_support::request_host_and_tls(&request);
    let base = laravel::config().app.url.clone();
    let url = shortlink_service::resolve_public_url(Some(&base), &host, tls, &detail.asset.slug);
    let title = if detail.asset.title.trim().is_empty() {
        detail.asset.slug.as_str()
    } else {
        detail.asset.title.as_str()
    };
    Ok(shortlink_support::render_qr_response(
        &url,
        title,
        &detail.asset.slug,
        &query,
    )?)
}
