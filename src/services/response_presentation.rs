use std::collections::HashSet;

use laravel::db;
use laravel::str::Uuid;
use serde_json::Value;

use crate::auth::{AuthUser, PERM_RESPONSES};
use crate::dto::response_presentation::{PresentationDashboard, PresentationWidget, ResponsePresentationDto};
use crate::services::workspace_settings;
use crate::support::AppError;

const ALLOWED_KEYS: &[&str] = &[
    "widget_config_version",
    "revision",
    "preset",
    "hidden_columns",
    "column_order",
    "fields",
    "sort",
    "time_field",
    "timezone",
    "remapped",
    "dashboards",
    "preferred_dashboard_id",
];
const PRESETS: &[&str] = &["overview", "quality", "review", "custom"];
const WIDGET_TYPES: &[&str] = &["metric", "category", "histogram", "trend", "table", "narrative"];
const MEASURES: &[&str] = &[
    "total",
    "answered",
    "missing",
    "completion",
    "sum",
    "mean",
    "median",
    "min",
    "max",
];
const VARIANTS: &[&str] = &["bar", "column", "donut", "pie", "lollipop", "area", "line"];

fn invalid() -> AppError {
    AppError::InvalidPresentation
}

fn has_control(value: &str) -> bool {
    value.chars().any(char::is_control)
}

