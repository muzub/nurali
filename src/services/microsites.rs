use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use url::Url;

use crate::auth::{AuthUser, PERM_CREATE, PERM_EDIT, PERM_PUBLISH, PERM_RESPONSES};
use crate::dto::microsites::{
    CreateMicrositeInput, MicrositeAbilitiesDto, MicrositeDetailDto, MicrositeDto, MicrositeListDto, MicrositeQuery,
    PublicMicrositeDto, PublishedMicrositeDto, UpdateMicrositeDraftInput,
};
use crate::services::audit;
use crate::services::workspace_settings;
use crate::support::AppError;

const DEFAULT_COLOR: &str = "#0f7a4f";
const DEFAULT_THEME_ACCENT: &str = "#0f7a4f";
const DEFAULT_THEME_STYLE: &str = "minimal";
const ALLOWED_THEME_STYLES: &[&str] = &["minimal", "warm", "bold"];
const MAX_BLOCKS: usize = 20;

#[derive(db::FromRow)]
struct MicrositeRow {
    id: Uuid,
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    owner_name: Option<String>,
    title: String,
    description: String,
    slug: String,
    status: String,
    color: String,
    revision: i32,
    updated_at: Timestamp,
    published_version: Option<i32>,
    published_at: Option<Timestamp>,
}

impl From<MicrositeRow> for MicrositeDto {
    fn from(row: MicrositeRow) -> Self {
        Self {
            id: row.id,
            workspace_id: row.workspace_id,
            project_id: row.project_id.filter(|project_id| *project_id != Uuid::nil()),
            owner_id: row.owner_id,
            owner_name: row.owner_name,
            title: row.title,
            description: row.description,
            slug: row.slug,
            status: row.status,
            color: row.color,
            revision: row.revision,
            updated_at: row.updated_at,
            published_version: row.published_version,
            published_at: row.published_at,
        }
    }
}

#[derive(db::FromRow)]
struct MicrositeDraftRow {
    content: String,
    revision: i32,
}

#[derive(db::FromRow)]
struct PublishedMicrositeRow {
    version: i32,
    title: String,
    description: String,
    slug: String,
    content_snapshot: String,
    published_at: Timestamp,
}

#[derive(db::FromRow)]
struct PublicMicrositeRow {
    microsite_id: Uuid,
    workspace_id: Uuid,
    title: String,
    description: String,
    slug: String,
    version: i32,
    color: String,
    content_snapshot: String,
    published_at: Timestamp,
}

fn parse_json_column<T: DeserializeOwned>(text: &str, label: &str) -> Result<T, AppError> {
    serde_json::from_str(text).map_err(|error| AppError::Internal(format!("invalid {label}: {error}")))
}

fn validation(field: &str, message: impl Into<String>) -> AppError {
    AppError::ValidationFailed {
        field: field.to_owned(),
        message: message.into(),
    }
}

pub async fn feature_enabled(workspace_id: Uuid) -> bool {
    workspace_settings::is_feature_enabled(workspace_id, "microsites")
        .await
        .unwrap_or(true)
}

