use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{PERM_APPROVE, PERM_RESPONSES, Principal};
use crate::dto::pages::{
    ResponseAbilitiesDto, ResponsesPageQuery, ReviewActionRequest, SubmissionDto, SubmissionListDto,
    SubmissionListQuery,
};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::pages as page_service;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ResponsesPageQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    page_service::ensure_responses_permission(&auth)?;
    let pages = page_service::list_pages(&auth).await?.pages;
    let selected_page_id = match query
        .page
        .as_deref()
        .or(query.asset.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };

    let (list, selected): (SubmissionListDto, Option<SubmissionDto>) = if let Some(page_id) = selected_page_id {
        let list = page_service::list_submissions(
            &auth,
            page_id,
            SubmissionListQuery {
                page: Some(query.page_no.unwrap_or(1)),
                limit: Some(20),
                status: None,
            },
        )
        .await?;
        let selected = match query
            .submission
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(raw) => Some(page_service::get_submission(&auth, page_id, parse_uuid(raw)?).await?),
            None => None,
        };
        (list, selected)
    } else {
        (
            SubmissionListDto {
                submissions: Vec::new(),
                page: 1,
                limit: 20,
                total: 0,
                total_pages: 1,
            },
            None,
        )
    };

    let pagination = serde_json::json!({
        "page": list.page,
        "limit": list.limit,
        "total": list.total,
        "total_pages": list.total_pages,
    });
    let abilities = ResponseAbilitiesDto {
        review: auth.has_permission(PERM_RESPONSES),
        decide: auth.has_permission(PERM_APPROVE),
    };

    Ok(inertia::render(
        "Responses/Index",
        props! {
            pages,
            selected_page_id,
            submissions => list.submissions,
            pagination,
            selected,
            abilities,
        },
    ))
}

pub async fn update_status(
    Authenticated(principal): Authenticated<Principal>,
    Params(submission): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    page_service::ensure_responses_permission(&auth)?;
    let request: ReviewActionRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let updated = page_service::review_submission_by_id(&auth, submission_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Submission updated.")?;

    Ok(Redirect::to(format!(
        "/responses?page={}&submission={}",
        updated.asset_id, updated.id
    )))
}
