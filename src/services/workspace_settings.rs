use std::collections::HashMap;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

use crate::auth::{AuthUser, PERM_FEATURES, PERM_SETTINGS, PERM_USERS, ROLE_SUPER_ADMIN};
use crate::dto::workspace_settings::{
    FeatureDto, FeatureListDto, SetFeatureInput, UpdateWorkspaceSettingsInput, WorkspaceSettingsAbilitiesDto,
    WorkspaceSettingsDto,
};
use crate::services::audit;
use crate::support::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureDefinition {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default_enabled: bool,
    pub experimental: bool,
    pub super_admin_only: bool,
}

const FEATURE_CATALOG: &[FeatureDefinition] = &[
    FeatureDefinition {
        key: "pages",
        label: "Pages",
        description: "Formulir dan halaman publik",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "microsites",
        label: "Microsites",
        description: "Portal dan microsite publik",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "links",
        label: "Short Links",
        description: "Tautan pendek dan QR",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "master",
        label: "Master Data",
        description: "Dataset referensi dan opsi",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "reports",
        label: "Reports",
        description: "Laporan dan ekspor",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "approval",
        label: "Approval",
        description: "Alur persetujuan pengajuan",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "checkin",
        label: "Check-in",
        description: "Check-in lapangan",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "html",
        label: "HTML Sandbox",
        description: "Halaman HTML eksperimental",
        default_enabled: true,
        experimental: true,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "assets",
        label: "Asset Library",
        description: "Pustaka berkas workspace",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "randomSvg",
        label: "Random SVG",
        description: "Pola SVG acak",
        default_enabled: true,
        experimental: false,
        super_admin_only: true,
    },
    FeatureDefinition {
        key: "documentStudio",
        label: "Document Studio",
        description: "Template dan penerbitan dokumen",
        default_enabled: true,
        experimental: false,
        super_admin_only: false,
    },
    FeatureDefinition {
        key: "planner",
        label: "Planner",
        description: "Integrasi Microsoft Planner",
        default_enabled: false,
        experimental: false,
        super_admin_only: true,
    },
    FeatureDefinition {
        key: "googleSignIn",
        label: "Google Sign-In",
        description: "Login Google untuk operator dan pengunjung",
        default_enabled: false,
        experimental: false,
        super_admin_only: true,
    },
];

pub fn feature_catalog() -> &'static [FeatureDefinition] {
    FEATURE_CATALOG
}

pub fn find_feature(key: &str) -> Option<&'static FeatureDefinition> {
    FEATURE_CATALOG.iter().find(|definition| definition.key == key)
}

#[derive(db::FromRow)]
struct WorkspaceSettingsRow {
    id: Uuid,
    name: String,
    slug: String,
    timezone: String,
    default_role_id: Option<String>,
    google_auth_allowed_domain: String,
    google_oauth_client_id: String,
    google_oauth_client_secret_enc: String,
    google_oauth_redirect_uri: String,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct FeatureOverrideRow {
    feature_key: String,
    is_enabled: bool,
}

#[derive(db::FromRow)]
struct GoogleOAuthConfigRow {
    google_oauth_client_id: String,
    google_oauth_client_secret_enc: String,
    google_oauth_redirect_uri: String,
}

pub async fn get(auth: &AuthUser) -> Result<WorkspaceSettingsDto, AppError> {
    if !can_read_settings(auth) {
        return Err(AppError::Forbidden);
    }

    let row = find_workspace(auth.workspace_id)
        .await?
        .ok_or(AppError::WorkspaceNotFound)?;

    Ok(row_to_dto(row))
}

pub async fn update(auth: &AuthUser, input: UpdateWorkspaceSettingsInput) -> Result<WorkspaceSettingsDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let current = find_workspace(workspace_id).await?.ok_or(AppError::WorkspaceNotFound)?;

    let new_name = match input.name.as_deref() {
        Some(raw) => normalize_name(raw)?,
        None => current.name.clone(),
    };

    let new_timezone = match input.timezone.as_deref() {
        Some(raw) => normalize_timezone(raw)?,
        None => current.timezone.clone(),
    };

    let new_default_role_id = match input.default_role_id.as_deref() {
        Some(raw) => validate_default_role(workspace_id, raw).await?,
        None => current.default_role_id.unwrap_or_default(),
    };

    db::query!(
        "UPDATE workspaces
         SET name = {new_name}, timezone = {new_timezone}, default_role_id = {new_default_role_id},
             updated_at = now()
         WHERE id = {workspace_id}"
    )
    .update()
    .await?;

    let updated = get(auth).await?;
    let _ = audit::record_for(
        auth,
        "settings_updated",
        "workspace",
        &workspace_id.to_string(),
        serde_json::json!({ "name": &updated.name }),
    )
    .await;
    Ok(updated)
}

pub async fn list_features(auth: &AuthUser) -> Result<FeatureListDto, AppError> {
    if !can_read_features(auth) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT feature_key, is_enabled
         FROM workspace_features
         WHERE workspace_id = {workspace_id}"
    )
    .select_as::<FeatureOverrideRow>()
    .await?;
    let overrides: HashMap<String, bool> = rows.into_iter().map(|row| (row.feature_key, row.is_enabled)).collect();

    let features = feature_catalog()
        .iter()
        .map(|definition| {
            let enabled = overrides
                .get(definition.key)
                .copied()
                .unwrap_or(definition.default_enabled);
            feature_to_dto(definition, enabled)
        })
        .collect();

    Ok(FeatureListDto { features })
}

