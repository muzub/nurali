use std::collections::{BTreeMap, BTreeSet, HashMap};

use laravel::db;
use laravel::hash;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};
use url::Url;

use crate::auth::{AuthUser, PERM_CREATE, PERM_EDIT, PERM_PUBLISH, PERM_RESPONSES};
use crate::dto::shortlinks::{
    AssetAnalyticsDto, AssetDetailDto, AssetDraftDto, AssetDto, AssetListDto, AssetQuery, BreakdownDto,
    CreateAssetRequest, LinkSettingsDto, LinkSettingsInput, PublicLinkDto, ResolveResponse, ShortLinkAbilitiesDto,
    TimelinePointDto, TrafficEventDto, TrafficSummaryDto, UnlockResponse, UpdateDraftRequest,
};
use crate::services::traffic::insert_traffic_event;
use crate::services::workspace_settings;
use crate::support::AppError;

pub use crate::services::qr::{
    normalize_background_color, normalize_hex_color, render_qr_png, render_qr_svg, render_qr_svg_with_title,
    resolve_public_url, resolve_public_url_for_path, resolve_public_url_with_base,
};
pub use crate::services::traffic::{TrafficContext, categorize_referrer, hash_ip, parse_user_agent};

const DEFAULT_THEME: &str = "feb-slate";
const DEFAULT_STATUS_CODE: i64 = 302;
const TIMELINE_WINDOW_DAYS: i32 = 366;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct StoredLinkSettings {
    pub target: String,
    pub protected: bool,
    pub password_hash: Option<String>,
    pub expires: Option<String>,
    pub utm: BTreeMap<String, String>,
    pub redirect_mode: String,
    pub delay_seconds: i64,
    pub status_code: i64,
    pub open_in_new_tab: bool,
    pub custom_title: String,
    pub custom_message: String,
    pub button_label: String,
    pub notice_text: String,
    pub theme_color: String,
    pub show_branding: bool,
    pub fallback_url: String,
    pub max_clicks: i64,
    pub pass_query: bool,
    pub og_title: String,
    pub og_desc: String,
}

impl Default for StoredLinkSettings {
    fn default() -> Self {
        Self {
            target: String::new(),
            protected: false,
            password_hash: None,
            expires: None,
            utm: BTreeMap::new(),
            redirect_mode: "timer".to_owned(),
            delay_seconds: 5,
            status_code: DEFAULT_STATUS_CODE,
            open_in_new_tab: false,
            custom_title: String::new(),
            custom_message: String::new(),
            button_label: String::new(),
            notice_text: String::new(),
            theme_color: DEFAULT_THEME.to_owned(),
            show_branding: true,
            fallback_url: String::new(),
            max_clicks: 0,
            pass_query: true,
            og_title: String::new(),
            og_desc: String::new(),
        }
    }
}

#[derive(db::FromRow)]
pub(crate) struct AssetRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    asset_type: String,
    title: String,
    description: String,
    slug: String,
    status: String,
    color: String,
    revision: i32,
    clicks: i64,
    views: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

impl From<AssetRow> for AssetDto {
    fn from(row: AssetRow) -> Self {
        Self {
            id: row.id,
            workspace_id: row.workspace_id,
            project_id: row.project_id,
            owner_id: row.owner_id,
            asset_type: row.asset_type,
            title: row.title,
            description: row.description,
            slug: row.slug,
            status: row.status,
            color: row.color,
            revision: row.revision,
            clicks: row.clicks,
            views: row.views,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(db::FromRow)]
struct DraftRow {
    asset_id: Uuid,
    link: String,
    revision: i32,
    updated_by: Option<Uuid>,
    updated_at: Timestamp,
}

#[derive(db::FromRow)]
struct PublicVersionRow {
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    version: i32,
    slug: String,
    link_snapshot: String,
    title: String,
    description: String,
    status: String,
    clicks: i64,
}

struct PublicRecord {
    asset_id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    version_slug: String,
    version: i32,
    title: String,
    description: String,
    status: String,
    clicks: i64,
    settings: StoredLinkSettings,
}

#[derive(db::FromRow)]
struct PublishedSlugRow {
    slug: String,
    title: String,
    workspace_id: Uuid,
}

#[derive(db::FromRow)]
struct EventTypeCountRow {
    event_type: String,
    count: i64,
}

#[derive(db::FromRow)]
struct LabelCountRow {
    label: String,
    count: i64,
}

#[derive(db::FromRow)]
struct TimelineRow {
    day: String,
    event_type: String,
    count: i64,
}

#[derive(db::FromRow)]
struct TrafficEventRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    event_type: String,
    target_url: String,
    block_id: String,
    channel: String,
    device: String,
    browser: String,
    os: String,
    referrer: String,
    ip_hash: String,
    source: String,
    created_at: Timestamp,
}

pub fn normalize_slug(raw: &str) -> String {
    let mut output = String::new();
    let mut pending_dash = false;
    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() {
            if pending_dash && !output.is_empty() {
                output.push('-');
            }
            pending_dash = false;
            output.push(character.to_ascii_lowercase());
        } else if !output.is_empty() {
            pending_dash = true;
        }
    }
    let truncated: String = output.chars().take(64).collect();
    truncated.trim_end_matches('-').to_owned()
}

pub fn slug_is_valid(slug: &str) -> bool {
    if !(3..=64).contains(&slug.len()) {
        return false;
    }
    slug.chars()
        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
}

fn validate_publish_slug(slug: &str) -> Result<(), AppError> {
    if slug_is_valid(slug) {
        Ok(())
    } else {
        Err(AppError::Validation {
            field: "slug",
            message: "slug must be 3-64 lowercase letters, numbers, or single hyphens".to_owned(),
        })
    }
}

