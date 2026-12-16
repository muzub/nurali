use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::http::handlers::message_templates_support::decode_save_request;
use crate::services::message_templates;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let document = message_templates::load(&auth).await?;

    Ok(Json(document).with_header("cache-control", "no-store"))
}

pub async fn update(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    message_templates::ensure_save_permission(&auth)?;
    let request = decode_save_request(body.as_ref())?;
    let document = message_templates::save(&auth, request).await?;

    Ok(Json(document).with_header("cache-control", "no-store"))
}