async fn ensure_feature_enabled(workspace_id: Uuid) -> Result<(), AppError> {
    if feature_enabled(workspace_id).await {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn raw_abilities(auth: &AuthUser) -> MicrositeAbilitiesDto {
    MicrositeAbilitiesDto {
        create: auth.has_permission(PERM_CREATE),
        edit: auth.has_permission(PERM_EDIT),
        publish: auth.has_permission(PERM_PUBLISH),
    }
}

pub async fn abilities(auth: &AuthUser) -> MicrositeAbilitiesDto {
    if !feature_enabled(auth.workspace_id).await {
        return MicrositeAbilitiesDto::default();
    }
    raw_abilities(auth)
}

fn can_read(auth: &AuthUser) -> bool {
    auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
        || auth.has_permission(PERM_PUBLISH)
        || auth.has_permission(PERM_RESPONSES)
}

fn can_view_microsite(auth: &AuthUser, microsite: &MicrositeDto) -> bool {
    auth.has_all_projects()
        || microsite.owner_id == auth.id
        || microsite.project_id.is_none()
        || microsite
            .project_id
            .is_some_and(|project_id| auth.assigned_project_ids.contains(&project_id))
}

fn ensure_view_access(auth: &AuthUser, microsite: &MicrositeDto) -> Result<(), AppError> {
    if can_view_microsite(auth, microsite) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn ensure_write_access(auth: &AuthUser, microsite: &MicrositeDto) -> Result<(), AppError> {
    let allowed = match microsite.project_id {
        Some(project_id) => auth.can_access_project(project_id),
        None => auth.has_all_projects() || microsite.owner_id == auth.id,
    };
    if allowed { Ok(()) } else { Err(AppError::Forbidden) }
}

fn ensure_content_editor_owner(auth: &AuthUser, microsite: &MicrositeDto) -> Result<(), AppError> {
    if auth.role_id == "content_editor" && microsite.owner_id != auth.id {
        Err(AppError::Forbidden)
    } else {
        Ok(())
    }
}

async fn load_microsite_row(workspace_id: Uuid, microsite_id: Uuid) -> Result<Option<MicrositeDto>, AppError> {
    let row: Option<MicrositeRow> = db::query!(
        "SELECT m.id, m.workspace_id, m.project_id, m.owner_id, u.name AS owner_name, m.title, m.description, m.slug,
                m.status, m.color, m.revision, m.updated_at, v.version AS published_version, v.published_at
         FROM microsites m
         LEFT JOIN users u ON u.id = m.owner_id
         LEFT JOIN microsite_published_versions v ON v.microsite_id = m.id AND v.status = 'active'
         WHERE m.id = {microsite_id} AND m.workspace_id = {workspace_id} AND m.deleted_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<MicrositeRow>()
    .await?;
    Ok(row.map(MicrositeDto::from))
}

async fn find_microsite(workspace_id: Uuid, microsite_id: Uuid) -> Result<MicrositeDto, AppError> {
    load_microsite_row(workspace_id, microsite_id)
        .await?
        .ok_or(AppError::MicrositeNotFound)
}

async fn find_draft(microsite_id: Uuid) -> Result<Option<MicrositeDraftRow>, AppError> {
    let row: Option<MicrositeDraftRow> = db::query!(
        "SELECT content::text AS content, revision
         FROM microsite_drafts
         WHERE microsite_id = {microsite_id}"
    )
    .select_one_as::<MicrositeDraftRow>()
    .await?;
    Ok(row)
}

async fn load_detail_internal(workspace_id: Uuid, microsite_id: Uuid) -> Result<MicrositeDetailDto, AppError> {
    let microsite = find_microsite(workspace_id, microsite_id).await?;
    let draft = find_draft(microsite_id)
        .await?
        .ok_or_else(|| AppError::Internal("microsite draft missing".to_owned()))?;
    let content = parse_json_column::<Value>(&draft.content, "microsite content")?;
    let published_row: Option<PublishedMicrositeRow> = db::query!(
        "SELECT version, title, description, slug, content_snapshot::text AS content_snapshot, published_at
         FROM microsite_published_versions
         WHERE microsite_id = {microsite_id} AND status = 'active'
         ORDER BY published_at DESC, version DESC
         LIMIT 1"
    )
    .select_one_as::<PublishedMicrositeRow>()
    .await?;
    let published = match published_row {
        Some(row) => Some(PublishedMicrositeDto {
            version: row.version,
            title: row.title,
            description: row.description,
            slug: row.slug,
            content: parse_json_column::<Value>(&row.content_snapshot, "microsite content snapshot")?,
            published_at: row.published_at,
        }),
        None => None,
    };
    let published_slug = published.as_ref().map(|value| value.slug.clone());
    Ok(MicrositeDetailDto {
        microsite,
        content,
        published,
        published_slug,
    })
}

pub async fn list_microsites(auth: &AuthUser, query: MicrositeQuery) -> Result<MicrositeListDto, AppError> {
    let enabled = feature_enabled(auth.workspace_id).await;
    let abilities = if enabled {
        raw_abilities(auth)
    } else {
        MicrositeAbilitiesDto::default()
    };
    if !enabled {
        return Ok(MicrositeListDto {
            microsites: Vec::new(),
            abilities,
        });
    }
    if !can_read(auth) {
        return Err(AppError::Forbidden);
    }

    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT m.id, m.workspace_id, m.project_id, m.owner_id, u.name AS owner_name, m.title, m.description, m.slug,
                m.status, m.color, m.revision, m.updated_at, v.version AS published_version, v.published_at
         FROM microsites m
         LEFT JOIN users u ON u.id = m.owner_id
         LEFT JOIN microsite_published_versions v ON v.microsite_id = m.id AND v.status = 'active'
         WHERE m.workspace_id = {workspace_id} AND m.deleted_at IS NULL
         ORDER BY m.updated_at DESC, m.id ASC"
    )
    .select_as::<MicrositeRow>()
    .await?;

    let project_filter = query.project_id;
    let status_filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);

    let mut microsites = Vec::new();
    for row in rows {
        let microsite = MicrositeDto::from(row);
        if !can_view_microsite(auth, &microsite) {
            continue;
        }
        if project_filter.is_some_and(|expected| microsite.project_id != Some(expected)) {
            continue;
        }
        if status_filter
            .as_deref()
            .is_some_and(|expected| !microsite.status.eq_ignore_ascii_case(expected))
        {
            continue;
        }
        if let Some(needle) = search.as_deref() {
            let haystack = format!("{} {} {}", microsite.title, microsite.description, microsite.slug).to_lowercase();
            if !haystack.contains(needle) {
                continue;
            }
        }
        microsites.push(microsite);
    }

    Ok(MicrositeListDto { microsites, abilities })
}

pub async fn get_microsite(auth: &AuthUser, microsite_id: Uuid) -> Result<MicrositeDetailDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !can_read(auth) {
        return Err(AppError::Forbidden);
    }
    let microsite = find_microsite(auth.workspace_id, microsite_id).await?;
    ensure_view_access(auth, &microsite)?;
    load_detail_internal(auth.workspace_id, microsite_id).await
}

async fn resolve_project(auth: &AuthUser, requested: Option<Uuid>) -> Result<Uuid, AppError> {
    if let Some(project_id) = requested {
        if project_id == Uuid::nil() {
            return Ok(project_id);
        }
        let workspace_id = auth.workspace_id;
        let found: Option<Uuid> =
            db::query!("SELECT id FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}")
                .select_one_as::<Uuid>()
                .await?;
        if found.is_none() || !auth.can_access_project(project_id) {
            return Err(AppError::Forbidden);
        }
        return Ok(project_id);
    }

    Ok(auth.assigned_project_ids.first().copied().unwrap_or(Uuid::nil()))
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
        Err(validation(
            "slug",
            "slug must be 3-64 lowercase letters, numbers, or single hyphens",
        ))
    }
}