pub fn normalize_destination(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(AppError::UnsafeUrl("invalid destination URL".to_owned()));
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };
    let parsed = match Url::parse(&candidate) {
        Ok(parsed) => parsed,
        Err(_) => {
            let after_scheme = candidate.split_once("://").map_or("", |(_, rest)| rest);
            let host_part = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
            let message = if host_part.is_empty() || host_part.contains('@') {
                "invalid destination URL: missing host"
            } else {
                "invalid destination URL"
            };
            return Err(AppError::UnsafeUrl(message.to_owned()));
        }
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::UnsafeUrl(
            "invalid destination URL: unsupported scheme".to_owned(),
        ));
    }
    if destination_authority(&candidate).is_empty() || destination_authority(&candidate).contains('@') {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    Ok(candidate)
}

fn destination_authority(candidate: &str) -> &str {
    candidate
        .split_once("://")
        .map_or("", |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
}

pub fn validate_destination(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if trimmed
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(AppError::UnsafeUrl("invalid destination URL".to_owned()));
    }
    let parsed = match Url::parse(trimmed) {
        Ok(parsed) => parsed,
        Err(_) => {
            if let Some((_, after_scheme)) = trimmed.split_once("://") {
                let host_part = after_scheme.split(['/', '?', '#']).next().unwrap_or("");
                if host_part.is_empty() || host_part.contains('@') {
                    return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
                }
            }
            return Err(AppError::UnsafeUrl("invalid destination URL".to_owned()));
        }
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(AppError::UnsafeUrl(
            "invalid destination URL: unsupported scheme".to_owned(),
        ));
    }
    if destination_authority(trimmed).is_empty() || destination_authority(trimmed).contains('@') {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err(AppError::UnsafeUrl("invalid destination URL: missing host".to_owned()));
    }
    Ok(trimmed.to_owned())
}

pub fn merge_utm(target: &str, utm: &BTreeMap<String, String>) -> String {
    let Ok(mut url) = Url::parse(target.trim()) else {
        return target.to_owned();
    };
    let existing: BTreeSet<String> = url.query_pairs().map(|(key, _)| key.into_owned()).collect();
    let mut additions: Vec<(String, String)> = Vec::new();
    for (raw_key, raw_value) in utm {
        let value = raw_value.trim();
        let key = raw_key.trim();
        if value.is_empty() || key.is_empty() {
            continue;
        }
        let final_key = if key.to_ascii_lowercase().starts_with("utm_") {
            key.to_owned()
        } else {
            format!("utm_{key}")
        };
        if existing.contains(&final_key) || additions.iter().any(|(existing_key, _)| existing_key == &final_key) {
            continue;
        }
        additions.push((final_key, value.to_owned()));
    }
    if additions.is_empty() {
        return target.to_owned();
    }
    {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in &additions {
            pairs.append_pair(key, value);
        }
    }
    url.to_string()
}

pub fn append_passed_query(target: &str, incoming: &[(String, String)]) -> String {
    let Ok(mut url) = Url::parse(target.trim()) else {
        return target.to_owned();
    };
    let existing: BTreeSet<String> = url.query_pairs().map(|(key, _)| key.into_owned()).collect();
    let mut additions: Vec<(String, String)> = Vec::new();
    for (key, value) in incoming {
        if key.eq_ignore_ascii_case("pwd") || key.eq_ignore_ascii_case("password") {
            continue;
        }
        if existing.contains(key) {
            continue;
        }
        additions.push((key.clone(), value.clone()));
    }
    if additions.is_empty() {
        return target.to_owned();
    }
    {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in &additions {
            pairs.append_pair(key, value);
        }
    }
    url.to_string()
}

pub fn check_link_lifecycle(
    status: &str,
    expires: Option<&str>,
    max_clicks: i64,
    clicks: i64,
    now: Timestamp,
) -> Result<(), AppError> {
    if !status.eq_ignore_ascii_case("published") {
        return Err(AppError::LinkUnavailable);
    }
    if let Some(raw) = expires.map(str::trim).filter(|value| !value.is_empty()) {
        match raw.parse::<Timestamp>() {
            Ok(expiry) if now < expiry => {}
            _ => return Err(AppError::LinkExpired),
        }
    }
    if max_clicks > 0 && clicks >= max_clicks {
        return Err(AppError::LinkLimitReached);
    }
    Ok(())
}

pub fn check_lifecycle(
    status: &str,
    expires: Option<&str>,
    max_clicks: i64,
    clicks: i64,
    now: Timestamp,
) -> Result<(), AppError> {
    check_link_lifecycle(status, expires, max_clicks, clicks, now)
}

fn link_password_digest(password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("nuralink-shortlink-v1:{password}").as_bytes());
    hex::encode(hasher.finalize())
}

async fn hash_link_password(password: &str) -> Result<String, AppError> {
    let digest = link_password_digest(password);
    let hash = hash::make(&digest).await?;
    Ok(hash.into_string())
}

pub async fn verify_link_password(settings: &StoredLinkSettings, password: Option<&str>) -> Result<(), AppError> {
    if !settings.protected {
        return Ok(());
    }
    let Some(stored_hash) = settings.password_hash.as_deref().filter(|hash| !hash.is_empty()) else {
        return Err(AppError::InvalidPassword);
    };
    let Some(password) = password.filter(|password| !password.trim().is_empty()) else {
        return Err(AppError::InvalidPassword);
    };
    let digest = link_password_digest(password);
    if hash::check(&digest, stored_hash).await {
        Ok(())
    } else {
        Err(AppError::InvalidPassword)
    }
}

