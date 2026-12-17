use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::de::DeserializeOwned;

use crate::auth::Principal;
use crate::dto::shared_reports::{CreateReportGrantRequest, CreateReportGrantResponse};
use crate::services::shared_reports as shared_report_service;
use crate::support::AppError;

const MAX_GRANT_BODY_BYTES: usize = 16 * 1024;

fn invalid_payload() -> AppError {
    AppError::InvalidBodyMessage("Invalid JSON payload".to_owned())
}

fn decode_grant_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.len() > MAX_GRANT_BODY_BYTES {
        return Err(invalid_payload());
    }
    serde_json::from_slice(body).map_err(|_| invalid_payload())
}

pub async fn create(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    body: Bytes,
) -> laravel::Result<Created<CreateReportGrantResponse>> {
    let asset_id = Uuid::parse_str(asset.trim()).map_err(|_| AppError::InvalidAssetId)?;
    let auth = principal.auth_user();
    let request: CreateReportGrantRequest = decode_grant_body(body.as_ref())?;
    let (token, grant) = shared_report_service::create_grant(
        &auth,
        asset_id,
        request.submission_id.as_deref(),
        request.expires_in_minutes,
    )
    .await?;
    Ok(Created(CreateReportGrantResponse { token, grant }))
}

pub async fn revoke(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, grant_id)): Params<(String, String)>,
) -> laravel::Result<NoContent> {
    let asset_id = Uuid::parse_str(asset.trim()).map_err(|_| AppError::InvalidAssetId)?;
    let grant_id = Uuid::parse_str(grant_id.trim()).map_err(|_| AppError::InvalidGrantId)?;
    let auth = principal.auth_user();
    shared_report_service::revoke_grant(&auth, asset_id, grant_id).await?;
    Ok(NoContent)
}