fn build_draft_slug(title: &str, raw_slug: Option<&str>, microsite_id: Uuid) -> String {
    if let Some(raw) = raw_slug {
        let normalized = normalize_slug(raw);
        if !normalized.is_empty() {
            return normalized;
        }
    }
    let from_title = normalize_slug(title);
    if !from_title.is_empty() {
        return from_title;
    }
    let id_text = microsite_id.to_string();
    format!("microsite-{}", &id_text[..8.min(id_text.len())])
}

fn validate_title(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(validation("title", "title is required"));
    }
    if trimmed.chars().count() > 160 {
        return Err(validation("title", "title may not be greater than 160 characters"));
    }
    Ok(trimmed.to_owned())
}

fn validate_description(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > 1000 {
        return Err(validation(
            "description",
            "description may not be greater than 1000 characters",
        ));
    }
    Ok(trimmed.to_owned())
}

fn is_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit)
}

fn validate_color(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if !is_hex_color(trimmed) {
        return Err(validation("color", "color must be a #RRGGBB hex color"));
    }
    Ok(trimmed.to_owned())
}

fn default_display_name(title: &str) -> String {
    title.trim().chars().take(120).collect::<String>().trim().to_owned()
}

fn reject_unknown(map: &Map<String, Value>, allowed: &[&str], field: &str, label: &str) -> Result<(), AppError> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(validation(field, format!("{label} has unknown field \"{key}\"")));
        }
    }
    Ok(())
}

fn normalize_string(
    map: &Map<String, Value>,
    key: &str,
    field: &str,
    label: &str,
    max: usize,
    multiline: bool,
    required: bool,
) -> Result<String, AppError> {
    let value = match map.get(key) {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.as_str()),
        Some(_) => return Err(validation(field, format!("{label} must be a string"))),
    };
    let trimmed = value.unwrap_or("").trim();
    if multiline {
        if trimmed.contains('\0') {
            return Err(validation(
                field,
                format!("{label} contains invalid control characters"),
            ));
        }
    } else if trimmed.contains(['\0', '\r', '\n']) {
        return Err(validation(
            field,
            format!("{label} must not contain control characters"),
        ));
    }
    if trimmed.is_empty() && required {
        return Err(validation(field, format!("{label} is required")));
    }
    if trimmed.chars().count() > max {
        return Err(validation(
            field,
            format!("{label} may not be greater than {max} characters"),
        ));
    }
    Ok(trimmed.to_owned())
}

fn valid_http_url(value: &str) -> bool {
    match Url::parse(value) {
        Ok(parsed) => {
            matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some_and(|host| !host.is_empty())
        }
        Err(_) => false,
    }
}

fn validate_url_value(value: &str, field: &str, label: &str) -> Result<(), AppError> {
    if value.is_empty() {
        return Ok(());
    }
    if value
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
        || !valid_http_url(value)
    {
        return Err(validation(field, format!("{label} must be a valid http or https URL")));
    }
    Ok(())
}

fn validate_email_value(value: &str, field: &str, label: &str) -> Result<(), AppError> {
    if value.is_empty() {
        return Ok(());
    }
    let valid = match value.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.is_empty()
                && !domain.contains('@')
                && !value
                    .chars()
                    .any(|character| character.is_whitespace() || character.is_control())
        }
        None => false,
    };
    if valid {
        Ok(())
    } else {
        Err(validation(field, format!("{label} must be a valid email address")))
    }
}

fn normalize_profile_flag(map: &Map<String, Value>, key: &str, field: &str, label: &str) -> Result<bool, AppError> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(true),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(validation(field, format!("{label} must be a boolean"))),
    }
}

fn valid_social_url(value: &str) -> bool {
    if value.is_empty()
        || value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return false;
    }
    if valid_http_url(value) {
        return true;
    }
    if let Some(rest) = value.strip_prefix("mailto:") {
        return !rest.is_empty() && validate_email_value(rest, "content.profile.social_items", "url").is_ok();
    }
    if let Some(rest) = value.strip_prefix("tel:") {
        return !rest.is_empty()
            && rest
                .chars()
                .all(|character| character.is_ascii_digit() || matches!(character, '+' | '-' | '(' | ')'));
    }
    value.contains('@') && validate_email_value(value, "content.profile.social_items", "url").is_ok()
}

fn normalize_social_items(raw: Option<&Value>) -> Result<Vec<Value>, AppError> {
    let items = match raw {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => {
            return Err(validation(
                "content.profile.social_items",
                "social_items must be an array",
            ));
        }
    };
    if items.len() > 20 {
        return Err(validation(
            "content.profile.social_items",
            "a profile may not have more than 20 social items",
        ));
    }
    let mut seen_ids = HashSet::new();
    let mut normalized = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let prefix = format!("social_items[{index}]");
        let Some(map) = item.as_object() else {
            return Err(validation(
                "content.profile.social_items",
                format!("{prefix} must be an object"),
            ));
        };
        reject_unknown(
            map,
            &["id", "platform", "label", "icon", "url", "active"],
            "content.profile.social_items",
            &prefix,
        )?;
        let id = normalize_string(
            map,
            "id",
            "content.profile.social_items",
            &format!("{prefix}.id"),
            64,
            false,
            true,
        )?;
        if !seen_ids.insert(id.clone()) {
            return Err(validation(
                "content.profile.social_items",
                format!("{prefix}.id must be unique"),
            ));
        }
        let platform = normalize_string(
            map,
            "platform",
            "content.profile.social_items",
            &format!("{prefix}.platform"),
            40,
            false,
            true,
        )?;
        let label = normalize_string(
            map,
            "label",
            "content.profile.social_items",
            &format!("{prefix}.label"),
            80,
            false,
            false,
        )?;
        let icon = normalize_string(
            map,
            "icon",
            "content.profile.social_items",
            &format!("{prefix}.icon"),
            80,
            false,
            false,
        )?;
        let url = normalize_string(
            map,
            "url",
            "content.profile.social_items",
            &format!("{prefix}.url"),
            500,
            false,
            false,
        )?;
        if !url.is_empty() && !valid_social_url(&url) {
            return Err(validation(
                "content.profile.social_items",
                format!("{prefix}.url must be a valid http(s) URL, email, mailto:, or tel: link"),
            ));
        }
        let active = match map.get("active") {
            None | Some(Value::Null) => true,
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                return Err(validation(
                    "content.profile.social_items",
                    format!("{prefix}.active must be a boolean"),
                ));
            }
        };
        normalized.push(json!({
            "id": id,
            "platform": platform,
            "label": label,
            "icon": icon,
            "url": url,
            "active": active,
        }));
    }
    Ok(normalized)
}