fn normalize_settings(settings: &mut StoredLinkSettings) {
    settings.target = settings.target.trim().to_owned();
    settings.fallback_url = settings.fallback_url.trim().to_owned();
    settings.redirect_mode = match settings.redirect_mode.trim().to_ascii_lowercase().as_str() {
        "instant" => "instant".to_owned(),
        "manual" => "manual".to_owned(),
        _ => "timer".to_owned(),
    };
    if settings.redirect_mode == "timer" && settings.delay_seconds <= 0 {
        settings.delay_seconds = 5;
    }
    if !matches!(settings.status_code, 301 | 302 | 307) {
        settings.status_code = DEFAULT_STATUS_CODE;
    }
    let theme = settings.theme_color.trim();
    settings.theme_color = if theme.is_empty() {
        DEFAULT_THEME.to_owned()
    } else {
        theme.chars().take(32).collect()
    };
    settings.custom_title = settings.custom_title.trim().to_owned();
    settings.custom_message = settings.custom_message.trim().to_owned();
    settings.button_label = settings.button_label.trim().to_owned();
    settings.notice_text = settings.notice_text.trim().to_owned();
    settings.og_title = settings.og_title.trim().to_owned();
    settings.og_desc = settings.og_desc.trim().to_owned();
    if settings.max_clicks <= 0 {
        settings.max_clicks = 0;
    }
    settings.expires = settings
        .expires
        .take()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if settings
        .password_hash
        .as_deref()
        .is_some_and(|hash| hash.trim().is_empty())
    {
        settings.password_hash = None;
    }
    if !settings.protected {
        settings.password_hash = None;
    }
}

pub async fn apply_link_input(
    existing: StoredLinkSettings,
    input: &LinkSettingsInput,
    is_new: bool,
) -> Result<StoredLinkSettings, AppError> {
    let _ = is_new;
    let mut settings = existing;
    normalize_settings(&mut settings);

    if let Some(raw_target) = &input.target {
        let trimmed = raw_target.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation {
                field: "target",
                message: "destination is required".to_owned(),
            });
        }
        settings.target = normalize_destination(trimmed)?;
    }

    let protected = input.protected.unwrap_or(settings.protected);
    if !protected {
        settings.protected = false;
        settings.password_hash = None;
    } else {
        settings.protected = true;
        let has_existing_hash = settings.password_hash.as_deref().is_some_and(|hash| !hash.is_empty());
        if let Some(password) = input.password.as_deref().filter(|password| !password.is_empty()) {
            if password.chars().count() < 4 && !has_existing_hash {
                return Err(AppError::Validation {
                    field: "password",
                    message: "Use a password with at least 4 characters.".to_owned(),
                });
            }
            settings.password_hash = Some(hash_link_password(password).await?);
        }
        if settings.password_hash.as_deref().is_none_or(|hash| hash.is_empty()) {
            return Err(AppError::Validation {
                field: "password",
                message: "Use a password with at least 4 characters.".to_owned(),
            });
        }
    }

    if let Some(raw_expires) = &input.expires {
        let trimmed = raw_expires.trim();
        if trimmed.is_empty() {
            settings.expires = None;
        } else {
            let valid = match trimmed.parse::<Timestamp>() {
                Ok(expiry) => expiry > laravel::now().timestamp(),
                Err(_) => false,
            };
            if !valid {
                return Err(AppError::Validation {
                    field: "expires",
                    message: "Choose an expiration date after the application time.".to_owned(),
                });
            }
            settings.expires = Some(trimmed.to_owned());
        }
    }

    if let Some(raw_fallback) = &input.fallback_url {
        let trimmed = raw_fallback.trim();
        if trimmed.is_empty() {
            settings.fallback_url = String::new();
        } else {
            match normalize_destination(trimmed) {
                Ok(normalized) => settings.fallback_url = normalized,
                Err(_) => {
                    return Err(AppError::Validation {
                        field: "fallback_url",
                        message: "invalid fallback URL".to_owned(),
                    });
                }
            }
        }
    }

    if let Some(raw_mode) = &input.redirect_mode {
        let mode = raw_mode.trim().to_ascii_lowercase();
        settings.redirect_mode = match mode.as_str() {
            "instant" | "manual" | "timer" => mode,
            _ => "timer".to_owned(),
        };
    }
    if let Some(delay) = input.delay_seconds {
        settings.delay_seconds = delay;
    }
    if settings.redirect_mode == "timer" && settings.delay_seconds <= 0 {
        settings.delay_seconds = 5;
    }
    if let Some(status_code) = input.status_code {
        settings.status_code = if matches!(status_code, 301 | 302 | 307) {
            status_code
        } else {
            DEFAULT_STATUS_CODE
        };
    }
    if let Some(open_in_new_tab) = input.open_in_new_tab {
        settings.open_in_new_tab = open_in_new_tab;
    }
    if let Some(value) = &input.custom_title {
        settings.custom_title = value.trim().to_owned();
    }
    if let Some(value) = &input.custom_message {
        settings.custom_message = value.trim().to_owned();
    }
    if let Some(value) = &input.button_label {
        settings.button_label = value.trim().to_owned();
    }
    if let Some(value) = &input.notice_text {
        settings.notice_text = value.trim().to_owned();
    }
    if let Some(value) = &input.theme_color {
        let trimmed = value.trim();
        settings.theme_color = if trimmed.is_empty() {
            DEFAULT_THEME.to_owned()
        } else {
            trimmed.chars().take(32).collect()
        };
    }
    if let Some(value) = input.show_branding {
        settings.show_branding = value;
    }
    if let Some(value) = input.max_clicks {
        settings.max_clicks = if value <= 0 { 0 } else { value };
    }
    if let Some(value) = input.pass_query {
        settings.pass_query = value;
    }
    if let Some(value) = &input.og_title {
        settings.og_title = value.trim().to_owned();
    }
    if let Some(value) = &input.og_desc {
        settings.og_desc = value.trim().to_owned();
    }
    if let Some(utm) = &input.utm {
        settings.utm = utm.clone();
    }

    normalize_settings(&mut settings);
    Ok(settings)
}

