use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{PERM_CREATE, PERM_DELETE_OTHERS, PERM_DELETE_OWN, PERM_EDIT, Principal};
use crate::dto::documents::{DeleteTemplateQuery, DocumentStudioAbilitiesDto, DocumentStudioPageQuery};
use crate::http::handlers::document_support;
use crate::services::documents;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

pub async fn index(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<DocumentStudioPageQuery>,
) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let abilities = DocumentStudioAbilitiesDto {
        create: auth.has_permission(PERM_EDIT) || auth.has_permission(PERM_CREATE),
        edit: auth.has_permission(PERM_EDIT),
        delete: auth.has_permission(PERM_DELETE_OWN) || auth.has_permission(PERM_DELETE_OTHERS),
    };
    let pages = documents::list_studio_pages(&auth).await?;
    let selected_asset_id = match query
        .asset_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(raw) => Some(parse_uuid(raw)?),
        None => None,
    };
    let templates = match selected_asset_id {
        Some(asset_id) => {
            documents::list_templates(&auth, Some(&asset_id.to_string()), false)
                .await?
                .templates
        }
        None => Vec::new(),
    };
    let document_settings = documents::get_document_settings(&auth).await?;

    Ok(inertia::render(
        "Documents/Index",
        props! {
            pages,
            selected_asset_id,
            templates,
            document_settings,
            abilities,
        },
    ))
}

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

pub async fn store_template(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = document_support::decode_create_template_request(body.as_ref()).map_err(web_validation)?;
    let response = documents::create_template(&auth, request.input)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Document template created.")?;

    Ok(Redirect::to(format!(
        "/documents?asset_id={}",
        response.template.asset_id
    )))
}

pub async fn update_template(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let template_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let request = document_support::decode_update_template_request(body.as_ref()).map_err(web_validation)?;
    let response = documents::update_template(&auth, template_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Document template saved.")?;

    Ok(Redirect::to(format!(
        "/documents?asset_id={}",
        response.template.asset_id
    )))
}

pub async fn destroy_template(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
    Query(query): Query<DeleteTemplateQuery>,
) -> laravel::Result<Redirect> {
    let template_id = parse_uuid(&id)?;
    let auth = principal.auth_user();
    let expected_revision =
        document_support::parse_expected_revision_query(query.expected_revision.as_deref()).map_err(web_validation)?;
    let asset_id = documents::delete_template_web(&auth, template_id, expected_revision)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Document template deleted.")?;

    Ok(Redirect::to(format!("/documents?asset_id={asset_id}")))
}
