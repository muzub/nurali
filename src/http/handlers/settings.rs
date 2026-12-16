use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::{PERM_USERS, Principal};
use crate::dto::workspace_settings::{
    SetFeatureInput, UpdateFeatureRequest, UpdateWorkspaceSettingsInput, UpdateWorkspaceSettingsRequest,
};
use crate::services::{roles as role_service, workspace_settings};
use crate::support::errors::web_validation;

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    render_settings(principal, "general").await
}

pub async fn tab(
    Authenticated(principal): Authenticated<Principal>,
    Params(tab): Params<String>,
) -> laravel::Result<Page> {
    match tab.as_str() {
        "general" | "features" => render_settings(principal, &tab).await,
        _ => Err(laravel::abort(404)),
    }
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

async fn render_settings(principal: Principal, tab: &str) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let settings = workspace_settings::get(&auth).await?;
    let feature_list = workspace_settings::list_features(&auth).await?;
    let roles = if auth.has_permission(PERM_USERS) {
        role_service::list(&auth).await?.roles
    } else {
        Vec::new()
    };
    let abilities = workspace_settings::abilities(&auth);

    Ok(inertia::render(
        "Settings/Index",
        props! {
            settings,
            features => feature_list.features,
            roles,
            abilities,
            tab => tab.to_owned(),
        },
    ))
}