fn settings_to_dto(settings: &StoredLinkSettings) -> LinkSettingsDto {
    let mut normalized = settings.clone();
    normalize_settings(&mut normalized);
    LinkSettingsDto {
        target: normalized.target,
        protected: normalized.protected,
        password_set: normalized.password_hash.as_deref().is_some_and(|hash| !hash.is_empty()),
        expires: normalized.expires,
        utm: normalized.utm,
        redirect_mode: normalized.redirect_mode,
        delay_seconds: normalized.delay_seconds,
        status_code: normalized.status_code,
        open_in_new_tab: normalized.open_in_new_tab,
        custom_title: normalized.custom_title,
        custom_message: normalized.custom_message,
        button_label: normalized.button_label,
        notice_text: normalized.notice_text,
        theme_color: normalized.theme_color,
        show_branding: normalized.show_branding,
        fallback_url: normalized.fallback_url,
        max_clicks: normalized.max_clicks,
        pass_query: normalized.pass_query,
        og_title: normalized.og_title,
        og_desc: normalized.og_desc,
    }
}

fn parse_stored_link(json: &str) -> Result<StoredLinkSettings, AppError> {
    let mut settings: StoredLinkSettings =
        serde_json::from_str(json).map_err(|error| AppError::Internal(error.to_string()))?;
    normalize_settings(&mut settings);
    Ok(settings)
}

fn settings_to_json(settings: &StoredLinkSettings) -> Result<serde_json::Value, AppError> {
    serde_json::to_value(settings).map_err(|error| AppError::Internal(error.to_string()))
}

fn can_access_asset(auth: &AuthUser, asset: &AssetDto) -> bool {
    auth.has_all_projects()
        || asset.owner_id == auth.id
        || asset
            .project_id
            .is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id))
}

fn ensure_asset_access(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    if can_access_asset(auth, asset) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn ensure_content_editor_owner(auth: &AuthUser, asset: &AssetDto) -> Result<(), AppError> {
    if auth.role_id == "content_editor" && asset.owner_id != auth.id {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}

async fn find_asset(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDto, AppError> {
    let row: Option<AssetRow> = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .select_one_as::<AssetRow>()
    .await?;
    row.map(AssetDto::from).ok_or(AppError::AssetNotFound)
}

async fn find_draft(asset_id: Uuid) -> Result<Option<DraftRow>, AppError> {
    let row: Option<DraftRow> = db::query!(
        "SELECT asset_id, link::text AS link, revision, updated_by, updated_at
         FROM asset_drafts
         WHERE asset_id = {asset_id}"
    )
    .select_one_as::<DraftRow>()
    .await?;
    Ok(row)
}

async fn load_draft(asset_id: Uuid) -> Result<AssetDraftDto, AppError> {
    let row = find_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("asset draft missing".to_owned()))?;
    let settings = parse_stored_link(&row.link)?;
    Ok(AssetDraftDto {
        asset_id: row.asset_id,
        link: settings_to_dto(&settings),
        revision: row.revision,
        updated_by: row.updated_by,
        updated_at: row.updated_at,
    })
}

async fn load_detail_internal(workspace_id: Uuid, asset_id: Uuid) -> Result<AssetDetailDto, AppError> {
    let asset = find_asset(workspace_id, asset_id).await?;
    let draft = load_draft(asset_id).await?;
    Ok(AssetDetailDto { asset, draft })
}

pub fn abilities(auth: &AuthUser) -> ShortLinkAbilitiesDto {
    ShortLinkAbilitiesDto {
        create: auth.has_permission(PERM_CREATE),
        edit: auth.has_permission(PERM_EDIT),
        publish: auth.has_permission(PERM_PUBLISH),
    }
}

async fn require_links_feature(workspace_id: Uuid) -> Result<(), AppError> {
    workspace_settings::require_feature(workspace_id, "links").await
}

pub async fn list_assets(auth: &AuthUser, query: AssetQuery) -> Result<AssetListDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !(auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT id, workspace_id, project_id, owner_id, type AS asset_type, title, description, slug, status, color,
                revision, clicks, views, created_at, updated_at
         FROM assets
         WHERE workspace_id = {workspace_id} AND deleted_at IS NULL
         ORDER BY created_at DESC, id ASC"
    )
    .select_as::<AssetRow>()
    .await?;

    let type_filter = query
        .asset_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let project_filter = query.project_id;
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);

    let mut assets = Vec::new();
    for row in rows {
        let asset = AssetDto::from(row);
        if !can_access_asset(auth, &asset) {
            continue;
        }
        if type_filter
            .as_deref()
            .is_some_and(|expected| asset.asset_type != expected)
        {
            continue;
        }
        if project_filter.is_some_and(|expected| asset.project_id != Some(expected)) {
            continue;
        }
        if status_filter
            .as_deref()
            .is_some_and(|expected| asset.status != expected)
        {
            continue;
        }
        assets.push(asset);
    }

    Ok(AssetListDto { assets })
}