fn normalize_profile(raw: Option<&Value>, title: &str) -> Result<Value, AppError> {
    let empty = Map::new();
    let map = match raw {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => return Err(validation("content.profile", "profile must be an object")),
    };
    reject_unknown(
        map,
        &[
            "display_name",
            "headline",
            "bio",
            "avatar_url",
            "email",
            "phone",
            "location",
            "show_avatar",
            "show_title",
            "show_bio",
            "show_socials",
            "show_branding",
            "social_items",
        ],
        "content.profile",
        "profile",
    )?;

    let mut display_name = normalize_string(
        map,
        "display_name",
        "content.profile.display_name",
        "display_name",
        120,
        false,
        false,
    )?;
    if display_name.is_empty() {
        display_name = default_display_name(title);
    }
    let headline = normalize_string(
        map,
        "headline",
        "content.profile.headline",
        "headline",
        160,
        false,
        false,
    )?;
    let bio = normalize_string(map, "bio", "content.profile.bio", "bio", 2000, true, false)?;
    let avatar_url = normalize_string(
        map,
        "avatar_url",
        "content.profile.avatar_url",
        "avatar_url",
        1000,
        false,
        false,
    )?;
    validate_url_value(&avatar_url, "content.profile.avatar_url", "avatar_url")?;
    let email = normalize_string(map, "email", "content.profile.email", "email", 255, false, false)?;
    validate_email_value(&email, "content.profile.email", "email")?;
    let phone = normalize_string(map, "phone", "content.profile.phone", "phone", 50, false, false)?;
    let location = normalize_string(
        map,
        "location",
        "content.profile.location",
        "location",
        160,
        false,
        false,
    )?;

    let show_avatar = normalize_profile_flag(map, "show_avatar", "content.profile.show_avatar", "show_avatar")?;
    let show_title = normalize_profile_flag(map, "show_title", "content.profile.show_title", "show_title")?;
    let show_bio = normalize_profile_flag(map, "show_bio", "content.profile.show_bio", "show_bio")?;
    let show_socials = normalize_profile_flag(map, "show_socials", "content.profile.show_socials", "show_socials")?;
    let show_branding = normalize_profile_flag(map, "show_branding", "content.profile.show_branding", "show_branding")?;
    let social_items = normalize_social_items(map.get("social_items"))?;

    Ok(json!({
        "display_name": display_name,
        "headline": headline,
        "bio": bio,
        "avatar_url": avatar_url,
        "email": email,
        "phone": phone,
        "location": location,
        "show_avatar": show_avatar,
        "show_title": show_title,
        "show_bio": show_bio,
        "show_socials": show_socials,
        "show_branding": show_branding,
        "social_items": social_items,
    }))
}

fn normalize_theme(raw: Option<&Value>) -> Result<Value, AppError> {
    let empty = Map::new();
    let map = match raw {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => return Err(validation("content.theme", "theme must be an object")),
    };
    reject_unknown(map, &["accent", "style"], "content.theme", "theme")?;

    let accent = match map.get("accent") {
        None | Some(Value::Null) => DEFAULT_THEME_ACCENT.to_owned(),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if !is_hex_color(trimmed) {
                return Err(validation("content.theme.accent", "accent must be a #RRGGBB hex color"));
            }
            trimmed.to_owned()
        }
        Some(_) => return Err(validation("content.theme.accent", "accent must be a string")),
    };
    let style = match map.get("style") {
        None | Some(Value::Null) => DEFAULT_THEME_STYLE.to_owned(),
        Some(Value::String(text)) => {
            let normalized = text.trim().to_ascii_lowercase();
            if !ALLOWED_THEME_STYLES.contains(&normalized.as_str()) {
                return Err(validation(
                    "content.theme.style",
                    "style must be one of minimal, warm, or bold",
                ));
            }
            normalized
        }
        Some(_) => return Err(validation("content.theme.style", "style must be a string")),
    };

    Ok(json!({ "accent": accent, "style": style }))
}

fn block_text(
    map: &Map<String, Value>,
    index: usize,
    key: &str,
    max: usize,
    multiline: bool,
    required: bool,
) -> Result<String, AppError> {
    normalize_string(
        map,
        key,
        "content.blocks",
        &format!("blocks[{index}].{key}"),
        max,
        multiline,
        required,
    )
}

fn items_array(map: &Map<String, Value>, index: usize, max: usize) -> Result<&[Value], AppError> {
    match map.get("items") {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(items)) => {
            if items.len() > max {
                return Err(validation(
                    "content.blocks",
                    format!("blocks[{index}].items may not have more than {max} items"),
                ));
            }
            Ok(items.as_slice())
        }
        Some(_) => Err(validation(
            "content.blocks",
            format!("blocks[{index}].items must be an array"),
        )),
    }
}

