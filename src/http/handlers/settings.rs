use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{PERM_USERS, Principal};
use crate::dto::workspace_settings::{
    SetFeatureInput, UpdateFeatureRequest, UpdateWorkspaceSettingsInput, UpdateWorkspaceSettingsRequest,
};
use crate::http::handlers::api_tokens_support::decode_create_request;
use crate::http::handlers::document_support;
use crate::http::handlers::message_templates_support::decode_save_request;
use crate::services::{
    api_tokens as api_token_service, audit, documents, message_templates, roles as role_service, workspace_settings,
};
use crate::support::errors::web_validation;
use crate::support::{AppError, parse_uuid};

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "general").await
}

pub async fn tab(
    Authenticated(principal): Authenticated<Principal>,
    Params(tab): Params<String>,
) -> laravel::Result<Page> {
    match tab.as_str() {
        "general" | "features" => render_settings(principal, &tab).await,
        "templates" | "message-templates" => render_settings(principal, "templates").await,
        "documents" | "document-studio" => render_settings(principal, "documents").await,
        "audit" => render_settings(principal, "audit").await,
        "api-tokens" | "api_tokens" => render_settings(principal, "api-tokens").await,
        _ => Err(laravel::abort(404)),
    }
}

pub async fn message_templates_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "templates").await
}

pub async fn documents_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "documents").await
}

pub async fn api_tokens_tab(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "api-tokens").await
}

pub async fn create_api_token(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = decode_create_request(body.as_ref()).map_err(web_validation)?;
    let response = api_token_service::create_api_token(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "API token created.")?;
    inertia::flash("api_token_raw", response.raw_token)?;

    Ok(Redirect::to("/settings/api-tokens"))
}

pub async fn revoke_api_token(
    Authenticated(principal): Authenticated<Principal>,
    Params(id): Params<String>,
) -> laravel::Result<Redirect> {
    let token_id = parse_uuid(&id).map_err(web_validation)?;
    let auth = principal.auth_user();
    api_token_service::revoke_api_token(&auth, token_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "API token revoked.")?;

    Ok(Redirect::to("/settings/api-tokens"))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<UpdateWorkspaceSettingsRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    workspace_settings::update(&auth, UpdateWorkspaceSettingsInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Settings saved.")?;

    Ok(redirect!(index))
}

pub async fn update_feature(
    Authenticated(principal): Authenticated<Principal>,
    Params(key): Params<String>,
    Valid(request): Valid<UpdateFeatureRequest>,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    workspace_settings::set_feature(&auth, &key, SetFeatureInput::from(request))
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Feature updated.")?;

    Ok(redirect!(index))
}

pub async fn update_message_templates(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    message_templates::ensure_save_permission(&auth).map_err(web_validation)?;
    let request = decode_save_request(body.as_ref()).map_err(web_validation)?;
    message_templates::save(&auth, request).await.map_err(web_validation)?;

    inertia::flash("toast", "Message templates saved.")?;

    Ok(Redirect::to("/settings/templates"))
}

pub async fn update_document_settings(
    Authenticated(principal): Authenticated<Principal>,
    body: Bytes,
) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request = document_support::decode_update_settings_request(body.as_ref()).map_err(web_validation)?;
    documents::update_document_settings(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Document settings saved.")?;

    Ok(Redirect::to("/settings/documents"))
}

async fn render_settings(principal: Principal, tab: &str) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let settings = workspace_settings::get(&auth).await?;
    let feature_list = workspace_settings::list_features(&auth).await?;
    let templates = message_templates::load(&auth).await?;
    let document_settings = match documents::get_document_settings(&auth).await {
        Ok(settings) => settings,
        Err(AppError::Forbidden | AppError::FeatureDisabled) => documents::default_settings(),
        Err(error) => return Err(error.into()),
    };
    let roles = if auth.has_permission(PERM_USERS) {
        role_service::list(&auth).await?.roles
    } else {
        Vec::new()
    };
    let abilities = workspace_settings::abilities(&auth);
    let audit_events = match audit::list_events(&auth, Some("100"), Some("0")).await {
        Ok(response) => response.events,
        Err(AppError::Forbidden) => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let api_tokens = api_token_service::list_api_tokens(&auth)
        .await
        .unwrap_or_default()
        .tokens;

    Ok(inertia::render(
        "Settings/Index",
        props! {
            settings,
            features => feature_list.features,
            message_templates => templates,
            document_settings,
            roles,
            abilities,
            audit_events,
            api_tokens,
            tab => tab.to_owned(),
        },
    ))
}
