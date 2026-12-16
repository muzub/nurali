use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::workspace_settings::{
    FeatureDto, FeatureListDto, SetFeatureInput, UpdateFeatureRequest, UpdateWorkspaceSettingsInput,
    UpdateWorkspaceSettingsRequest, WorkspaceSettingsDto,
};
use crate::services::workspace_settings;

pub async fn show(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<WorkspaceSettingsDto>> {
    let auth = principal.auth_user();

    Ok(Json(workspace_settings::get(&auth).await?))
}

pub async fn update(
    Authenticated(principal): Authenticated<Principal>,
    Valid(request): Valid<UpdateWorkspaceSettingsRequest>,
) -> laravel::Result<Json<WorkspaceSettingsDto>> {
    let auth = principal.auth_user();

    Ok(Json(
        workspace_settings::update(&auth, UpdateWorkspaceSettingsInput::from(request)).await?,
    ))
}

pub async fn features(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Json<FeatureListDto>> {
    let auth = principal.auth_user();

    Ok(Json(workspace_settings::list_features(&auth).await?))
}

pub async fn update_feature(
    Authenticated(principal): Authenticated<Principal>,
    Params(key): Params<String>,
    Valid(request): Valid<UpdateFeatureRequest>,
) -> laravel::Result<Json<FeatureDto>> {
    let auth = principal.auth_user();

    Ok(Json(
        workspace_settings::set_feature(&auth, &key, SetFeatureInput::from(request)).await?,
    ))
}
