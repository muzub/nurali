use laravel::http::Response;
use laravel::prelude::*;

use crate::dto::submission_actions::PublicActionPreviewDto;
use crate::services::submission_actions as action_service;

const NO_STORE: &str = "private, no-store";

#[laravel::query]
#[derive(Debug, Clone, Default)]
pub struct ActionTokenQuery {
    pub token: Option<String>,
}

fn resolve_token(path_token: Option<String>, query_token: Option<String>) -> Option<String> {
    path_token
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .or_else(|| {
            query_token
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        })
}

pub async fn preview(
    Params(token): Params<String>,
    Query(query): Query<ActionTokenQuery>,
) -> laravel::Result<Response> {
    let resolved = resolve_token(Some(token), query.token);
    let preview = action_service::preview_action(resolved.as_deref()).await?;
    Ok(Json(preview).with_header("cache-control", NO_STORE))
}

pub async fn preview_missing(Query(query): Query<ActionTokenQuery>) -> laravel::Result<Response> {
    let resolved = resolve_token(None, query.token);
    let preview = action_service::preview_action(resolved.as_deref()).await?;
    Ok(Json(preview).with_header("cache-control", NO_STORE))
}

pub async fn execute(
    Params(token): Params<String>,
    Query(query): Query<ActionTokenQuery>,
) -> laravel::Result<Json<PublicActionPreviewDto>> {
    let resolved = resolve_token(Some(token), query.token);
    action_service::execute_signed_action(resolved.as_deref()).await?;
    Err(crate::support::AppError::AuthenticatedReviewRequired.into())
}

pub async fn execute_missing(Query(query): Query<ActionTokenQuery>) -> laravel::Result<Json<PublicActionPreviewDto>> {
    let resolved = resolve_token(None, query.token);
    action_service::execute_signed_action(resolved.as_deref()).await?;
    Err(crate::support::AppError::AuthenticatedReviewRequired.into())
}