pub async fn get_asset(auth: &AuthUser, asset_id: Uuid) -> Result<AssetDetailDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !(auth.has_permission(crate::auth::PERM_CREATE)
        || auth.has_permission(crate::auth::PERM_EDIT)
        || auth.has_permission(crate::auth::PERM_PUBLISH)
        || auth.has_permission(crate::auth::PERM_RESPONSES))
    {
        return Err(AppError::Forbidden);
    }
    let asset = find_asset(auth.workspace_id, asset_id).await?;
    ensure_asset_access(auth, &asset)?;
    let draft = load_draft(asset_id).await?;
    Ok(AssetDetailDto { asset, draft })
}

fn normalize_create_title(raw: Option<&str>, target: &str) -> Result<String, AppError> {
    let provided = raw.unwrap_or_default().trim();
    let title = if provided.is_empty() {
        Url::parse(target)
            .ok()
            .and_then(|url| url.host_str().map(str::to_owned))
            .unwrap_or_else(|| "Short Link".to_owned())
    } else {
        provided.to_owned()
    };
    if title.chars().count() > 255 {
        return Err(AppError::Validation {
            field: "title",
            message: "title may not be greater than 255 characters".to_owned(),
        });
    }
    Ok(title)
}

pub async fn create_asset(auth: &AuthUser, request: CreateAssetRequest) -> Result<AssetDetailDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_CREATE) {
        return Err(AppError::Forbidden);
    }

    let requested_type = request
        .asset_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("link");
    if requested_type != "link" {
        return Err(AppError::Validation {
            field: "type",
            message: "unsupported asset type".to_owned(),
        });
    }

    if let Some(project_id) = request.project_id {
        let workspace_id = auth.workspace_id;
        let found: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<Uuid>()
                .await?;
        if found.is_none() || !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
    }

    let mut settings = StoredLinkSettings::default();
    if let Some(link_input) = request.initial_draft.as_ref().and_then(|draft| draft.link.as_ref()) {
        settings = apply_link_input(settings, link_input, true).await?;
    } else {
        normalize_settings(&mut settings);
    }

    let asset_id = laravel::str::uuid7();
    let title = normalize_create_title(request.title.as_deref(), &settings.target)?;
    let slug = request
        .slug
        .as_deref()
        .map(normalize_slug)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            let from_title = normalize_slug(&title);
            if from_title.is_empty() {
                let id_text = asset_id.to_string();
                format!("link-{}", &id_text[..8.min(id_text.len())])
            } else {
                from_title
            }
        });
    let description = String::new();
    let link_json = settings_to_json(&settings)?;
    let workspace_id = auth.workspace_id;
    let owner_id = auth.id;
    let project_id = request.project_id;

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO assets
             (id, workspace_id, project_id, owner_id, type, title, description, slug, status, color, revision, clicks,
              views, created_at, updated_at)
             VALUES ({asset_id}, {workspace_id}, {project_id}, {owner_id}, 'link', {title}, {description}, {slug},
                     'Draft', '#10b981', 1, 0, 0, now(), now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO asset_drafts (asset_id, link, revision, updated_by, updated_at)
             VALUES ({asset_id}, {link_json}, 1, {owner_id}, now())"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    load_detail_internal(workspace_id, asset_id).await
}

pub async fn update_draft(
    auth: &AuthUser,
    asset_id: Uuid,
    request: UpdateDraftRequest,
) -> Result<AssetDetailDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }

    let asset = find_asset(auth.workspace_id, asset_id).await?;
    ensure_asset_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("asset draft missing".to_owned()))?;
    let expected_revision = request.expected_revision.ok_or(AppError::Conflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::Conflict);
    }

    let mut title = asset.title.clone();
    if let Some(raw) = request.title.as_deref() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation {
                field: "title",
                message: "title is required".to_owned(),
            });
        }
        if trimmed.chars().count() > 255 {
            return Err(AppError::Validation {
                field: "title",
                message: "title may not be greater than 255 characters".to_owned(),
            });
        }
        title = trimmed.to_owned();
    }

    let mut description = asset.description.clone();
    if let Some(raw) = request.description.as_deref() {
        description = raw.trim().to_owned();
    }

    let mut slug = asset.slug.clone();
    if let Some(raw) = request.slug.as_deref() {
        slug = normalize_slug(raw);
    }

    let mut settings = parse_stored_link(&draft_row.link)?;
    if let Some(link_input) = request.link.as_ref() {
        settings = apply_link_input(settings, link_input, false).await?;
    } else {
        normalize_settings(&mut settings);
    }

    let new_revision = draft_row.revision + 1;
    let link_json = settings_to_json(&settings)?;
    let updated_by = auth.id;
    let workspace_id = auth.workspace_id;

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE asset_drafts
             SET link = {link_json}, revision = {new_revision}, updated_by = {updated_by}, updated_at = now()
             WHERE asset_id = {asset_id} AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::Conflict));
        }
        db::query!(
            "UPDATE assets
             SET title = {title}, description = {description}, slug = {slug}, revision = {new_revision},
                 updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    load_detail_internal(workspace_id, asset_id).await
}