fn normalize_block(map: &Map<String, Value>, index: usize) -> Result<Value, AppError> {
    let id = normalize_string(
        map,
        "id",
        "content.blocks",
        &format!("blocks[{index}].id"),
        64,
        false,
        true,
    )?;
    let block_type = normalize_string(
        map,
        "type",
        "content.blocks",
        &format!("blocks[{index}].type"),
        32,
        false,
        true,
    )?;

    match block_type.as_str() {
        "hero" => normalize_hero_block(map, index, &id),
        "text" => normalize_text_block(map, index, &id),
        "links" => normalize_links_block(map, index, &id),
        "contact" => normalize_contact_block(map, index, &id),
        "stats" => normalize_stats_block(map, index, &id),
        "faq" => normalize_faq_block(map, index, &id),
        _ => Err(validation(
            "content.blocks",
            format!("blocks[{index}] has unknown type \"{block_type}\""),
        )),
    }
}

fn normalize_hero_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &["id", "type", "title", "subtitle", "image_url", "cta_label", "cta_url"],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, true)?;
    let subtitle = block_text(map, index, "subtitle", 300, false, false)?;
    let image_url = block_text(map, index, "image_url", 1000, false, false)?;
    validate_url_value(&image_url, "content.blocks", &format!("blocks[{index}].image_url"))?;
    let cta_label = block_text(map, index, "cta_label", 60, false, false)?;
    let cta_url = block_text(map, index, "cta_url", 1000, false, false)?;
    validate_url_value(&cta_url, "content.blocks", &format!("blocks[{index}].cta_url"))?;
    Ok(json!({
        "id": id,
        "type": "hero",
        "title": title,
        "subtitle": subtitle,
        "image_url": image_url,
        "cta_label": cta_label,
        "cta_url": cta_url,
    }))
}

fn normalize_text_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &["id", "type", "title", "body"],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, false)?;
    let body = block_text(map, index, "body", 5000, true, true)?;
    Ok(json!({
        "id": id,
        "type": "text",
        "title": title,
        "body": body,
    }))
}

fn normalize_links_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &["id", "type", "title", "items"],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, false)?;
    let items = items_array(map, index, 20)?;
    let mut normalized = Vec::with_capacity(items.len());
    for (item_index, item) in items.iter().enumerate() {
        let prefix = format!("blocks[{index}].items[{item_index}]");
        let Some(item_map) = item.as_object() else {
            return Err(validation("content.blocks", format!("{prefix} must be an object")));
        };
        reject_unknown(item_map, &["label", "url", "description"], "content.blocks", &prefix)?;
        let label = normalize_string(
            item_map,
            "label",
            "content.blocks",
            &format!("{prefix}.label"),
            80,
            false,
            true,
        )?;
        let url = normalize_string(
            item_map,
            "url",
            "content.blocks",
            &format!("{prefix}.url"),
            1000,
            false,
            true,
        )?;
        validate_url_value(&url, "content.blocks", &format!("{prefix}.url"))?;
        let description = normalize_string(
            item_map,
            "description",
            "content.blocks",
            &format!("{prefix}.description"),
            200,
            false,
            false,
        )?;
        normalized.push(json!({
            "label": label,
            "url": url,
            "description": description,
        }));
    }
    Ok(json!({
        "id": id,
        "type": "links",
        "title": title,
        "items": normalized,
    }))
}

fn normalize_contact_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &[
            "id",
            "type",
            "title",
            "email",
            "phone",
            "address",
            "website",
            "instagram",
            "whatsapp",
        ],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, false)?;
    let email = block_text(map, index, "email", 255, false, false)?;
    validate_email_value(&email, "content.blocks", &format!("blocks[{index}].email"))?;
    let phone = block_text(map, index, "phone", 50, false, false)?;
    let address = block_text(map, index, "address", 300, false, false)?;
    let website = block_text(map, index, "website", 500, false, false)?;
    validate_url_value(&website, "content.blocks", &format!("blocks[{index}].website"))?;
    let instagram = block_text(map, index, "instagram", 200, false, false)?;
    let whatsapp = block_text(map, index, "whatsapp", 50, false, false)?;
    Ok(json!({
        "id": id,
        "type": "contact",
        "title": title,
        "email": email,
        "phone": phone,
        "address": address,
        "website": website,
        "instagram": instagram,
        "whatsapp": whatsapp,
    }))
}

fn normalize_stats_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &["id", "type", "title", "items"],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, false)?;
    let items = items_array(map, index, 12)?;
    let mut normalized = Vec::with_capacity(items.len());
    for (item_index, item) in items.iter().enumerate() {
        let prefix = format!("blocks[{index}].items[{item_index}]");
        let Some(item_map) = item.as_object() else {
            return Err(validation("content.blocks", format!("{prefix} must be an object")));
        };
        reject_unknown(item_map, &["label", "value"], "content.blocks", &prefix)?;
        let label = normalize_string(
            item_map,
            "label",
            "content.blocks",
            &format!("{prefix}.label"),
            80,
            false,
            true,
        )?;
        let value = normalize_string(
            item_map,
            "value",
            "content.blocks",
            &format!("{prefix}.value"),
            40,
            false,
            true,
        )?;
        normalized.push(json!({ "label": label, "value": value }));
    }
    Ok(json!({
        "id": id,
        "type": "stats",
        "title": title,
        "items": normalized,
    }))
}

