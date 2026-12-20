use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::NoContent;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::member_grants::{GrantInput, ServiceGrantDto, ServiceGrantListDto};
use crate::services::member_grants as grant_service;
use crate::support::{AppError, parse_uuid};

const MAX_GRANT_BODY_BYTES: usize = 32 * 1024;

#[laravel::query]
#[derive(Debug, Default)]
pub struct MemberGrantQuery {
    pub member_id: Option<String>,
}

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<MemberGrantQuery>,
) -> laravel::Result<Json<ServiceGrantListDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        grant_service::list_grants(&auth, query.member_id.as_deref()).await?,
    ))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<ServiceGrantDto>> {
    if body.is_empty() || body.len() > MAX_GRANT_BODY_BYTES {
        return Err(AppError::InvalidBody.into());
    }
    let input: GrantInput = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidBody)?;
    let auth = principal.auth_user();
    Ok(Json(grant_service::upsert_grant(&auth, input).await?))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<NoContent> {
    let grant_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    grant_service::revoke_grant(&auth, grant_id).await?;
    Ok(NoContent)
}
