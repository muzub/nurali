use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::page_templates::{ApplyPageTemplateRequest, PageTemplateCatalogDto};
use crate::dto::pages::PageDetailDto;
use crate::http::handlers::master_data_support::decode_json;
use crate::services::page_templates as template_service;
use crate::services::pages as page_service;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<PageTemplateCatalogDto>> {
    let auth = principal.auth_user();
    Ok(Json(template_service::catalog_for(&auth).await?))
}

pub async fn apply(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<PageDetailDto>> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: ApplyPageTemplateRequest = decode_json(body.as_ref())?;
    Ok(Json(
        page_service::apply_page_template(
            &auth,
            page_id,
            request.template_id.as_deref(),
            request.expected_revision,
        )
        .await?,
    ))
}
