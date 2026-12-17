use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Response;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::reports::{CreateExportJobWebRequest, ReportsPageQuery};
use crate::http::handlers::master_data_support::decode_json;
use crate::http::handlers::report_support;
use crate::services::reports as report_service;
use crate::support::errors::web_validation;
use crate::support::{AppError, parse_uuid};

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<ReportsPageQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let abilities = report_service::abilities(&auth);
    let pages = report_service::list_report_pages(&auth).await?;
    let selected_page_id = match query.page.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };
    let jobs = match selected_page_id {
        Some(page_id) => report_service::list_export_jobs(&auth, page_id).await?.jobs,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "Reports/Index",
        props! {
            pages,
            selected_page_id,
            jobs,
            abilities,
        },
    ))
}

pub async fn store_export(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreateExportJobWebRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let asset_id = request.asset_id.ok_or_else(|| {
        web_validation(AppError::ValidationFailed {
            field: "asset_id".to_owned(),
            message: "asset_id is required".to_owned(),
        })
    })?;
    report_service::create_export_job_web(&auth, asset_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Export created.")?;

    Ok(Redirect::to(format!("/reports?page={asset_id}")))
}

pub async fn download(
    Authenticated(principal): Authenticated<Principal>,
    Params(token): Params<String>,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let file = report_service::download_export(&auth, &token).await?;
    Ok(report_support::file_response(file))
}
