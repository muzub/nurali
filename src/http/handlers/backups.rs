use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Response;
use laravel::inertia;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::http::handlers::backup_support;
use crate::services::backup as backup_service;
use crate::support::errors::web_validation;

pub async fn export(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let export = backup_service::export(&auth).await?;

    Ok(backup_support::download_response(&export.file_name, export.json))
}

pub async fn restore(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    backup_service::ensure_super_admin(&auth).map_err(web_validation)?;
    let request = backup_support::decode_restore_request(body.as_ref()).map_err(web_validation)?;
    backup_service::restore(&auth, request.backup, request.acknowledge, &request.phrase)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Backup berhasil dipulihkan. Data workspace telah diganti.")?;

    Ok(Redirect::to("/settings/backup"))
}