pub async fn publish_asset(auth: &AuthUser, asset_id: Uuid) -> Result<AssetDetailDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let asset = find_asset(auth.workspace_id, asset_id).await?;
    ensure_asset_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let draft_row = find_draft(asset_id)
        .await?
        .ok_or_else(|| AppError::Internal("asset draft missing".to_owned()))?;
    let settings = parse_stored_link(&draft_row.link)?;

    validate_destination(&settings.target)?;
    let slug = asset.slug.trim().to_owned();
    validate_publish_slug(&slug)?;
    if settings.protected && settings.password_hash.as_deref().is_none_or(|hash| hash.is_empty()) {
        return Err(AppError::Validation {
            field: "password",
            message: "password is required for protected links".to_owned(),
        });
    }
    if let Some(expires) = settings.expires.as_deref() {
        match expires.parse::<Timestamp>() {
            Ok(expiry) if laravel::now().timestamp() < expiry => {}
            _ => {
                return Err(AppError::Validation {
                    field: "expires",
                    message: "Choose an expiration date after the application time.".to_owned(),
                });
            }
        }
    }
    if !settings.fallback_url.is_empty() && validate_destination(&settings.fallback_url).is_err() {
        return Err(AppError::Validation {
            field: "fallback_url",
            message: "invalid fallback URL".to_owned(),
        });
    }

    let other_asset: Option<Uuid> = db::query!(
        "SELECT v.asset_id
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND v.asset_id <> {asset_id} AND a.deleted_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await?;
    if other_asset.is_some() {
        return Err(AppError::Validation {
            field: "slug",
            message: "slug is already in use".to_owned(),
        });
    }

    let version_id = laravel::str::uuid7();
    let link_json = settings_to_json(&settings)?;
    let workspace_id = auth.workspace_id;
    let published_by = auth.id;
    let title = asset.title.clone();
    let description = asset.description.clone();
    let draft_revision = draft_row.revision;

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        db::query!(
            "UPDATE asset_published_versions
             SET status = 'superseded'
             WHERE asset_id = {asset_id} AND status = 'active'"
        )
        .update()
        .await?;
        let next_version: Option<i32> = db::query!(
            "SELECT COALESCE(MAX(version), 0) + 1 AS next_version
             FROM asset_published_versions
             WHERE asset_id = {asset_id}"
        )
        .scalar::<i32>()
        .await?;
        let version = next_version.unwrap_or(1);
        let inserted = db::query!(
            "INSERT INTO asset_published_versions
             (id, asset_id, version, title, description, slug, link_snapshot, published_by, published_at, status)
             VALUES ({version_id}, {asset_id}, {version}, {title}, {description}, {slug}, {link_json}, {published_by},
                     now(), 'active')"
        )
        .insert()
        .await;
        if let Err(error) = inserted {
            if error.to_string().contains("uq_asset_published_active_slug") {
                return Ok(Err(AppError::Validation {
                    field: "slug",
                    message: "slug is already in use".to_owned(),
                }));
            }
            return Err(error);
        }
        db::query!(
            "UPDATE assets
             SET status = 'Published', title = {title}, description = {description}, slug = {slug},
                 revision = {draft_revision}, updated_at = now()
             WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    load_detail_internal(workspace_id, asset_id).await
}

pub async fn deactivate_asset(auth: &AuthUser, asset_id: Uuid) -> Result<AssetDetailDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let asset = find_asset(auth.workspace_id, asset_id).await?;
    ensure_asset_access(auth, &asset)?;
    ensure_content_editor_owner(auth, &asset)?;

    let workspace_id = auth.workspace_id;
    db::query!(
        "UPDATE assets
         SET status = 'Inactive', updated_at = now()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .update()
    .await?;

    load_detail_internal(workspace_id, asset_id).await
}

async fn load_public_record(slug: &str) -> Result<Option<PublicRecord>, AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Ok(None);
    }
    let row: Option<PublicVersionRow> = db::query!(
        "SELECT v.asset_id, a.workspace_id, a.project_id, v.version, v.slug, v.link_snapshot::text AS link_snapshot,
                a.title, a.description, a.status, a.clicks
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'link'
           AND a.status IN ('Published', 'Inactive')
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublicVersionRow>()
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    if !workspace_settings::is_feature_enabled(row.workspace_id, "links").await? {
        return Ok(None);
    }
    let settings = parse_stored_link(&row.link_snapshot)?;
    Ok(Some(PublicRecord {
        asset_id: row.asset_id,
        workspace_id: row.workspace_id,
        project_id: row.project_id,
        version_slug: row.slug,
        version: row.version,
        title: row.title,
        description: row.description,
        status: row.status,
        clicks: row.clicks,
        settings,
    }))
}

pub async fn load_public_link(slug: &str) -> Result<PublicLinkDto, AppError> {
    let record = load_public_record(slug).await?.ok_or(AppError::LinkNotFound)?;
    let settings = &record.settings;
    let now = laravel::now().timestamp();
    let lifecycle = check_link_lifecycle(
        &record.status,
        settings.expires.as_deref(),
        settings.max_clicks,
        record.clicks,
        now,
    );
    let (reason, validated_target) = match lifecycle {
        Err(error) => (Some(error.to_string()), None),
        Ok(()) => match validate_destination(&settings.target) {
            Ok(target) => (None, Some(target)),
            Err(error) => (Some(error.to_string()), None),
        },
    };
    let available = reason.is_none();
    let target = if available && !settings.protected {
        validated_target
    } else {
        None
    };
    let fallback_url = if settings.fallback_url.trim().is_empty() {
        String::new()
    } else if validate_destination(&settings.fallback_url).is_ok() {
        settings.fallback_url.trim().to_owned()
    } else {
        String::new()
    };

    Ok(PublicLinkDto {
        asset_id: record.asset_id,
        asset_type: "link".to_owned(),
        title: record.title,
        description: record.description,
        slug: record.version_slug,
        version: record.version,
        available,
        unavailable_reason: reason,
        target,
        protected: settings.protected,
        password_set: settings.password_hash.as_deref().is_some_and(|hash| !hash.is_empty()),
        expires: settings.expires.clone(),
        redirect_mode: settings.redirect_mode.clone(),
        delay_seconds: settings.delay_seconds,
        status_code: settings.status_code,
        open_in_new_tab: settings.open_in_new_tab,
        custom_title: settings.custom_title.clone(),
        custom_message: settings.custom_message.clone(),
        button_label: settings.button_label.clone(),
        notice_text: settings.notice_text.clone(),
        theme_color: settings.theme_color.clone(),
        show_branding: settings.show_branding,
        fallback_url,
        max_clicks: settings.max_clicks,
        pass_query: settings.pass_query,
        og_title: settings.og_title.clone(),
        og_desc: settings.og_desc.clone(),
    })
}

