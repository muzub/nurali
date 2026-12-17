use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Response;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::backup::{BackupPreviewDto, RestoreBackupResultDto};
use crate::http::handlers::backup_support;
use crate::services::backup as backup_service;

pub async fn export(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let export = backup_service::export(&auth).await?;

    Ok(backup_support::download_response(&export.file_name, export.json))
}

pub async fn preview(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<BackupPreviewDto>> {
    let auth = principal.auth_user();
    backup_service::ensure_super_admin(&auth)?;
    let backup = backup_support::decode_preview_request(body.as_ref())?;

    Ok(Json(backup_service::preview(&auth, backup).await?))
}

pub async fn restore(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<RestoreBackupResultDto>> {
    let auth = principal.auth_user();
    backup_service::ensure_super_admin(&auth)?;
    let request = backup_support::decode_restore_request(body.as_ref())?;

    Ok(Json(
        backup_service::restore(&auth, request.backup, request.acknowledge, &request.phrase).await?,
    ))
}