fn normalize_faq_block(map: &Map<String, Value>, index: usize, id: &str) -> Result<Value, AppError> {
    reject_unknown(
        map,
        &["id", "type", "title", "items"],
        "content.blocks",
        &format!("blocks[{index}]"),
    )?;
    let title = block_text(map, index, "title", 160, false, false)?;
    let items = items_array(map, index, 20)?;
    let mut normalized = Vec::with_capacity(items.len());
    for (item_index, item) in items.iter().enumerate() {
        let prefix = format!("blocks[{index}].items[{item_index}]");
        let Some(item_map) = item.as_object() else {
            return Err(validation("content.blocks", format!("{prefix} must be an object")));
        };
        reject_unknown(item_map, &["question", "answer"], "content.blocks", &prefix)?;
        let question = normalize_string(
            item_map,
            "question",
            "content.blocks",
            &format!("{prefix}.question"),
            200,
            false,
            true,
        )?;
        let answer = normalize_string(
            item_map,
            "answer",
            "content.blocks",
            &format!("{prefix}.answer"),
            1000,
            true,
            true,
        )?;
        normalized.push(json!({ "question": question, "answer": answer }));
    }
    Ok(json!({
        "id": id,
        "type": "faq",
        "title": title,
        "items": normalized,
    }))
}

fn normalize_blocks(raw: Option<&Value>) -> Result<Vec<Value>, AppError> {
    let items = match raw {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(items)) => items,
        Some(_) => return Err(validation("content.blocks", "blocks must be an array")),
    };
    if items.len() > MAX_BLOCKS {
        return Err(validation(
            "content.blocks",
            "a microsite may not have more than 20 blocks",
        ));
    }
    let mut seen_ids = HashSet::new();
    let mut blocks = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(map) = item.as_object() else {
            return Err(validation(
                "content.blocks",
                format!("blocks[{index}] must be an object"),
            ));
        };
        let block = normalize_block(map, index)?;
        let id = block.get("id").and_then(Value::as_str).unwrap_or_default().to_owned();
        if !seen_ids.insert(id) {
            return Err(validation(
                "content.blocks",
                format!("blocks[{index}] has duplicate id"),
            ));
        }
        blocks.push(block);
    }
    Ok(blocks)
}

pub fn normalize_content(input: &Value, title: &str) -> Result<Value, AppError> {
    if input.is_null() {
        return Ok(json!({
            "profile": {
                "display_name": default_display_name(title),
                "headline": "",
                "bio": "",
                "avatar_url": "",
                "email": "",
                "phone": "",
                "location": "",
                "show_avatar": true,
                "show_title": true,
                "show_bio": true,
                "show_socials": true,
                "show_branding": true,
                "social_items": [],
            },
            "theme": {
                "accent": DEFAULT_THEME_ACCENT,
                "style": DEFAULT_THEME_STYLE,
            },
            "blocks": [],
        }));
    }
    let Some(map) = input.as_object() else {
        return Err(validation("content", "content must be an object"));
    };
    reject_unknown(map, &["profile", "theme", "blocks"], "content", "content")?;
    let profile = normalize_profile(map.get("profile"), title)?;
    let theme = normalize_theme(map.get("theme"))?;
    let blocks = normalize_blocks(map.get("blocks"))?;
    Ok(json!({
        "profile": profile,
        "theme": theme,
        "blocks": blocks,
    }))
}

pub async fn create_microsite(
    auth: &AuthUser,
    input: impl Into<CreateMicrositeInput>,
) -> Result<MicrositeDetailDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_CREATE) {
        return Err(AppError::Forbidden);
    }

    let input = input.into();
    let project_id = resolve_project(auth, input.project_id).await?;
    let microsite_id = laravel::str::uuid7();
    let title = validate_title(input.title.as_deref().unwrap_or_default())?;
    let description = validate_description(input.description.as_deref().unwrap_or_default())?;
    let color = validate_color(input.color.as_deref().unwrap_or(DEFAULT_COLOR))?;
    let slug = build_draft_slug(&title, input.slug.as_deref(), microsite_id);
    let content = normalize_content(input.content.as_ref().unwrap_or(&Value::Null), &title)?;
    let stored_project_id = if project_id == Uuid::nil() {
        None
    } else {
        Some(project_id)
    };
    let workspace_id = auth.workspace_id;
    let owner_id = auth.id;
    let audit_metadata = json!({
        "title": title,
        "slug": slug,
        "project_id": stored_project_id,
    });

    db::transaction(async |_| {
        db::query!(
            "INSERT INTO microsites
             (id, workspace_id, project_id, owner_id, title, description, slug, status, color, revision, created_at,
              updated_at)
             VALUES ({microsite_id}, {workspace_id}, {stored_project_id}, {owner_id}, {title}, {description}, {slug},
                     'Draft', {color}, 1, now(), now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO microsite_drafts (microsite_id, content, revision, updated_by, updated_at)
             VALUES ({microsite_id}, {content}, 1, {owner_id}, now())"
        )
        .insert()
        .await?;
        Ok(())
    })
    .await?;

    let _ = audit::record_for(
        auth,
        "microsite_created",
        "microsite",
        &microsite_id.to_string(),
        audit_metadata,
    )
    .await;

    load_detail_internal(workspace_id, microsite_id).await
}

