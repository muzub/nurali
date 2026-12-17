use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::job_center::{JobDto, JobListQuery, JobPageDto};
use crate::http::handlers::job_center_support;
use crate::services::job_center;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<JobListQuery>,
) -> laravel::Result<Json<JobPageDto>> {
    let auth = principal.auth_user();

    Ok(Json(job_center::list(&auth, query).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params((kind, id)): Params<(String, String)>,
) -> laravel::Result<Json<JobDto>> {
    let auth = principal.auth_user();
    let job_id = job_center::parse_job_id(&id)?;

    Ok(Json(job_center::get(&auth, &kind, job_id).await?))
}

pub async fn action(
    Authenticated(principal): Authenticated<Principal>,
    Params((kind, id, action)): Params<(String, String, String)>,
    body: Bytes,
) -> laravel::Result<Json<JobDto>> {
    let auth = principal.auth_user();
    let job_id = job_center::parse_job_id(&id)?;
    let request = job_center_support::decode_action_request(body.as_ref())?;

    Ok(Json(job_center::change(&auth, &kind, job_id, &action, request).await?))
}