pub async fn set_feature(auth: &AuthUser, key: &str, input: SetFeatureInput) -> Result<FeatureDto, AppError> {
    if !auth.has_permission(PERM_FEATURES) {
        return Err(AppError::Forbidden);
    }

    let definition = find_feature(key).ok_or_else(|| AppError::Validation {
        field: "feature",
        message: "unknown feature".to_owned(),
    })?;

    if definition.super_admin_only && auth.role_id != ROLE_SUPER_ADMIN {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    if definition.key == "googleSignIn" && input.enabled {
        let config = db::query!(
            "SELECT google_oauth_client_id, google_oauth_client_secret_enc, google_oauth_redirect_uri
             FROM workspaces
             WHERE id = {workspace_id}"
        )
        .select_one_as::<GoogleOAuthConfigRow>()
        .await?;
        let configured = config.is_some_and(|config| {
            !config.google_oauth_client_id.trim().is_empty()
                && !config.google_oauth_client_secret_enc.trim().is_empty()
                && !config.google_oauth_redirect_uri.trim().is_empty()
        });
        if !configured {
            return Err(AppError::Validation {
                field: "enabled",
                message: "google sign-in is not configured".to_owned(),
            });
        }
    }

    let feature_key = definition.key;
    let enabled = input.enabled;
    db::query!(
        "INSERT INTO workspace_features (workspace_id, feature_key, is_enabled, updated_at)
         VALUES ({workspace_id}, {feature_key}, {enabled}, now())
         ON CONFLICT (workspace_id, feature_key) DO UPDATE
         SET is_enabled = EXCLUDED.is_enabled, updated_at = now()"
    )
    .insert()
    .await?;

    let _ = audit::record_for(
        auth,
        "feature_toggled",
        "feature",
        definition.key,
        serde_json::json!({ "enabled": enabled }),
    )
    .await;
    Ok(feature_to_dto(definition, enabled))
}

pub fn abilities(auth: &AuthUser) -> WorkspaceSettingsAbilitiesDto {
    WorkspaceSettingsAbilitiesDto {
        update_settings: auth.has_permission(PERM_SETTINGS),
        update_features: auth.has_permission(PERM_FEATURES) && auth.role_id == ROLE_SUPER_ADMIN,
    }
}

fn can_read_settings(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_SETTINGS) || auth.has_permission(PERM_USERS)
}

fn can_read_features(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_SETTINGS) || auth.has_permission(PERM_USERS) || auth.has_permission(PERM_FEATURES)
}

async fn find_workspace(workspace_id: Uuid) -> Result<Option<WorkspaceSettingsRow>, AppError> {
    let row = db::query!(
        "SELECT id, name, slug, timezone, default_role_id,
                google_auth_allowed_domain, google_oauth_client_id,
                google_oauth_client_secret_enc, google_oauth_redirect_uri, updated_at
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<WorkspaceSettingsRow>()
    .await?;

    Ok(row)
}

fn row_to_dto(row: WorkspaceSettingsRow) -> WorkspaceSettingsDto {
    WorkspaceSettingsDto {
        id: row.id,
        name: row.name,
        slug: row.slug,
        timezone: row.timezone,
        default_role_id: row.default_role_id.unwrap_or_default(),
        google_auth_allowed_domain: row.google_auth_allowed_domain,
        google_oauth_client_id: row.google_oauth_client_id,
        google_oauth_client_secret_set: !row.google_oauth_client_secret_enc.trim().is_empty(),
        google_oauth_redirect_uri: row.google_oauth_redirect_uri,
        updated_at: row.updated_at,
    }
}

fn feature_to_dto(definition: &FeatureDefinition, enabled: bool) -> FeatureDto {
    FeatureDto {
        key: definition.key.to_owned(),
        label: definition.label.to_owned(),
        description: definition.description.to_owned(),
        enabled,
        experimental: definition.experimental,
        super_admin_only: definition.super_admin_only,
    }
}

fn normalize_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(AppError::Validation {
            field: "name",
            message: "workspace name is required".to_owned(),
        });
    }
    if name.chars().count() > 255 {
        return Err(AppError::Validation {
            field: "name",
            message: "workspace name may not be greater than 255 characters".to_owned(),
        });
    }

    Ok(name.to_owned())
}

fn normalize_timezone(raw: &str) -> Result<String, AppError> {
    let timezone = raw.trim();
    if timezone.is_empty() || TimeZone::get(timezone).is_err() {
        return Err(AppError::Validation {
            field: "timezone",
            message: "unknown timezone".to_owned(),
        });
    }

    Ok(timezone.to_owned())
}

async fn validate_default_role(workspace_id: Uuid, raw: &str) -> Result<String, AppError> {
    let role_id = raw.trim();
    let found: Option<String> = db::query!(
        "SELECT id FROM roles
         WHERE id = {role_id} AND (workspace_id IS NULL OR workspace_id = {workspace_id})"
    )
    .select_one_as()
    .await?;
    if found.is_none() {
        return Err(AppError::Validation {
            field: "default_role_id",
            message: "role not found".to_owned(),
        });
    }

    Ok(role_id.to_owned())
}
