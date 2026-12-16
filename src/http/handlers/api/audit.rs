use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::audit::{AuditListDto, AuditQuery};
use crate::services::audit;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<AuditQuery>,
) -> laravel::Result<Json<AuditListDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        audit::list_events(&auth, query.limit.as_deref(), query.offset.as_deref()).await?,
    ))
}