pub(crate) async fn authorize(auth: &AuthUser, asset_id: Uuid) -> Result<(), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    if !workspace_settings::is_feature_enabled(auth.workspace_id, "pages")
        .await
        .map_err(|_| AppError::PresentationUnavailable)?
    {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    #[derive(db::FromRow)]
    struct AssetRow {
        project_id: Option<Uuid>,
    }
    let asset: Option<AssetRow> = db::query!(
        "SELECT project_id FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<AssetRow>()
    .await
    .map_err(|_| AppError::PresentationUnavailable)?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if asset
        .project_id
        .is_some_and(|project_id| !auth.can_access_project(project_id))
    {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

fn normalize_string_list(
    items: Vec<String>,
    max_items: usize,
    max_len: usize,
    label: &str,
) -> Result<Vec<String>, AppError> {
    if items.len() > max_items {
        return Err(invalid());
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(items.len());
    for raw in items {
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty() || trimmed.len() > max_len || has_control(&trimmed) || !seen.insert(trimmed.clone()) {
            return Err(AppError::InvalidPresentation);
        }
        out.push(trimmed);
    }
    let _ = label;
    Ok(out)
}

fn normalize_time_field(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("submitted".to_owned());
    }
    if trimmed.len() > 100 || has_control(trimmed) || trimmed.chars().any(char::is_whitespace) {
        return Err(invalid());
    }
    Ok(trimmed.to_owned())
}

fn normalize_timezone(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("UTC".to_owned());
    }
    if trimmed.len() > 100
        || has_control(trimmed)
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.eq_ignore_ascii_case("local")
    {
        return Err(invalid());
    }
    Ok(trimmed.to_owned())
}

fn normalize_uuid(raw: &str) -> Result<String, AppError> {
    let id = Uuid::parse_str(raw.trim()).map_err(|_| AppError::InvalidPresentation)?;
    Ok(id.to_string())
}

fn validate_widget(widget: &mut PresentationWidget, seen_ids: &mut HashSet<String>) -> Result<(), AppError> {
    widget.id = normalize_uuid(&widget.id)?;
    if !seen_ids.insert(widget.id.clone()) {
        return Err(invalid());
    }
    widget.title = widget.title.trim().to_owned();
    if widget.title.is_empty() || widget.title.chars().count() > 100 || has_control(&widget.title) {
        return Err(invalid());
    }
    widget.description = widget.description.trim().to_owned();
    if widget.description.chars().count() > 300 || has_control(&widget.description) {
        return Err(invalid());
    }
    if !(1..=3).contains(&widget.span) {
        return Err(invalid());
    }
    widget.widget_type = widget.widget_type.trim().to_ascii_lowercase();
    if !WIDGET_TYPES.contains(&widget.widget_type.as_str()) {
        return Err(invalid());
    }
    widget.measure = widget.measure.trim().to_ascii_lowercase();
    if !widget.measure.is_empty() && !MEASURES.contains(&widget.measure.as_str()) {
        return Err(invalid());
    }
    widget.variant = widget.variant.trim().to_ascii_lowercase();
    if !widget.variant.is_empty() && !VARIANTS.contains(&widget.variant.as_str()) {
        return Err(invalid());
    }
    if widget.widget_type == "metric" && !widget.variant.is_empty() {
        return Err(invalid());
    }
    if matches!(widget.widget_type.as_str(), "table" | "narrative") && !widget.variant.is_empty() {
        return Err(invalid());
    }
    widget.fields = normalize_string_list(std::mem::take(&mut widget.fields), 100, 100, "fields")?;
    Ok(())
}

pub(crate) fn validate_dashboard_for_query(dashboard: &mut PresentationDashboard) -> Result<(), AppError> {
    let mut seen_ids = HashSet::new();
    validate_dashboard(dashboard, &mut seen_ids)?;
    if dashboard.widgets.is_empty() || dashboard.config_version != 1 {
        return Err(AppError::InvalidDashboard);
    }
    Ok(())
}

fn validate_dashboard(dashboard: &mut PresentationDashboard, seen_ids: &mut HashSet<String>) -> Result<(), AppError> {
    dashboard.id = normalize_uuid(&dashboard.id)?;
    if !seen_ids.insert(dashboard.id.clone()) {
        return Err(invalid());
    }
    dashboard.name = dashboard.name.trim().to_owned();
    let name_len = dashboard.name.chars().count();
    if name_len == 0 || name_len > 80 || has_control(&dashboard.name) {
        return Err(invalid());
    }
    dashboard.kind = dashboard.kind.trim().to_ascii_lowercase();
    if dashboard.kind.len() > 40 || has_control(&dashboard.kind) {
        return Err(invalid());
    }
    dashboard.preset = dashboard.preset.trim().to_ascii_lowercase();
    if !dashboard.preset.is_empty() && !PRESETS.contains(&dashboard.preset.as_str()) {
        return Err(invalid());
    }
    if !(0..=1).contains(&dashboard.config_version) {
        return Err(invalid());
    }
    if dashboard.versions.len() > 1000 {
        return Err(invalid());
    }
    let mut seen_versions = HashSet::new();
    for version in &dashboard.versions {
        if *version <= 0 || *version > 1_000_000 || !seen_versions.insert(*version) {
            return Err(invalid());
        }
    }
    if (dashboard.kind.is_empty() || dashboard.preset.is_empty())
        && (dashboard.config_version != 0 || !dashboard.widgets.is_empty() || !dashboard.versions.is_empty())
    {
        return Err(invalid());
    }
    if dashboard.config_version == 0 {
        if !dashboard.widgets.is_empty() || !dashboard.versions.is_empty() {
            return Err(invalid());
        }
    } else if dashboard.widgets.is_empty() || dashboard.widgets.len() > 8 {
        return Err(invalid());
    }
    let mut seen_widgets = HashSet::new();
    for widget in &mut dashboard.widgets {
        validate_widget(widget, &mut seen_widgets)?;
    }
    dashboard.fields = normalize_string_list(std::mem::take(&mut dashboard.fields), 100, 100, "fields")?;
    dashboard.time_field = normalize_time_field(&dashboard.time_field)?;
    dashboard.timezone = normalize_timezone(&dashboard.timezone)?;
    Ok(())
}

fn validate_presentation(input: Value) -> Result<ResponsePresentationDto, AppError> {
    let Some(map) = input.as_object() else {
        return Err(invalid());
    };
    if map.keys().any(|key| !ALLOWED_KEYS.contains(&key.as_str())) {
        return Err(invalid());
    }
    let Some(revision_value) = map.get("revision") else {
        return Err(invalid());
    };
    let Some(revision) = revision_value.as_i64() else {
        return Err(invalid());
    };
    if revision < 0 {
        return Err(invalid());
    }
    let mut dto: ResponsePresentationDto = serde_json::from_value(input).map_err(|_| AppError::InvalidPresentation)?;
    dto.revision = revision;
    if !(0..=1).contains(&dto.widget_config_version) {
        return Err(invalid());
    }
    dto.preset = dto.preset.trim().to_ascii_lowercase();
    if dto.preset.is_empty() {
        dto.preset = "overview".to_owned();
    }
    if !PRESETS.contains(&dto.preset.as_str()) {
        return Err(invalid());
    }
    dto.hidden_columns = normalize_string_list(std::mem::take(&mut dto.hidden_columns), 500, 100, "hidden_columns")?;
    dto.column_order = normalize_string_list(std::mem::take(&mut dto.column_order), 500, 100, "column_order")?;
    dto.fields = normalize_string_list(std::mem::take(&mut dto.fields), 100, 100, "fields")?;
    if dto.sort.len() > 3 {
        return Err(invalid());
    }
    for sort in &mut dto.sort {
        sort.field = sort.field.trim().to_owned();
        if sort.field.is_empty() || sort.field.len() > 100 || has_control(&sort.field) {
            return Err(invalid());
        }
        sort.direction = sort.direction.trim().to_ascii_lowercase();
        if !matches!(sort.direction.as_str(), "asc" | "desc") {
            return Err(invalid());
        }
    }
    dto.time_field = normalize_time_field(&dto.time_field)?;
    dto.timezone = normalize_timezone(&dto.timezone)?;
    if dto.dashboards.len() > 12 {
        return Err(invalid());
    }
    let mut dashboard_ids = HashSet::new();
    for dashboard in &mut dto.dashboards {
        validate_dashboard(dashboard, &mut dashboard_ids)?;
    }
    dto.preferred_dashboard_id = dto.preferred_dashboard_id.trim().to_owned();
    if !dto.preferred_dashboard_id.is_empty() {
        let preferred = normalize_uuid(&dto.preferred_dashboard_id)?;
        if !dashboard_ids.contains(&preferred) {
            return Err(invalid());
        }
        dto.preferred_dashboard_id = preferred;
    }
    Ok(dto)
}

pub async fn get_presentation(auth: &AuthUser, asset_id: Uuid) -> Result<ResponsePresentationDto, AppError> {
    authorize(auth, asset_id).await?;
    let workspace_id = auth.workspace_id;
    let user_id = auth.id;
    #[derive(db::FromRow)]
    struct PresentationRow {
        revision: i64,
        settings: String,
    }
    let row: Option<PresentationRow> = db::query!(
        "SELECT revision, settings::text AS settings FROM response_presentations
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND user_id = {user_id}"
    )
    .select_one_as::<PresentationRow>()
    .await
    .map_err(|_| AppError::PresentationUnavailable)?;
    let Some(row) = row else {
        return Ok(ResponsePresentationDto::default());
    };
    let mut dto: ResponsePresentationDto =
        serde_json::from_str(&row.settings).map_err(|_| AppError::PresentationUnavailable)?;
    dto.revision = row.revision;
    Ok(dto)
}

pub async fn save_presentation(
    auth: &AuthUser,
    asset_id: Uuid,
    input: Value,
) -> Result<ResponsePresentationDto, AppError> {
    authorize(auth, asset_id).await?;
    let mut dto = validate_presentation(input)?;
    let requested_revision = dto.revision;
    let new_revision = requested_revision + 1;
    dto.revision = new_revision;
    let settings_json = serde_json::to_string(&dto).map_err(|_| AppError::PresentationUnavailable)?;
    let widget_config_version = dto.widget_config_version as i32;
    let workspace_id = auth.workspace_id;
    let user_id = auth.id;
    let outcome: Result<Result<ResponsePresentationDto, AppError>, laravel::Error> = db::transaction(async |_| {
        let existing: Option<i64> = db::query!(
            "SELECT revision FROM response_presentations
             WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND user_id = {user_id}
             FOR UPDATE"
        )
        .select_one_as::<i64>()
        .await?;
        match existing {
            None => {
                if requested_revision != 0 {
                    return Ok(Err(AppError::PresentationChanged));
                }
                db::query!(
                    "INSERT INTO response_presentations
                     (workspace_id, asset_id, user_id, revision, widget_config_version, settings, created_at, updated_at)
                     VALUES ({workspace_id}, {asset_id}, {user_id}, {new_revision}, {widget_config_version},
                             CAST({settings_json} AS jsonb), now(), now())"
                )
                .insert()
                .await?;
            }
            Some(current) => {
                if current != requested_revision {
                    return Ok(Err(AppError::PresentationChanged));
                }
                let updated = db::query!(
                    "UPDATE response_presentations
                     SET revision = {new_revision}, widget_config_version = {widget_config_version},
                         settings = CAST({settings_json} AS jsonb), updated_at = now()
                     WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND user_id = {user_id}
                       AND revision = {requested_revision}"
                )
                .update()
                .await?;
                if updated != 1 {
                    return Ok(Err(AppError::PresentationChanged));
                }
            }
        }
        Ok(Ok(dto.clone()))
    })
    .await;
    match outcome {
        Ok(Ok(saved)) => Ok(saved),
        Ok(Err(error)) => Err(error),
        Err(_) => Err(AppError::PresentationUnavailable),
    }
}
