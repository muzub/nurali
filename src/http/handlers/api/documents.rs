use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::http::Created;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::documents::{
    DeleteDocumentTemplateResponse, DeleteTemplateQuery, DocumentSettingsResponse, DocumentTemplateListResponse,
    DocumentTemplateResponse, TemplateListQuery,
};
use crate::http::handlers::document_support;
use crate::services::documents;
use crate::support::{AppError, parse_uuid};

pub async fn preview_docx(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let request = document_support::decode_preview_docx_request(body.as_ref())?;
    let download = documents::preview_docx(&auth, request).await?;
    Ok(document_support::docx_file_response(
        &download.file_name,
        download.bytes,
        None,
    ))
}

pub async fn settings_show(
    Authenticated(principal): Authenticated<Principal>,
) -> laravel::Result<Json<DocumentSettingsResponse>> {
    let auth = principal.auth_user();
    let settings = documents::get_document_settings(&auth).await?;
    Ok(Json(DocumentSettingsResponse { settings }))
}

pub async fn settings_update(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Json<DocumentSettingsResponse>> {
    let auth = principal.auth_user();
    let request = document_support::decode_update_settings_request(body.as_ref())?;
    let settings = documents::update_document_settings(&auth, request).await?;
    Ok(Json(DocumentSettingsResponse { settings }))
}

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<TemplateListQuery>,
) -> laravel::Result<Json<DocumentTemplateListResponse>> {
    let auth = principal.auth_user();
    let asset_id = query
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            query
                .asset_id_camel
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        });
    let active_only = query
        .active_only
        .as_deref()
        .map(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1"))
        .unwrap_or(false);
    Ok(Json(documents::list_templates(&auth, asset_id, active_only).await?))
}

pub async fn store(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Created<DocumentTemplateResponse>> {
    let auth = principal.auth_user();
    let request = document_support::decode_create_template_request(body.as_ref())?;
    Ok(Created(documents::create_template(&auth, request.input).await?))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Json<DocumentTemplateResponse>> {
    let template_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    Ok(Json(documents::get_template(&auth, template_id).await?))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    body: Bytes,
) -> laravel::Result<Json<DocumentTemplateResponse>> {
    let template_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let request = document_support::decode_update_template_request(body.as_ref())?;
    Ok(Json(documents::update_template(&auth, template_id, request).await?))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    Query(query): Query<DeleteTemplateQuery>,
    body: Bytes,
) -> laravel::Result<Json<DeleteDocumentTemplateResponse>> {
    let template_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let expected_revision = match document_support::parse_expected_revision_query(query.expected_revision.as_deref())? {
        Some(revision) => Some(revision),
        None => document_support::parse_expected_revision_body(body.as_ref())?,
    };
    let Some(expected_revision) = expected_revision else {
        return Err(AppError::InvalidInput("expected_revision is required".to_owned()).into());
    };
    Ok(Json(
        documents::delete_template(&auth, template_id, Some(expected_revision)).await?,
    ))
}
