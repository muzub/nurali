use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SETTINGS, Principal};
use crate::dto::html_sandbox::{
    ActivatePageHtmlRequest, DeletePageHtmlQuery, PublicHtmlQuery, SavePageHtmlRequest, ValidateHtmlInput,
};
use crate::dto::master_data::{CreateDatasetInput, CreateDatasetRequest, DatasetDto};
use crate::dto::page_readiness::PageReadinessRequest;
use crate::dto::page_templates::{ApplyPageTemplateRequest, PageTemplateDto};
use crate::dto::pages::{CreatePageRequest, PageDetailDto, UpdatePageDraftRequest};
use crate::dto::projects::ListProjectsInput;
use crate::dto::tickets::{StageTagCatalogDto, StageTagUpdateRequest};
use crate::http::handlers::master_data_support::decode_json;
use crate::services::html_sandbox;
use crate::services::master_data;
use crate::services::page_readiness as readiness_service;
use crate::services::page_templates as template_service;
use crate::services::pages as page_service;
use crate::services::projects as project_service;
use crate::services::tickets as ticket_service;
use crate::support::AppError;
use crate::support::errors::web_validation;
use crate::support::parse_uuid;

async fn lookup_datasets(auth: &AuthUser) -> Result<Vec<DatasetDto>, AppError> {
    match master_data::list_datasets(auth, None).await {
        Ok(list) => Ok(list.datasets),
        Err(AppError::Forbidden) => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_index(
    pages: Vec<crate::dto::shortlinks::AssetDto>,
    selected: Option<PageDetailDto>,
    projects: Vec<crate::dto::projects::ProjectDto>,
    abilities: crate::dto::pages::PageAbilitiesDto,
    datasets: Vec<DatasetDto>,
    stage_tags: Option<StageTagCatalogDto>,
    can_manage_stage_tags: bool,
    page_templates: Vec<PageTemplateDto>,
) -> Page {
    inertia::render(
        "Pages/Index",
        props! {
            pages,
            selected,
            projects,
            abilities,
            datasets,
            stage_tags,
            can_manage_stage_tags,
            page_templates,
        },
    )
}

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = page_service::list_pages(&auth).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = page_service::abilities(&auth);
    let datasets = lookup_datasets(&auth).await.map_err(web_validation)?;

    Ok(render_index(
        list.pages,
        None,
        projects.projects,
        abilities,
        datasets,
        None,
        false,
        template_service::catalog(),
    ))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Page> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let detail = page_service::get_page(&auth, page_id).await?;
    let list = page_service::list_pages(&auth).await?;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true }).await?;
    let abilities = page_service::abilities(&auth);
    let datasets = lookup_datasets(&auth).await.map_err(web_validation)?;
    let stage_tags = ticket_service::list_stage_tags(&auth, page_id).await.ok();
    let can_manage_stage_tags = stage_tags.is_some()
        && auth.has_permission(PERM_SETTINGS)
        && auth.has_permission(PERM_RESPONSES)
        && auth.has_permission(PERM_APPROVE);

    Ok(render_index(
        list.pages,
        Some(detail),
        projects.projects,
        abilities,
        datasets,
        stage_tags,
        can_manage_stage_tags,
        template_service::catalog(),
    ))
}

fn decode_stage_tag_web_body(body: &[u8]) -> Result<StageTagUpdateRequest, AppError> {
    if body.is_empty() || body.len() > 4096 {
        return Err(AppError::StageTagBadRequest);
    }
    serde_json::from_slice(body).map_err(|_| AppError::StageTagBadRequest)
}

