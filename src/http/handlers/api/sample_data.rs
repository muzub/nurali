use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::sample_data::{
    DeleteSampleDataResultDto, PurgeSampleResponsesResultDto, SampleDataStatusDto, SampleResponsesStatsDto,
};
use crate::http::handlers::sample_data_support;
use crate::services::sample_data as sample_data_service;
use crate::support::AppError;

pub async fn show(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<SampleDataStatusDto>> {
    let auth = principal.auth_user();

    Ok(Json(sample_data_service::status(&auth).await?))
}

pub async fn generate(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<SampleDataStatusDto>> {
    let auth = principal.auth_user();
    sample_data_support::ensure_empty_or_json(body.as_ref())?;

    Ok(Json(sample_data_service::generate(&auth).await?))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<DeleteSampleDataResultDto>> {
    let auth = principal.auth_user();
    let request = sample_data_support::decode_api_delete_request(body.as_ref())?;
    if !request.acknowledge {
        return Err(AppError::ConfirmationRequired.into());
    }

    Ok(Json(sample_data_service::delete(&auth).await?))
}

pub async fn sample_responses_stats(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<SampleResponsesStatsDto>> {
    let auth = principal.auth_user();
    Ok(Json(sample_data_service::sample_responses_stats(&auth).await?))
}

pub async fn purge_sample_responses(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<PurgeSampleResponsesResultDto>> {
    let auth = principal.auth_user();
    Ok(Json(sample_data_service::purge_sample_responses(&auth).await?))
}
