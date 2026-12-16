use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;
use serde_json::json;

use crate::auth::Principal;
use crate::dto::api_tokens::{ApiTokenListDto, CreateApiTokenResponse};
use crate::http::handlers::api_tokens_support::decode_create_request;
use crate::services::api_tokens as api_token_service;
use crate::support::parse_uuid;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<ApiTokenListDto>> {
    let auth = principal.auth_user();

    Ok(Json(api_token_service::list_api_tokens(&auth).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<CreateApiTokenResponse>> {
    let auth = principal.auth_user();
    let request = decode_create_request(body.as_ref())?;

    Ok(Created(api_token_service::create_api_token(&auth, request).await?))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<serde_json::Value>> {
    let token_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    api_token_service::revoke_api_token(&auth, token_id).await?;

    Ok(Json(json!({ "status": "ok" })))
}