pub async fn update_draft(
    auth: &AuthUser,
    microsite_id: Uuid,
    input: impl Into<UpdateMicrositeDraftInput>,
) -> Result<MicrositeDetailDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_EDIT) {
        return Err(AppError::Forbidden);
    }

    let input = input.into();
    let microsite = find_microsite(auth.workspace_id, microsite_id).await?;
    ensure_write_access(auth, &microsite)?;
    ensure_content_editor_owner(auth, &microsite)?;

    let draft_row = find_draft(microsite_id)
        .await?
        .ok_or_else(|| AppError::Internal("microsite draft missing".to_owned()))?;
    let expected_revision = input.expected_revision.ok_or(AppError::RevisionConflict)?;
    if expected_revision != i64::from(draft_row.revision) {
        return Err(AppError::RevisionConflict);
    }

    let mut title = microsite.title.clone();
    if let Some(raw) = input.title.as_deref() {
        title = validate_title(raw)?;
    }
    let mut description = microsite.description.clone();
    if let Some(raw) = input.description.as_deref() {
        description = validate_description(raw)?;
    }
    let mut slug = microsite.slug.clone();
    if let Some(raw) = input.slug.as_deref() {
        slug = normalize_slug(raw);
    }
    let mut color = microsite.color.clone();
    if let Some(raw) = input.color.as_deref() {
        color = validate_color(raw)?;
    }

    let existing_content = parse_json_column::<Value>(&draft_row.content, "microsite content")?;
    let content = match input.content {
        Some(raw) => normalize_content(&raw, &title)?,
        None => existing_content,
    };

    let new_revision = draft_row.revision + 1;
    let updated_by = auth.id;
    let workspace_id = auth.workspace_id;
    let audit_metadata = json!({
        "title": title,
        "slug": slug,
        "revision": new_revision,
    });

    let outcome: Result<(), AppError> = db::transaction(async |_| {
        let updated: Option<i32> = db::query!(
            "UPDATE microsite_drafts
             SET content = {content}, revision = {new_revision}, updated_by = {updated_by}, updated_at = now()
             WHERE microsite_id = {microsite_id} AND revision = {expected_revision}
             RETURNING revision"
        )
        .update_returning_as::<i32>()
        .await?;
        if updated.is_none() {
            return Ok(Err(AppError::RevisionConflict));
        }
        db::query!(
            "UPDATE microsites
             SET title = {title}, description = {description}, slug = {slug}, color = {color}, revision = {new_revision},
                 updated_at = now()
             WHERE id = {microsite_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(()))
    })
    .await?;
    outcome?;

    let _ = audit::record_for(
        auth,
        "microsite_updated",
        "microsite",
        &microsite_id.to_string(),
        audit_metadata,
    )
    .await;

    load_detail_internal(workspace_id, microsite_id).await
}

pub async fn publish_microsite(auth: &AuthUser, microsite_id: Uuid) -> Result<MicrositeDetailDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let microsite = find_microsite(auth.workspace_id, microsite_id).await?;
    ensure_write_access(auth, &microsite)?;
    ensure_content_editor_owner(auth, &microsite)?;

    let draft_row = find_draft(microsite_id)
        .await?
        .ok_or_else(|| AppError::Internal("microsite draft missing".to_owned()))?;
    let raw_content = parse_json_column::<Value>(&draft_row.content, "microsite content")?;
    let content = normalize_content(&raw_content, &microsite.title)?;
    let title = validate_title(&microsite.title)?;
    let description = validate_description(&microsite.description)?;
    let color = validate_color(&microsite.color)?;
    let slug = microsite.slug.trim().to_owned();
    validate_publish_slug(&slug)?;

    let other_microsite: Option<Uuid> = db::query!(
        "SELECT v.microsite_id
         FROM microsite_published_versions v
         JOIN microsites m ON m.id = v.microsite_id
         WHERE v.slug = {slug} AND v.status = 'active' AND v.microsite_id <> {microsite_id}
           AND m.deleted_at IS NULL
         LIMIT 1"
    )
    .select_one_as::<Uuid>()
    .await?;
    if other_microsite.is_some() {
        return Err(validation("slug", "slug is already in use"));
    }

    let version_id = laravel::str::uuid7();
    let workspace_id = auth.workspace_id;
    let published_by = auth.id;
    let draft_revision = draft_row.revision;

    let outcome: Result<i32, AppError> = db::transaction(async |_| {
        db::query!(
            "UPDATE microsite_published_versions
             SET status = 'superseded'
             WHERE microsite_id = {microsite_id} AND status = 'active'"
        )
        .update()
        .await?;
        let next_version: Option<i32> = db::query!(
            "SELECT COALESCE(MAX(version), 0) + 1 AS next_version
             FROM microsite_published_versions
             WHERE microsite_id = {microsite_id}"
        )
        .scalar::<i32>()
        .await?;
        let version = next_version.unwrap_or(1);
        let inserted = db::query!(
            "INSERT INTO microsite_published_versions
             (id, microsite_id, version, title, description, slug, content_snapshot, published_by, published_at,
              status)
             VALUES ({version_id}, {microsite_id}, {version}, {title}, {description}, {slug}, {content},
                     {published_by}, now(), 'active')"
        )
        .insert()
        .await;
        if let Err(error) = inserted {
            if error.to_string().contains("uq_microsite_published_active_slug") {
                return Ok(Err(validation("slug", "slug is already in use")));
            }
            return Err(error);
        }
        db::query!(
            "UPDATE microsites
             SET status = 'Published', title = {title}, description = {description}, slug = {slug}, color = {color},
                 revision = {draft_revision}, updated_at = now()
             WHERE id = {microsite_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
        )
        .update()
        .await?;
        Ok(Ok(version))
    })
    .await?;
    let version = outcome?;

    let _ = audit::record_for(
        auth,
        "microsite_published",
        "microsite",
        &microsite_id.to_string(),
        json!({ "version": version, "slug": slug }),
    )
    .await;

    load_detail_internal(workspace_id, microsite_id).await
}

