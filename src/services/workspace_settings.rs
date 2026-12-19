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

    let touches_google = input.google_auth_allowed_domain.is_some()
        || input.google_oauth_client_id.is_some()
        || input.google_oauth_client_secret.is_some()
        || input.google_oauth_redirect_uri.is_some();
    if touches_google && auth.role_id != ROLE_SUPER_ADMIN {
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
        None => current.default_role_id.clone().unwrap_or_default(),
    };

    let new_google_auth_allowed_domain = match input.google_auth_allowed_domain.as_deref() {
        Some(raw) => normalize_google_auth_domain(raw)?,
        None => current.google_auth_allowed_domain.clone(),
    };

    let touches_oauth_config = input.google_oauth_client_id.is_some()
        || input.google_oauth_client_secret.is_some()
        || input.google_oauth_redirect_uri.is_some();
    let (new_google_oauth_client_id, new_google_oauth_client_secret_enc, new_google_oauth_redirect_uri) =
        if touches_oauth_config {
            resolve_google_oauth_config(&current, &input)?
        } else {
            (
                current.google_oauth_client_id.clone(),
                current.google_oauth_client_secret_enc.clone(),
                current.google_oauth_redirect_uri.clone(),
            )
        };

    db::query!(
        "UPDATE workspaces
         SET name = {new_name}, timezone = {new_timezone}, default_role_id = {new_default_role_id},
             google_auth_allowed_domain = {new_google_auth_allowed_domain},
             google_oauth_client_id = {new_google_oauth_client_id},
             google_oauth_client_secret_enc = {new_google_oauth_client_secret_enc},
             google_oauth_redirect_uri = {new_google_oauth_redirect_uri},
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

pub fn normalize_google_auth_domain(raw: &str) -> Result<String, AppError> {
    let entries: Vec<String> = raw
        .split(',')
        .filter_map(|part| {
            let lowered = part.trim().to_lowercase();
            let stripped = lowered.strip_prefix('@').unwrap_or(&lowered);
            (!stripped.is_empty()).then(|| stripped.to_owned())
        })
        .collect();

    if entries.iter().any(|entry| entry == "*") {
        return Ok("*".to_owned());
    }

    let mut normalized: Vec<String> = Vec::new();
    for entry in entries {
        validate_google_auth_domain_entry(&entry)?;
        if !normalized.contains(&entry) {
            normalized.push(entry);
        }
    }

    let joined = normalized.join(",");
    if joined.len() > 253 {
        return Err(google_domain_error(
            "google auth allowed domain list may not be greater than 253 characters",
        ));
    }

    Ok(joined)
}

fn validate_google_auth_domain_entry(entry: &str) -> Result<(), AppError> {
    if entry
        .chars()
        .any(|character| character.is_whitespace() || character == '@')
    {
        return Err(google_domain_error("invalid google auth allowed domain"));
    }
    if !entry.contains('.') {
        return Err(google_domain_error("invalid google auth allowed domain"));
    }
    for label in entry.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
        {
            return Err(google_domain_error("invalid google auth allowed domain"));
        }
    }

    Ok(())
}

fn google_domain_error(message: &str) -> AppError {
    AppError::Validation {
        field: "google_auth_allowed_domain",
        message: message.to_owned(),
    }
}

fn resolve_google_oauth_config(
    current: &WorkspaceSettingsRow,
    input: &UpdateWorkspaceSettingsInput,
) -> Result<(String, String, String), AppError> {
    let new_client_id = match input.google_oauth_client_id.as_deref() {
        Some(raw) => raw.trim().to_owned(),
        None => current.google_oauth_client_id.clone(),
    };

    if new_client_id.trim().is_empty() {
        return Ok((String::new(), String::new(), String::new()));
    }

    let secret_enc = match input
        .google_oauth_client_secret
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(secret) => laravel::crypt::encrypt_string(secret)?,
        None => current.google_oauth_client_secret_enc.clone(),
    };
    if secret_enc.trim().is_empty() {
        return Err(AppError::Validation {
            field: "google_oauth_client_secret",
            message: "google oauth client secret is required".to_owned(),
        });
    }

    let redirect_uri = match input
        .google_oauth_redirect_uri
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => value.to_owned(),
        None => {
            let current_redirect = current.google_oauth_redirect_uri.trim();
            if current_redirect.is_empty() {
                default_google_oauth_redirect_uri()
            } else {
                current_redirect.to_owned()
            }
        }
    };
    validate_google_oauth_redirect_uri(&redirect_uri)?;

    Ok((new_client_id, secret_enc, redirect_uri))
}

fn default_google_oauth_redirect_uri() -> String {
    let app_url = laravel::config().app.url.trim().trim_end_matches('/').to_owned();
    format!("{app_url}/auth/google/callback")
}

fn validate_google_oauth_redirect_uri(raw: &str) -> Result<(), AppError> {
    let invalid = || AppError::Validation {
        field: "google_oauth_redirect_uri",
        message: "invalid google oauth redirect uri".to_owned(),
    };

    let url = url::Url::parse(raw).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid());
    }
    let Some(host) = url.host_str().filter(|host| !host.is_empty()) else {
        return Err(invalid());
    };
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(invalid());
    }
    if url.path() != "/auth/google/callback" {
        return Err(invalid());
    }

    if let Ok(app_url) = url::Url::parse(&laravel::config().app.url)
        && !app_url.scheme().is_empty()
        && let Some(app_host) = app_url.host_str().filter(|host| !host.is_empty())
        && (!url.scheme().eq_ignore_ascii_case(app_url.scheme()) || !host.eq_ignore_ascii_case(app_host))
    {
        return Err(invalid());
    }

    Ok(())
}

/// Returns the effective flag for every catalog entry (database override or catalog default).
pub async fn feature_flags(workspace_id: Uuid) -> Result<HashMap<String, bool>, AppError> {
    let rows = db::query!(
        "SELECT feature_key, is_enabled
         FROM workspace_features
         WHERE workspace_id = {workspace_id}"
    )
    .select_as::<FeatureOverrideRow>()
    .await?;
    let overrides: HashMap<String, bool> = rows.into_iter().map(|row| (row.feature_key, row.is_enabled)).collect();

    Ok(feature_catalog()
        .iter()
        .map(|definition| {
            (
                definition.key.to_owned(),
                overrides
                    .get(definition.key)
                    .copied()
                    .unwrap_or(definition.default_enabled),
            )
        })
        .collect())
}

/// Shared module feature gate: missing rows follow the catalog default, disabled modules return 403.
/// Modules with a domain-specific error code (documents/check-in) keep their dedicated variants.
pub async fn require_feature(workspace_id: Uuid, key: &str) -> Result<(), AppError> {
    if is_feature_enabled(workspace_id, key).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn list_features(auth: &AuthUser) -> Result<FeatureListDto, AppError> {
    if !can_read_features(auth) {
        return Err(AppError::Forbidden);
    }

    let flags = feature_flags(auth.workspace_id).await?;
    let features = feature_catalog()
        .iter()
        .map(|definition| {
            let enabled = flags.get(definition.key).copied().unwrap_or(definition.default_enabled);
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

pub async fn is_feature_enabled(workspace_id: Uuid, key: &str) -> Result<bool, AppError> {
    let enabled: Option<bool> = db::query!(
        "SELECT is_enabled FROM workspace_features
         WHERE workspace_id = {workspace_id} AND feature_key = {key}"
    )
    .scalar::<bool>()
    .await?;
    if let Some(enabled) = enabled {
        return Ok(enabled);
    }
    Ok(find_feature(key).is_some_and(|definition| definition.default_enabled))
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