pub async fn unlock_link(slug: &str, password: Option<&str>) -> Result<UnlockResponse, AppError> {
    let record = load_public_record(slug).await?.ok_or(AppError::LinkNotFound)?;
    verify_link_password(&record.settings, password).await?;
    Ok(UnlockResponse { unlocked: true })
}

fn valid_fallback(settings: &StoredLinkSettings) -> Option<String> {
    let fallback = settings.fallback_url.trim();
    if fallback.is_empty() {
        return None;
    }
    validate_destination(fallback).ok().map(|_| fallback.to_owned())
}

fn fallback_or_error(settings: &StoredLinkSettings, error: AppError) -> Result<ResolveResponse, AppError> {
    let can_fallback = matches!(
        error,
        AppError::LinkUnavailable | AppError::LinkExpired | AppError::LinkLimitReached
    );
    if can_fallback && let Some(fallback) = valid_fallback(settings) {
        return Ok(ResolveResponse {
            target_url: fallback,
            fallback: true,
        });
    }
    Err(error)
}

pub async fn resolve_link(
    slug: &str,
    password: Option<&str>,
    incoming_query: &[(String, String)],
    context: &TrafficContext,
) -> Result<ResolveResponse, AppError> {
    let record = load_public_record(slug).await?.ok_or(AppError::LinkNotFound)?;
    let settings = &record.settings;
    let now = laravel::now().timestamp();

    if let Err(error) = check_link_lifecycle(
        &record.status,
        settings.expires.as_deref(),
        settings.max_clicks,
        record.clicks,
        now,
    ) {
        return fallback_or_error(settings, error);
    }

    let target = validate_destination(&settings.target)?;
    verify_link_password(settings, password).await?;

    let asset_id = record.asset_id;
    let workspace_id = record.workspace_id;
    let max_clicks = settings.max_clicks;
    let affected = db::query!(
        "UPDATE assets
         SET clicks = clicks + 1, updated_at = now()
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL AND status = 'Published'
           AND ({max_clicks} <= 0 OR clicks < {max_clicks})"
    )
    .update()
    .await?;
    if affected == 0 {
        let status: Option<String> = db::query!(
            "SELECT status FROM assets WHERE id = {asset_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .select_one_as::<String>()
        .await?;
        let error = if status.as_deref() == Some("Published") {
            AppError::LinkLimitReached
        } else {
            AppError::LinkUnavailable
        };
        return fallback_or_error(settings, error);
    }

    let mut final_url = merge_utm(&target, &settings.utm);
    if settings.pass_query {
        final_url = append_passed_query(&final_url, incoming_query);
    }

    insert_traffic_event(
        workspace_id,
        record.project_id,
        asset_id,
        "redirect",
        &final_url,
        context,
    )
    .await?;

    Ok(ResolveResponse {
        target_url: final_url,
        fallback: false,
    })
}

pub async fn record_view(slug: &str, context: &TrafficContext) -> Result<(), AppError> {
    let Some(record) = load_public_record(slug).await? else {
        return Ok(());
    };
    let now = laravel::now().timestamp();
    let available = check_link_lifecycle(
        &record.status,
        record.settings.expires.as_deref(),
        record.settings.max_clicks,
        record.clicks,
        now,
    )
    .is_ok()
        && validate_destination(&record.settings.target).is_ok();
    let target_url = if available && !record.settings.protected {
        record.settings.target.trim().to_owned()
    } else {
        String::new()
    };
    insert_traffic_event(
        record.workspace_id,
        record.project_id,
        record.asset_id,
        "view",
        &target_url,
        context,
    )
    .await
}

pub async fn public_qr_target(slug: &str) -> Result<(String, String), AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Err(AppError::LinkNotFound);
    }
    let row: Option<PublishedSlugRow> = db::query!(
        "SELECT v.slug, a.title, a.workspace_id
         FROM asset_published_versions v
         JOIN assets a ON a.id = v.asset_id
         WHERE v.slug = {slug} AND v.status = 'active' AND a.deleted_at IS NULL AND a.type = 'link'
           AND a.status = 'Published'
         ORDER BY v.published_at DESC, v.id DESC
         LIMIT 1"
    )
    .select_one_as::<PublishedSlugRow>()
    .await?;
    let row = row.ok_or(AppError::LinkNotFound)?;
    if !workspace_settings::is_feature_enabled(row.workspace_id, "links").await? {
        return Err(AppError::LinkNotFound);
    }
    Ok((row.slug, row.title))
}