pub async fn deactivate_microsite(auth: &AuthUser, microsite_id: Uuid) -> Result<MicrositeDetailDto, AppError> {
    ensure_feature_enabled(auth.workspace_id).await?;
    if !auth.has_permission(PERM_PUBLISH) {
        return Err(AppError::Forbidden);
    }

    let microsite = find_microsite(auth.workspace_id, microsite_id).await?;
    ensure_write_access(auth, &microsite)?;
    ensure_content_editor_owner(auth, &microsite)?;

    let workspace_id = auth.workspace_id;
    let slug = microsite.slug.clone();
    db::query!(
        "UPDATE microsites
         SET status = 'Inactive', updated_at = now()
         WHERE id = {microsite_id} AND workspace_id = {workspace_id} AND deleted_at IS NULL"
    )
    .update()
    .await?;

    let _ = audit::record_for(
        auth,
        "microsite_deactivated",
        "microsite",
        &microsite_id.to_string(),
        json!({ "slug": slug }),
    )
    .await;

    load_detail_internal(workspace_id, microsite_id).await
}

pub async fn record_microsite_click(slug: &str, block_id_raw: &str) -> Result<(), AppError> {
    let slug = slug.trim();
    if slug.is_empty() {
        return Err(AppError::InvalidSlug);
    }
    let block_id = block_id_raw.trim();
    if block_id.is_empty() {
        return Err(AppError::MissingBlockId);
    }
    let dto = load_public_microsite(slug).await?;
    let content = &dto.content;
    let valid = if let Some(social_id) = block_id.strip_prefix("social:") {
        let social_id = social_id.trim();
        !social_id.is_empty()
            && content
                .get("profile")
                .and_then(|profile| profile.get("social_items"))
                .and_then(Value::as_array)
                .is_some_and(|items| {
                    items.iter().any(|item| {
                        item.get("id").and_then(Value::as_str).map(str::trim) == Some(social_id)
                            && item.get("active").and_then(Value::as_bool).unwrap_or(true)
                            && item
                                .get("url")
                                .and_then(Value::as_str)
                                .is_some_and(|url| !url.trim().is_empty())
                    })
                })
    } else {
        content.get("blocks").and_then(Value::as_array).is_some_and(|blocks| {
            blocks.iter().any(|block| {
                block.get("id").and_then(Value::as_str).map(str::trim) == Some(block_id)
                    && block.get("active").and_then(Value::as_bool).unwrap_or(true)
            })
        })
    };
    if !valid {
        return Err(AppError::InvalidBlockId);
    }
    let microsite_id = dto.microsite_id;
    let version = dto.version;
    db::query!(
        "INSERT INTO microsite_block_clicks (microsite_id, version, block_id, clicks, updated_at)
         VALUES ({microsite_id}, {version}, {block_id}, 1, now())
         ON CONFLICT (microsite_id, version, block_id)
         DO UPDATE SET clicks = microsite_block_clicks.clicks + 1, updated_at = now()"
    )
    .insert()
    .await?;
    Ok(())
}

async fn load_public_microsite(slug: &str) -> Result<PublicMicrositeDto, AppError> {
    let slug = slug.trim();
    let row: Option<PublicMicrositeRow> = db::query!(
        "SELECT v.microsite_id, m.workspace_id, v.title, v.description, v.slug, v.version, m.color,
                v.content_snapshot::text AS content_snapshot, v.published_at
         FROM microsite_published_versions v
         JOIN microsites m ON m.id = v.microsite_id
         WHERE v.slug = {slug} AND v.status = 'active' AND m.deleted_at IS NULL AND m.status = 'Published'
         ORDER BY v.published_at DESC, v.version DESC
         LIMIT 1"
    )
    .select_one_as::<PublicMicrositeRow>()
    .await?;
    let row = row.ok_or(AppError::MicrositeNotFound)?;
    if !feature_enabled(row.workspace_id).await {
        return Err(AppError::MicrositeNotFound);
    }
    let content = parse_json_column::<Value>(&row.content_snapshot, "microsite content snapshot")?;
    Ok(PublicMicrositeDto {
        microsite_id: row.microsite_id,
        title: row.title,
        description: row.description,
        slug: row.slug,
        version: row.version,
        color: row.color,
        content,
        published_at: row.published_at,
    })
}

pub async fn public_microsite(slug: &str) -> Result<PublicMicrositeDto, AppError> {
    let dto = load_public_microsite(slug).await?;
    let microsite_id = dto.microsite_id;
    let version = dto.version;
    if let Err(error) = db::query!(
        "INSERT INTO microsite_visits (microsite_id, version, views, updated_at)
         VALUES ({microsite_id}, {version}, 1, now())
         ON CONFLICT (microsite_id, version)
         DO UPDATE SET views = microsite_visits.views + 1, updated_at = now()"
    )
    .insert()
    .await
    {
        tracing::warn!(%error, "microsite view could not be counted");
    }
    Ok(dto)
}

pub async fn public_microsite_views(slug: &str) -> Result<i64, AppError> {
    let dto = load_public_microsite(slug).await?;
    let microsite_id = dto.microsite_id;
    let version = dto.version;
    let views: Option<i64> =
        db::query!("SELECT views FROM microsite_visits WHERE microsite_id = {microsite_id} AND version = {version}")
            .select_one_as::<i64>()
            .await?;
    Ok(views.unwrap_or(0))
}
