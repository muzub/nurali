use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Response;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::officers::{
    BulkReassignRequest, BulkReassignResultDto, ClaimResultDto, EligibleAssigneesDto, EligibleAssigneesQuery,
    OfficersKpiQuery,
};
use crate::services::officers as officer_service;
use crate::support::{AppError, parse_uuid};

const MAX_REASSIGN_BODY_BYTES: usize = 64 * 1024;
const NO_STORE: &str = "private, no-store";

pub async fn eligible_assignees_asset(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
) -> laravel::Result<Json<EligibleAssigneesDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(
        officer_service::list_eligible_assignees(&auth, Some(asset_id)).await?,
    ))
}

pub async fn eligible_assignees(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<EligibleAssigneesQuery>,
) -> laravel::Result<Json<EligibleAssigneesDto>> {
    let auth = principal.auth_user();
    let asset_id = match query
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };
    Ok(Json(officer_service::list_eligible_assignees(&auth, asset_id).await?))
}

pub async fn reassign(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<BulkReassignResultDto>> {
    if body.is_empty() || body.len() > MAX_REASSIGN_BODY_BYTES {
        return Err(AppError::InvalidBody.into());
    }
    let request: BulkReassignRequest = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidBody)?;
    let auth = principal.auth_user();
    Ok(Json(officer_service::bulk_reassign(&auth, request).await?))
}

pub async fn kpi(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<OfficersKpiQuery>,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let report = officer_service::officers_kpi(&auth, query).await?;
    Ok(Json(report).with_header("cache-control", NO_STORE))
}

pub async fn claim(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<ClaimResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        officer_service::claim_submission(&auth, asset_id, submission_id).await?,
    ))
}