pub async fn create_stage_tag(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_web_body(body.as_ref()).map_err(web_validation)?;
    ticket_service::create_stage_tag(&auth, page_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Stage tag ditambahkan.")?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn update_stage_tag(
    Authenticated(principal): Authenticated<Principal>,
    Params((page, tag)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let tag_id = laravel::str::Uuid::parse_str(tag.trim()).map_err(|_| crate::support::AppError::StageTagNotFound)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_web_body(body.as_ref()).map_err(web_validation)?;
    ticket_service::update_stage_tag(&auth, page_id, tag_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Stage tag diperbarui.")?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn delete_stage_tag(
    Authenticated(principal): Authenticated<Principal>,
    Params((page, tag)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let tag_id = laravel::str::Uuid::parse_str(tag.trim()).map_err(|_| crate::support::AppError::StageTagNotFound)?;
    let auth = principal.auth_user();
    let request = decode_stage_tag_web_body(body.as_ref()).map_err(web_validation)?;
    ticket_service::delete_stage_tag(&auth, page_id, tag_id, request)
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "Stage tag dihapus.")?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn create_lookup_dataset(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let request: CreateDatasetRequest = decode_json(body.as_ref())?;
    let detail = master_data::create_dataset(&auth, CreateDatasetInput::from(request)).await?;

    Ok(Json(detail.dataset).with_header("cache-control", "private, no-store"))
}

const READINESS_MAX_BODY_BYTES: usize = 64 * 1024;

pub async fn readiness(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Response> {
    let page_id = parse_uuid(&page).map_err(|_| AppError::InvalidInput("Invalid asset identifier".to_owned()))?;
    let auth = principal.auth_user();
    if body.is_empty() || body.len() > READINESS_MAX_BODY_BYTES {
        return Err(AppError::InvalidInput("Save the draft and provide its current revision".to_owned()).into());
    }
    let request: PageReadinessRequest = serde_json::from_slice(body.as_ref())
        .map_err(|_| AppError::InvalidInput("Save the draft and provide its current revision".to_owned()))?;
    let report = readiness_service::check_readiness(&auth, page_id, request).await?;
    Ok(Json(report).with_header("cache-control", "private, no-store"))
}

pub async fn store(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreatePageRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let detail = page_service::create_page(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page created.")?;

    Ok(Redirect::to(format!("/pages/{}", detail.asset.id)))
}

pub async fn update_draft(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: UpdatePageDraftRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    page_service::update_draft(&auth, page_id, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Draft saved.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn apply_template(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: ApplyPageTemplateRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    page_service::apply_page_template(
        &auth,
        page_id,
        request.template_id.as_deref(),
        request.expected_revision,
    )
    .await
    .map_err(web_validation)?;

    inertia::flash("toast", "Template halaman diterapkan.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn validate_html(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Response> {
    let auth = principal.auth_user();
    let input: ValidateHtmlInput = serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidPayload)?;
    let result = html_sandbox::validate_html_for_page_editor(&auth, &input).await?;
    Ok(Json(result).with_header("cache-control", "private, no-store"))
}

pub async fn html_preview(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    Query(query): Query<PublicHtmlQuery>,
) -> laravel::Result<Response> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let document = page_service::draft_html_document(&auth, page_id).await?;
    let body = html_sandbox::html_document(&document.source, &document.fields, query.bridge_token.as_deref());
    Ok(Response::new(body).with_headers([
        ("content-type", "text/html; charset=utf-8"),
        ("cache-control", "private, no-store"),
        ("content-security-policy", html_sandbox::SANDBOX_HTML_CSP),
        (
            "permissions-policy",
            "geolocation=(), microphone=(), camera=(), payment=()",
        ),
    ]))
}

pub async fn store_html(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: SavePageHtmlRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    page_service::save_page_html(
        &auth,
        page_id,
        request.expected_revision,
        request.file_name.as_deref(),
        request.html.as_deref(),
    )
    .await
    .map_err(web_validation)?;
    inertia::flash("toast", "HTML disimpan sebagai pratinjau.")?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn activate_html(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let request: ActivatePageHtmlRequest = decode_json(body.as_ref()).map_err(web_validation)?;
    let active = request.active.unwrap_or(true);
    page_service::set_page_html_active(&auth, page_id, request.expected_revision, active)
        .await
        .map_err(web_validation)?;
    inertia::flash(
        "toast",
        if active {
            "Pengumpulan HTML diaktifkan."
        } else {
            "HTML dikembalikan ke pratinjau."
        },
    )?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn delete_html(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
    Query(query): Query<DeletePageHtmlQuery>,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    let expected_revision =
        page_service::parse_expected_revision(query.expected_revision.as_deref()).map_err(web_validation)?;
    page_service::remove_page_html(&auth, page_id, Some(expected_revision))
        .await
        .map_err(web_validation)?;
    inertia::flash("toast", "HTML dihapus.")?;
    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn publish(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    page_service::publish_page(&auth, page_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page published.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}

pub async fn deactivate(
    Authenticated(principal): Authenticated<Principal>,
    Params(page): Params<String>,
) -> laravel::Result<Redirect> {
    let page_id = parse_uuid(&page)?;
    let auth = principal.auth_user();
    page_service::deactivate_page(&auth, page_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Page deactivated.")?;

    Ok(Redirect::to(format!("/pages/{page_id}")))
}
