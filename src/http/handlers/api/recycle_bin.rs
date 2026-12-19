use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::recycle_bin::{
    DeleteAssetResultDto, RecycleActionDto, RecycleBinPageDto, RecycleBinQuery, TrashActionDto, TrashListQuery,
    TrashPageDto, TrashPolicyDto,
};
use crate::http::handlers::recycle_bin_support;
use crate::services::recycle_bin;
use crate::support::parse_uuid;

pub async fn delete_asset(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DeleteAssetResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    let input = recycle_bin_support::decode_delete_asset(body.as_ref())?;
    Ok(Json(
        recycle_bin::soft_delete_asset(&auth, asset_id, input.expected_revision).await?,
    ))
}

pub async fn delete_page(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DeleteAssetResultDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let input = recycle_bin_support::decode_delete_asset(body.as_ref())?;
    Ok(Json(
        recycle_bin::soft_delete_asset(&auth, page_id, input.expected_revision).await?,
    ))
}

pub async fn trash_index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<TrashListQuery>,
) -> laravel::Result<Json<TrashPageDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        recycle_bin::list_trash(&auth, query.project_id.as_deref(), query.cursor.as_deref()).await?,
    ))
}

pub async fn trash_policy(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<TrashPolicyDto>> {
    let auth = principal.auth_user();
    let input = recycle_bin_support::decode_trash_policy(body.as_ref())?;
    Ok(Json(recycle_bin::set_trash_policy(&auth, input).await?))
}

pub async fn trash_action(
    Authenticated(principal): Authenticated<Principal>,
    Params((id, action)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<TrashActionDto>> {
    let auth = principal.auth_user();
    let asset_id = recycle_bin_support::parse_uuid_input(&id)?;
    let input = recycle_bin_support::decode_trash_action(body.as_ref())?;
    Ok(Json(recycle_bin::trash_action(&auth, asset_id, &action, input).await?))
}

pub async fn governance_index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<RecycleBinQuery>,
) -> laravel::Result<Json<RecycleBinPageDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        recycle_bin::list_recycle_bin(
            &auth,
            query.module.as_deref(),
            query.project_id.as_deref(),
            query.cursor.as_deref(),
        )
        .await?,
    ))
}

pub async fn governance_restore(
    Authenticated(principal): Authenticated<Principal>,
    Params((module, id)): Params<(String, String)>,
) -> laravel::Result<Json<RecycleActionDto>> {
    let auth = principal.auth_user();
    let item_id = recycle_bin_support::parse_uuid_input(&id)?;
    Ok(Json(recycle_bin::governance_restore(&auth, &module, item_id).await?))
}

pub async fn governance_purge(
    Authenticated(principal): Authenticated<Principal>,
    Params((module, id)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<RecycleActionDto>> {
    let auth = principal.auth_user();
    let item_id = recycle_bin_support::parse_uuid_input(&id)?;
    let phrase = recycle_bin_support::decode_governance_purge(body.as_ref())?;
    Ok(Json(
        recycle_bin::governance_purge(&auth, &module, item_id, &phrase).await?,
    ))
}
