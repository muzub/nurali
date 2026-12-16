use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::Sometimes;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceSettingsDto {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub timezone: String,
    pub default_role_id: String,
    pub google_auth_allowed_domain: String,
    pub google_oauth_client_id: String,
    pub google_oauth_client_secret_set: bool,
    pub google_oauth_redirect_uri: String,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeatureDto {
    pub key: String,
    pub label: String,
    pub description: String,
    pub enabled: bool,
    pub experimental: bool,
    pub super_admin_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeatureListDto {
    pub features: Vec<FeatureDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceSettingsAbilitiesDto {
    pub update_settings: bool,
    pub update_features: bool,
}

#[derive(Debug, Clone)]
pub struct UpdateWorkspaceSettingsInput {
    pub name: Option<String>,
    pub timezone: Option<String>,
    pub default_role_id: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct SetFeatureInput {
    pub enabled: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateWorkspaceSettingsRequest {
    #[validate(max_length(255))]
    pub name: Sometimes<Option<String>>,
    #[validate(max_length(64))]
    pub timezone: Sometimes<Option<String>>,
    #[validate(max_length(64))]
    pub default_role_id: Sometimes<Option<String>>,
}

impl From<UpdateWorkspaceSettingsRequest> for UpdateWorkspaceSettingsInput {
    fn from(request: UpdateWorkspaceSettingsRequest) -> Self {
        Self {
            name: sent_value(request.name),
            timezone: sent_value(request.timezone),
            default_role_id: sent_value(request.default_role_id),
        }
    }
}

fn sent_value(field: Sometimes<Option<String>>) -> Option<String> {
    match field {
        Sometimes::Missing => None,
        Sometimes::Present(value) => Some(value.unwrap_or_default()),
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateFeatureRequest {
    pub enabled: bool,
}

impl From<UpdateFeatureRequest> for SetFeatureInput {
    fn from(request: UpdateFeatureRequest) -> Self {
        Self {
            enabled: request.enabled,
        }
    }
}