pub async fn get_analytics(auth: &AuthUser, asset_id: Uuid) -> Result<AssetAnalyticsDto, AppError> {
    require_links_feature(auth.workspace_id).await?;
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }

    let asset = find_asset(auth.workspace_id, asset_id).await?;
    let allowed = match asset.project_id {
        Some(project_id) => auth.can_access_project(project_id),
        None => auth.has_all_projects() || asset.owner_id == auth.id,
    };
    if !allowed {
        return Err(AppError::Forbidden);
    }

    let type_rows = db::query!(
        "SELECT event_type, CAST(count(*) AS bigint) AS count
         FROM traffic_events
         WHERE asset_id = {asset_id}
         GROUP BY event_type"
    )
    .select_as::<EventTypeCountRow>()
    .await?;
    let mut total_views = 0_i64;
    let mut total_clicks = 0_i64;
    let mut total_redirects = 0_i64;
    for row in type_rows {
        match row.event_type.as_str() {
            "view" => total_views = row.count,
            "click" => total_clicks = row.count,
            "redirect" => total_redirects = row.count,
            _ => {}
        }
    }

    let unique_visitors: i64 = db::query!(
        "SELECT CAST(count(DISTINCT ip_hash) AS bigint) AS count
         FROM traffic_events
         WHERE asset_id = {asset_id} AND ip_hash <> ''"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);

    let device_rows = db::query!(
        "SELECT COALESCE(NULLIF(BTRIM(device), ''), 'Desktop') AS label, CAST(count(*) AS bigint) AS count
         FROM traffic_events
         WHERE asset_id = {asset_id}
         GROUP BY 1
         ORDER BY CAST(count(*) AS bigint) DESC, label ASC"
    )
    .select_as::<LabelCountRow>()
    .await?;
    let channel_rows = db::query!(
        "SELECT COALESCE(NULLIF(BTRIM(channel), ''), 'direct') AS label, CAST(count(*) AS bigint) AS count
         FROM traffic_events
         WHERE asset_id = {asset_id}
         GROUP BY 1
         ORDER BY CAST(count(*) AS bigint) DESC, label ASC"
    )
    .select_as::<LabelCountRow>()
    .await?;

    let total_events = total_views + total_clicks + total_redirects;
    let devices = build_breakdown(device_rows, "Desktop", total_events);
    let channels = build_breakdown(channel_rows, "direct", total_events);

    let timeline_rows = db::query!(
        "SELECT to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS day, event_type,
                CAST(count(*) AS bigint) AS count
         FROM traffic_events
         WHERE asset_id = {asset_id}
         GROUP BY 1, 2"
    )
    .select_as::<TimelineRow>()
    .await?;
    let mut timeline_map: HashMap<String, (i64, i64, i64)> = HashMap::new();
    for row in timeline_rows {
        let entry = timeline_map.entry(row.day).or_insert((0, 0, 0));
        match row.event_type.as_str() {
            "view" => entry.0 = row.count,
            "click" => entry.1 = row.count,
            "redirect" => entry.2 = row.count,
            _ => {}
        }
    }

    let today = laravel::now().date();
    let mut timeline = Vec::with_capacity(TIMELINE_WINDOW_DAYS as usize);
    for offset in (0..TIMELINE_WINDOW_DAYS).rev() {
        let date = today.minus(i64::from(offset).days());
        let key = date.format("%Y-%m-%d");
        let (views, clicks, redirects) = timeline_map.get(&key).copied().unwrap_or((0, 0, 0));
        timeline.push(TimelinePointDto {
            date: key,
            views,
            clicks,
            redirects,
        });
    }

    let recent_rows = db::query!(
        "SELECT id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser, os,
                referrer, ip_hash, source, created_at
         FROM traffic_events
         WHERE asset_id = {asset_id}
         ORDER BY created_at DESC, id DESC
         LIMIT 50"
    )
    .select_as::<TrafficEventRow>()
    .await?;
    let recent_events = recent_rows
        .into_iter()
        .map(|row| TrafficEventDto {
            id: row.id,
            workspace_id: row.workspace_id,
            project_id: row.project_id,
            asset_id: row.asset_id,
            event_type: row.event_type,
            target_url: row.target_url,
            block_id: row.block_id,
            channel: row.channel,
            device: row.device,
            browser: row.browser,
            os: row.os,
            referrer: row.referrer,
            ip_hash: row.ip_hash,
            source: row.source,
            created_at: row.created_at,
        })
        .collect();

    let ctr = if total_views > 0 {
        100.0 * (total_clicks + total_redirects) as f64 / total_views as f64
    } else {
        0.0
    };

    Ok(AssetAnalyticsDto {
        asset_id,
        timeline_window_days: TIMELINE_WINDOW_DAYS,
        summary: TrafficSummaryDto {
            total_views,
            total_clicks,
            total_redirects,
            ctr,
            unique_visitors,
        },
        devices,
        channels,
        timeline,
        recent_events,
    })
}

fn build_breakdown(rows: Vec<LabelCountRow>, default_label: &str, total_events: i64) -> Vec<BreakdownDto> {
    if total_events <= 0 {
        return Vec::new();
    }
    let mut rows: Vec<LabelCountRow> = rows
        .into_iter()
        .map(|row| {
            let label = row.label.trim();
            LabelCountRow {
                label: if label.is_empty() {
                    default_label.to_owned()
                } else {
                    label.to_owned()
                },
                count: row.count,
            }
        })
        .collect();
    rows.sort_by(|left, right| right.count.cmp(&left.count).then_with(|| left.label.cmp(&right.label)));
    if rows.len() > 20 {
        let rest = rows.split_off(20);
        let other_count: i64 = rest.iter().map(|row| row.count).sum();
        rows.push(LabelCountRow {
            label: "Other".to_owned(),
            count: other_count,
        });
        rows.sort_by(|left, right| right.count.cmp(&left.count).then_with(|| left.label.cmp(&right.label)));
    }
    let total = total_events as f64;
    rows.into_iter()
        .map(|row| BreakdownDto {
            label: row.label,
            count: row.count,
            percentage: 100.0 * row.count as f64 / total,
        })
        .collect()
}
