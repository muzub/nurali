use std::collections::{BTreeMap, HashMap};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, Timestamp, ToSpan, civil};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::AuthUser;
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::response_dashboard::{
    DashboardAggregateDto, DashboardBucket, DashboardColumn, DashboardFieldSummary, DashboardHistogramBucket,
    DashboardNarrative, DashboardOptionCount, DashboardWidgetResult,
};
use crate::dto::response_presentation::{PresentationDashboard, PresentationWidget};
use crate::services::response_presentation;
use crate::support::AppError;

const REQUEST_KEYS: &[&str] = &["dashboard_id", "definition", "revision", "query"];
const QUERY_KEYS: &[&str] = &["timezone", "time_field", "date"];
const DATE_KEYS: &[&str] = &["field", "from", "to", "timezone"];
const DEFINITION_KEYS: &[&str] = &[
    "kind",
    "config_version",
    "versions",
    "widgets",
    "id",
    "name",
    "preset",
    "fields",
    "time_field",
    "timezone",
    "remapped",
];
const WIDGET_KEYS: &[&str] = &[
    "id",
    "type",
    "title",
    "description",
    "fields",
    "measure",
    "variant",
    "span",
    "remapped",
];
const CONTENT_FIELD_TYPES: &[&str] = &["heading", "markdown", "break", "pin"];
const MAX_TREND_BUCKETS: usize = 120;

#[derive(Debug, Default)]
struct DateOptions {
    field: Option<String>,
    from: Option<String>,
    to: Option<String>,
    timezone: Option<String>,
}

#[derive(Debug, Default)]
struct QueryOptions {
    timezone: Option<String>,
    time_field: Option<String>,
    date: Option<DateOptions>,
}

#[derive(Debug, Default)]
struct QueryRequest {
    dashboard_id: Option<String>,
    definition: Option<PresentationDashboard>,
    revision: Option<i64>,
    query: QueryOptions,
}

#[derive(db::FromRow)]
struct PageVersionRow {
    version: i32,
    fields_snapshot: String,
    settings_snapshot: String,
}

#[derive(db::FromRow)]
struct PageDraftRow {
    fields: String,
    settings: String,
}

#[derive(db::FromRow)]
struct SubmissionRow {
    answers: String,
    created_at: Timestamp,
}

struct RowData {
    answers: BTreeMap<String, SubmissionAnswerDto>,
    created_at: Timestamp,
}

struct PageContext {
    title: String,
    fields: Vec<FieldDto>,
    fields_by_id: HashMap<String, FieldDto>,
    version: i32,
    available_versions: Vec<i32>,
    has_approval_versions: bool,
}

struct SummaryData {
    summary: DashboardFieldSummary,
    numeric_values: Vec<f64>,
}

#[derive(Default)]
struct NumericStats {
    mean: Option<String>,
    median: Option<String>,
    minimum: Option<String>,
    maximum: Option<String>,
    sum: Option<String>,
}

fn invalid() -> AppError {
    AppError::InvalidDashboard
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    tracing::warn!(%error, "response dashboard is unavailable");
    AppError::DashboardUnavailable
}

fn clean_optional_string(value: Option<&Value>, field: &str) -> Result<Option<String>, AppError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.chars().count() > 200 || trimmed.chars().any(char::is_control) {
                return Err(invalid());
            }
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_owned()))
            }
        }
        Some(_) => {
            let _ = field;
            Err(invalid())
        }
    }
}

fn parse_date_options(value: Option<&Value>) -> Result<Option<DateOptions>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Some(map) = value.as_object() else {
        return Err(invalid());
    };
    if map.keys().any(|key| !DATE_KEYS.contains(&key.as_str())) {
        return Err(invalid());
    }
    Ok(Some(DateOptions {
        field: clean_optional_string(map.get("field"), "field")?,
        from: clean_optional_string(map.get("from"), "from")?,
        to: clean_optional_string(map.get("to"), "to")?,
        timezone: clean_optional_string(map.get("timezone"), "timezone")?,
    }))
}

fn parse_query_options(value: Option<&Value>) -> Result<QueryOptions, AppError> {
    let Some(value) = value else {
        return Err(invalid());
    };
    let Some(map) = value.as_object() else {
        return Err(invalid());
    };
    if map.keys().any(|key| !QUERY_KEYS.contains(&key.as_str())) {
        return Err(invalid());
    }
    Ok(QueryOptions {
        timezone: clean_optional_string(map.get("timezone"), "timezone")?,
        time_field: clean_optional_string(map.get("time_field"), "time_field")?,
        date: parse_date_options(map.get("date"))?,
    })
}

fn validate_definition_shape(value: &Value) -> Result<(), AppError> {
    let Some(map) = value.as_object() else {
        return Err(invalid());
    };
    if map.keys().any(|key| !DEFINITION_KEYS.contains(&key.as_str())) {
        return Err(invalid());
    }
    if let Some(widgets) = map.get("widgets") {
        let Some(items) = widgets.as_array() else {
            return Err(invalid());
        };
        for widget in items {
            let Some(widget_map) = widget.as_object() else {
                return Err(invalid());
            };
            if widget_map.keys().any(|key| !WIDGET_KEYS.contains(&key.as_str())) {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn parse_request(input: Value) -> Result<QueryRequest, AppError> {
    let Some(map) = input.as_object() else {
        return Err(invalid());
    };
    if map.keys().any(|key| !REQUEST_KEYS.contains(&key.as_str())) {
        return Err(invalid());
    }
    let dashboard_id = match map.get("dashboard_id") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Err(invalid());
            }
            Some(trimmed.to_owned())
        }
        Some(_) => return Err(invalid()),
    };
    let definition = match map.get("definition") {
        None | Some(Value::Null) => None,
        Some(value) => {
            validate_definition_shape(value)?;
            Some(serde_json::from_value::<PresentationDashboard>(value.clone()).map_err(|_| invalid())?)
        }
    };
    if dashboard_id.is_some() == definition.is_some() {
        return Err(invalid());
    }
    let revision = match map.get("revision") {
        None | Some(Value::Null) => None,
        Some(value) => {
            let Some(revision) = value.as_i64() else {
                return Err(invalid());
            };
            if revision < 0 {
                return Err(invalid());
            }
            Some(revision)
        }
    };
    let query = parse_query_options(map.get("query"))?;
    Ok(QueryRequest {
        dashboard_id,
        definition,
        revision,
        query,
    })
}

async fn resolve_dashboard(
    auth: &AuthUser,
    asset_id: Uuid,
    request: &QueryRequest,
) -> Result<PresentationDashboard, AppError> {
    let needs_saved = request.dashboard_id.is_some() || request.revision.is_some();
    let saved = if needs_saved {
        let presentation =
            response_presentation::get_presentation(auth, asset_id)
                .await
                .map_err(|error| match error {
                    AppError::PresentationUnavailable => AppError::DashboardUnavailable,
                    other => other,
                })?;
        if let Some(revision) = request.revision
            && presentation.revision != revision
        {
            return Err(AppError::PresentationChanged);
        }
        Some(presentation)
    } else {
        None
    };

    let mut dashboard = if let Some(raw_id) = request.dashboard_id.as_deref() {
        let id = Uuid::parse_str(raw_id.trim()).map_err(|_| invalid())?.to_string();
        let Some(presentation) = saved else {
            return Err(invalid());
        };
        presentation
            .dashboards
            .into_iter()
            .find(|dashboard| dashboard.id == id)
            .ok_or_else(invalid)?
    } else {
        request.definition.clone().ok_or_else(invalid)?
    };
    response_presentation::validate_dashboard_for_query(&mut dashboard).map_err(|_| AppError::InvalidDashboard)?;
    Ok(dashboard)
}

async fn load_page_context(auth: &AuthUser, asset_id: Uuid) -> Result<PageContext, AppError> {
    let workspace_id = auth.workspace_id;
    let title: Option<String> = db::query!(
        "SELECT title FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .scalar::<String>()
    .await
    .map_err(unavailable)?;
    let Some(title) = title else {
        return Err(AppError::AssetNotFound);
    };

    let versions: Vec<PageVersionRow> = db::query!(
        "SELECT version, fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id} AND status = 'active'
         ORDER BY version DESC"
    )
    .select_as::<PageVersionRow>()
    .await
    .map_err(unavailable)?;

    let (fields_text, settings_text, version, available_versions, has_approval_versions) =
        if let Some(latest) = versions.first() {
            let approval = serde_json::from_str::<Value>(&latest.settings_snapshot)
                .ok()
                .and_then(|value| value.get("approval").and_then(Value::as_bool))
                .unwrap_or(false);
            let has_approval = versions.iter().any(|row| {
                serde_json::from_str::<Value>(&row.settings_snapshot)
                    .ok()
                    .and_then(|value| value.get("approval").and_then(Value::as_bool))
                    .unwrap_or(false)
            });
            (
                latest.fields_snapshot.clone(),
                latest.settings_snapshot.clone(),
                latest.version,
                versions.iter().map(|row| row.version).collect::<Vec<_>>(),
                approval || has_approval,
            )
        } else {
            let draft: Option<PageDraftRow> = db::query!(
                "SELECT fields::text AS fields, settings::text AS settings
                 FROM asset_drafts WHERE asset_id = {asset_id}"
            )
            .select_one_as::<PageDraftRow>()
            .await
            .map_err(unavailable)?;
            match draft {
                Some(draft) => {
                    let approval = serde_json::from_str::<Value>(&draft.settings)
                        .ok()
                        .and_then(|value| value.get("approval").and_then(Value::as_bool))
                        .unwrap_or(false);
                    (draft.fields, draft.settings, 0, Vec::new(), approval)
                }
                None => (String::from("[]"), String::from("{}"), 0, Vec::new(), false),
            }
        };
    let _ = settings_text;

    let fields: Vec<FieldDto> = serde_json::from_str(&fields_text).map_err(unavailable)?;
    let fields_by_id = fields
        .iter()
        .cloned()
        .map(|field| (field.id.clone(), field))
        .collect::<HashMap<_, _>>();
    Ok(PageContext {
        title,
        fields,
        fields_by_id,
        version,
        available_versions,
        has_approval_versions,
    })
}

fn is_analyzable_field(field: &FieldDto) -> bool {
    let field_type = field.field_type.trim().to_ascii_lowercase();
    !field.sensitive && !CONTENT_FIELD_TYPES.contains(&field_type.as_str())
}

fn is_numeric_field(field: &FieldDto) -> bool {
    matches!(
        field.field_type.trim().to_ascii_lowercase().as_str(),
        "number" | "rating"
    )
}

fn is_category_field(field: &FieldDto) -> bool {
    matches!(
        field.field_type.trim().to_ascii_lowercase().as_str(),
        "choice" | "dropdown" | "checkboxes" | "rating" | "terms" | "lookup" | "short" | "number"
    )
}

fn validate_widget_bindings(
    dashboard: &PresentationDashboard,
    fields_by_id: &HashMap<String, FieldDto>,
) -> Result<(), AppError> {
    for widget in &dashboard.widgets {
        for field_id in &widget.fields {
            let Some(field) = fields_by_id.get(field_id) else {
                return Err(invalid());
            };
            if !is_analyzable_field(field) {
                return Err(invalid());
            }
        }
        let widget_type = widget.widget_type.trim().to_ascii_lowercase();
        let measure = widget.measure.trim().to_ascii_lowercase();
        match widget_type.as_str() {
            "metric" => {
                if measure.is_empty() || measure == "total" {
                    if !widget.fields.is_empty() {
                        return Err(invalid());
                    }
                } else {
                    if widget.fields.len() != 1 {
                        return Err(invalid());
                    }
                    if matches!(measure.as_str(), "sum" | "mean" | "median" | "min" | "max") {
                        let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                            return Err(invalid());
                        };
                        if !is_numeric_field(field) {
                            return Err(invalid());
                        }
                    }
                }
            }
            "category" => {
                if !measure.is_empty() || widget.fields.len() != 1 {
                    return Err(invalid());
                }
                let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                    return Err(invalid());
                };
                if !is_category_field(field) {
                    return Err(invalid());
                }
            }
            "histogram" => {
                if !measure.is_empty() || widget.fields.len() != 1 {
                    return Err(invalid());
                }
                let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                    return Err(invalid());
                };
                if !is_numeric_field(field) {
                    return Err(invalid());
                }
            }
            "trend" => {
                if !measure.is_empty() || !widget.fields.is_empty() {
                    return Err(invalid());
                }
            }
            "table" => {
                if !measure.is_empty() || widget.fields.is_empty() {
                    return Err(invalid());
                }
            }
            "narrative" => {
                if !measure.is_empty() {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    Ok(())
}

fn validate_timezone_choice(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok("UTC".to_owned());
    }
    if trimmed.len() > 100
        || trimmed.chars().any(char::is_control)
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.eq_ignore_ascii_case("local")
        || TimeZone::get(trimmed).is_err()
    {
        return Err(invalid());
    }
    Ok(trimmed.to_owned())
}

fn validate_time_field(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "submitted" || trimmed == "created_at" {
        return Ok("submitted".to_owned());
    }
    Err(invalid())
}

fn local_midnight(date: civil::Date, timezone: &str) -> Result<Timestamp, AppError> {
    date.at(0, 0, 0, 0)
        .in_tz(timezone)
        .map(|zoned| zoned.timestamp())
        .map_err(unavailable)
}

fn answer_is_missing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn answer_for<'a>(row: &'a RowData, field_id: &str) -> Option<&'a Value> {
    let answer = row.answers.get(field_id)?;
    if answer.pin_protected || answer.sensitive {
        return None;
    }
    let value = &answer.value;
    if answer_is_missing(value) {
        return None;
    }
    Some(value)
}

fn stringify_value(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
        Value::Bool(flag) => Some(if *flag { "Ya".to_owned() } else { "Tidak".to_owned() }),
        Value::Number(number) => Some(number.to_string()),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(stringify_value).collect();
            if parts.is_empty() { None } else { Some(parts.join(", ")) }
        }
        Value::Object(_) => Some(value.to_string()),
    }
}

fn parse_number(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let rounded = (value * 100.0).round() / 100.0;
    if (rounded.fract()).abs() < f64::EPSILON {
        format!("{rounded:.0}")
    } else {
        let text = format!("{rounded:.2}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn resolve_option(field: &FieldDto, raw: &str) -> (String, String) {
    for option in &field.options {
        let id = option.id.trim();
        let label = option.label.trim();
        if id == raw || label == raw {
            let value = if id.is_empty() { raw.to_owned() } else { id.to_owned() };
            let display = if label.is_empty() {
                raw.to_owned()
            } else {
                label.to_owned()
            };
            return (value, display);
        }
    }
    (raw.to_owned(), raw.to_owned())
}

fn histogram(values: &[f64]) -> Vec<DashboardHistogramBucket> {
    if values.is_empty() {
        return Vec::new();
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max - min).abs() < f64::EPSILON {
        return vec![DashboardHistogramBucket {
            label: format_number(min),
            lower: format_number(min),
            upper: format_number(max),
            count: i64::try_from(values.len()).unwrap_or(i64::MAX),
            last: true,
        }];
    }
    let bucket_count = 5usize;
    let width = (max - min) / bucket_count as f64;
    let mut counts = vec![0i64; bucket_count];
    for value in values {
        let raw_index = ((value - min) / width).floor();
        let index = if raw_index.is_finite() && raw_index >= 0.0 {
            (raw_index as usize).min(bucket_count - 1)
        } else {
            0
        };
        counts[index] = counts[index].saturating_add(1);
    }
    counts
        .into_iter()
        .enumerate()
        .map(|(index, count)| {
            let lower = min + width * index as f64;
            let upper = if index + 1 == bucket_count {
                max
            } else {
                min + width * (index + 1) as f64
            };
            let lower_text = format_number(lower);
            let upper_text = format_number(upper);
            DashboardHistogramBucket {
                label: format!("{lower_text}–{upper_text}"),
                lower: lower_text,
                upper: upper_text,
                count,
                last: index + 1 == bucket_count,
            }
        })
        .collect()
}

fn summarize_field(field: &FieldDto, rows: &[RowData]) -> SummaryData {
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let mut answered = 0i64;
    let mut numeric_values = Vec::new();
    let mut counts: BTreeMap<String, (String, i64)> = BTreeMap::new();
    let field_type = field.field_type.trim().to_ascii_lowercase();

    for row in rows {
        let Some(value) = answer_for(row, &field.id) else {
            continue;
        };
        answered = answered.saturating_add(1);
        if is_numeric_field(field)
            && let Some(number) = parse_number(value)
        {
            numeric_values.push(number);
        }
        if is_category_field(field) {
            match (field_type.as_str(), value) {
                ("checkboxes", Value::Array(items)) => {
                    for item in items {
                        if let Some(text) = stringify_value(item) {
                            let (canonical, label) = resolve_option(field, &text);
                            let entry = counts.entry(canonical).or_insert_with(|| (label, 0));
                            entry.1 = entry.1.saturating_add(1);
                        }
                    }
                }
                ("checkboxes", Value::String(text)) => {
                    for part in text.split(',').map(str::trim).filter(|part| !part.is_empty()) {
                        let (canonical, label) = resolve_option(field, part);
                        let entry = counts.entry(canonical).or_insert_with(|| (label, 0));
                        entry.1 = entry.1.saturating_add(1);
                    }
                }
                _ => {
                    if let Some(text) = stringify_value(value) {
                        let (canonical, label) = resolve_option(field, &text);
                        let entry = counts.entry(canonical).or_insert_with(|| (label, 0));
                        entry.1 = entry.1.saturating_add(1);
                    }
                }
            }
        }
    }

    let mut distribution: Vec<DashboardOptionCount> = counts
        .into_iter()
        .map(|(value, (label, count))| DashboardOptionCount { value, label, count })
        .collect();
    distribution.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.label.cmp(&b.label)));

    let mut numeric_stats = NumericStats::default();
    let histogram_buckets = if !numeric_values.is_empty() {
        let mut sorted = numeric_values.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let sum: f64 = sorted.iter().sum();
        let count = sorted.len() as f64;
        let mean = sum / count;
        let median = if sorted.len() % 2 == 1 {
            sorted[sorted.len() / 2]
        } else {
            (sorted[sorted.len() / 2 - 1] + sorted[sorted.len() / 2]) / 2.0
        };
        let min = sorted[0];
        let max = sorted[sorted.len() - 1];
        numeric_stats = NumericStats {
            mean: Some(format_number(mean)),
            median: Some(format_number(median)),
            minimum: Some(format_number(min)),
            maximum: Some(format_number(max)),
            sum: Some(format_number(sum)),
        };
        histogram(&numeric_values)
    } else {
        Vec::new()
    };

    let summary = DashboardFieldSummary {
        key: field.id.clone(),
        label: field.label.clone(),
        field_type: field.field_type.clone(),
        eligible_n: total,
        answered_n: answered,
        missing_n: total.saturating_sub(answered),
        invalid_n: 0,
        not_applicable_n: 0,
        not_present_n: 0,
        unknown_eligibility_n: 0,
        unknown_timezone_n: 0,
        unverified_lookup_n: 0,
        mean: numeric_stats.mean,
        median: numeric_stats.median,
        minimum: numeric_stats.minimum,
        maximum: numeric_stats.maximum,
        sum: numeric_stats.sum,
        distribution,
        distribution_truncated: false,
        other_selections_n: 0,
        histogram: histogram_buckets,
    };
    SummaryData {
        summary,
        numeric_values,
    }
}

enum TrendOutcome {
    Ready(Vec<DashboardBucket>),
    Empty,
    TooLarge,
}

fn build_trend(rows: &[RowData], timezone: &str) -> TrendOutcome {
    if rows.is_empty() {
        return TrendOutcome::Empty;
    }
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut min_date: Option<civil::Date> = None;
    let mut max_date: Option<civil::Date> = None;
    let mut usable = 0i64;
    for row in rows {
        let Ok(local) = row.created_at.in_tz(timezone) else {
            continue;
        };
        let date = local.date();
        let key = date.format("%Y-%m-%d");
        *counts.entry(key).or_insert(0) += 1;
        usable += 1;
        if min_date.is_none_or(|current| date.format("%Y-%m-%d") < current.format("%Y-%m-%d")) {
            min_date = Some(date);
        }
        if max_date.is_none_or(|current| date.format("%Y-%m-%d") > current.format("%Y-%m-%d")) {
            max_date = Some(date);
        }
    }
    if usable == 0 {
        return TrendOutcome::Empty;
    }
    let (Some(min_date), Some(max_date)) = (min_date, max_date) else {
        return TrendOutcome::Empty;
    };
    let max_key = max_date.format("%Y-%m-%d");
    let mut cursor = min_date;
    let mut buckets = Vec::new();
    loop {
        if buckets.len() >= MAX_TREND_BUCKETS {
            return TrendOutcome::TooLarge;
        }
        let key = cursor.format("%Y-%m-%d");
        let count = counts.get(&key).copied().unwrap_or(0);
        let is_last = key == max_key;
        buckets.push(DashboardBucket { date: key, count });
        if is_last {
            break;
        }
        cursor = cursor.plus(1.days());
    }
    TrendOutcome::Ready(buckets)
}

fn evaluate_widget(
    widget: &PresentationWidget,
    fields_by_id: &HashMap<String, FieldDto>,
    rows: &[RowData],
    total: i64,
    timezone: &str,
) -> DashboardWidgetResult {
    if widget.remapped {
        return DashboardWidgetResult {
            id: widget.id.clone(),
            state: "needs_remapping".to_owned(),
            base_n: 0,
            ..DashboardWidgetResult::default()
        };
    }
    let widget_type = widget.widget_type.trim().to_ascii_lowercase();
    let result_id = widget.id.clone();
    let mut result = DashboardWidgetResult {
        id: result_id,
        state: "empty".to_owned(),
        ..DashboardWidgetResult::default()
    };
    match widget_type.as_str() {
        "metric" => {
            let measure = widget.measure.trim().to_ascii_lowercase();
            if measure.is_empty() || measure == "total" {
                result.state = "ready".to_owned();
                result.value = Some(total.to_string());
                result.base_n = total;
                return result;
            }
            let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                return result;
            };
            let data = summarize_field(field, rows);
            result.summary = Some(data.summary.clone());
            match measure.as_str() {
                "answered" => {
                    result.base_n = total;
                    if total > 0 {
                        result.state = "ready".to_owned();
                        result.value = Some(data.summary.answered_n.to_string());
                    }
                }
                "missing" => {
                    result.base_n = total;
                    if total > 0 {
                        result.state = "ready".to_owned();
                        result.value = Some(data.summary.missing_n.to_string());
                    }
                }
                "completion" => {
                    result.base_n = total;
                    if total > 0 {
                        let percent = 100.0 * data.summary.answered_n as f64 / total as f64;
                        result.state = "ready".to_owned();
                        result.value = Some(format!("{percent:.1}"));
                        result.unit = Some("%".to_owned());
                    }
                }
                "sum" => {
                    let count = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
                    result.base_n = count;
                    if count > 0 {
                        result.state = "ready".to_owned();
                        result.value = data.summary.sum.clone();
                    }
                }
                "mean" => {
                    let count = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
                    result.base_n = count;
                    if count > 0 {
                        result.state = "ready".to_owned();
                        result.value = data.summary.mean.clone();
                    }
                }
                "median" => {
                    let count = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
                    result.base_n = count;
                    if count > 0 {
                        result.state = "ready".to_owned();
                        result.value = data.summary.median.clone();
                    }
                }
                "min" => {
                    let count = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
                    result.base_n = count;
                    if count > 0 {
                        result.state = "ready".to_owned();
                        result.value = data.summary.minimum.clone();
                    }
                }
                "max" => {
                    let count = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
                    result.base_n = count;
                    if count > 0 {
                        result.state = "ready".to_owned();
                        result.value = data.summary.maximum.clone();
                    }
                }
                _ => {}
            }
        }
        "category" => {
            let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                return result;
            };
            let data = summarize_field(field, rows);
            result.base_n = data.summary.answered_n;
            if !data.summary.distribution.is_empty() {
                result.state = "ready".to_owned();
            }
            result.summary = Some(data.summary);
        }
        "histogram" => {
            let Some(field) = widget.fields.first().and_then(|id| fields_by_id.get(id)) else {
                return result;
            };
            let data = summarize_field(field, rows);
            result.base_n = i64::try_from(data.numeric_values.len()).unwrap_or(i64::MAX);
            if !data.summary.histogram.is_empty() {
                result.state = "ready".to_owned();
            }
            result.summary = Some(data.summary);
        }
        "trend" => {
            result.base_n = total;
            match build_trend(rows, timezone) {
                TrendOutcome::Ready(buckets) => {
                    result.state = "ready".to_owned();
                    result.time_series = buckets;
                    result.granularity = Some("day".to_owned());
                }
                TrendOutcome::Empty => {}
                TrendOutcome::TooLarge => {
                    result.state = "query_too_large".to_owned();
                }
            }
        }
        "table" => {
            let summaries: Vec<SummaryData> = widget
                .fields
                .iter()
                .filter_map(|id| fields_by_id.get(id))
                .map(|field| summarize_field(field, rows))
                .collect();
            result.summaries = summaries.iter().map(|item| item.summary.clone()).collect();
            result.base_n = total;
            if result.summaries.iter().any(|summary| summary.answered_n > 0) {
                result.state = "ready".to_owned();
            }
        }
        "narrative" => {
            result.base_n = total;
            if total > 0 {
                result.state = "ready".to_owned();
                let mut narratives = vec![DashboardNarrative {
                    template: "total_responses".to_owned(),
                    text: format!("{total} respons dalam cakupan ini."),
                    field: None,
                    base_n: total,
                }];
                for field_id in &widget.fields {
                    if narratives.len() >= 3 {
                        break;
                    }
                    let Some(field) = fields_by_id.get(field_id) else {
                        continue;
                    };
                    let data = summarize_field(field, rows);
                    if data.summary.answered_n == 0 {
                        continue;
                    }
                    if let Some(mean) = data.summary.mean.as_deref() {
                        narratives.push(DashboardNarrative {
                            template: "field_mean".to_owned(),
                            text: format!(
                                "Rata-rata {}: {} ({} jawaban).",
                                data.summary.label, mean, data.summary.answered_n
                            ),
                            field: Some(field.id.clone()),
                            base_n: data.summary.answered_n,
                        });
                    } else if let Some(top) = data.summary.distribution.first() {
                        narratives.push(DashboardNarrative {
                            template: "field_top_option".to_owned(),
                            text: format!(
                                "{} terbanyak: {} ({} jawaban).",
                                data.summary.label, top.label, top.count
                            ),
                            field: Some(field.id.clone()),
                            base_n: data.summary.answered_n,
                        });
                    }
                }
                result.narratives = narratives;
            }
        }
        _ => {}
    }
    result
}

fn field_operators(field_type: &str) -> Vec<String> {
    let mut operators = vec!["empty", "not_empty", "not_applicable", "not_present", "invalid"];
    match field_type {
        "choice" | "dropdown" => operators.extend(["in", "none"]),
        "checkboxes" => operators.extend(["in", "none", "any", "all"]),
        "lookup" => operators.extend(["in", "eq"]),
        "number" | "rating" | "date" => operators.extend(["eq", "gte", "lte", "between"]),
        "file" => operators.extend(["has_file", "no_file"]),
        "terms" => operators.push("eq"),
        _ => operators.extend(["eq", "contains", "starts_with"]),
    }
    operators.into_iter().map(str::to_owned).collect()
}

fn build_columns(page: &PageContext) -> Vec<DashboardColumn> {
    page.fields
        .iter()
        .filter(|field| is_analyzable_field(field))
        .map(|field| {
            let field_type = field.field_type.trim().to_ascii_lowercase();
            let searchable = !matches!(field_type.as_str(), "file" | "terms");
            let sortable = !matches!(field_type.as_str(), "file" | "checkboxes");
            DashboardColumn {
                key: field.id.clone(),
                field_id: field.id.clone(),
                label: field.label.clone(),
                field_type: field.field_type.clone(),
                versions: if page.version > 0 {
                    vec![page.version]
                } else {
                    Vec::new()
                },
                sensitive: false,
                searchable,
                sortable,
                operators: field_operators(&field_type),
                filter_mode: "none".to_owned(),
                source: "page".to_owned(),
            }
        })
        .collect()
}

fn compute_revision(asset_id: Uuid, dashboard: &PresentationDashboard, total: i64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dashboard-query-v1:");
    hasher.update(asset_id.to_string().as_bytes());
    hasher.update(b":");
    hasher.update(dashboard.id.as_bytes());
    hasher.update(b":");
    hasher.update(total.to_string().as_bytes());
    let mut widgets: Vec<&PresentationWidget> = dashboard.widgets.iter().collect();
    widgets.sort_by(|a, b| a.id.cmp(&b.id));
    for widget in widgets {
        hasher.update(b"|");
        hasher.update(widget.id.as_bytes());
        hasher.update(b":");
        hasher.update(widget.widget_type.as_bytes());
        hasher.update(b":");
        hasher.update(widget.measure.as_bytes());
        for field in &widget.fields {
            hasher.update(b",");
            hasher.update(field.as_bytes());
        }
    }
    let digest = hex::encode(hasher.finalize());
    format!("dashboard-v1:{}", &digest[..32])
}

pub async fn query_dashboard(auth: &AuthUser, asset_id: Uuid, input: Value) -> Result<DashboardAggregateDto, AppError> {
    response_presentation::authorize(auth, asset_id).await?;
    let request = parse_request(input)?;
    let dashboard = resolve_dashboard(auth, asset_id, &request).await?;
    let page = load_page_context(auth, asset_id).await?;
    validate_widget_bindings(&dashboard, &page.fields_by_id)?;

    let timezone = validate_timezone_choice(
        request
            .query
            .timezone
            .as_deref()
            .or_else(|| (!dashboard.timezone.trim().is_empty()).then_some(dashboard.timezone.as_str()))
            .unwrap_or("UTC"),
    )?;
    let configured_time_field = request
        .query
        .time_field
        .as_deref()
        .unwrap_or(dashboard.time_field.as_str());
    validate_time_field(configured_time_field)?;

    let mut range_start: Option<Timestamp> = None;
    let mut range_end: Option<Timestamp> = None;
    if let Some(date) = request.query.date.as_ref() {
        if let Some(field) = date.field.as_deref() {
            validate_time_field(field)?;
        }
        let date_timezone = match date.timezone.as_deref() {
            Some(value) => validate_timezone_choice(value)?,
            None => timezone.clone(),
        };
        let from = match date.from.as_deref() {
            Some(value) => Some(value.parse::<civil::Date>().map_err(|_| invalid())?),
            None => None,
        };
        let to = match date.to.as_deref() {
            Some(value) => Some(value.parse::<civil::Date>().map_err(|_| invalid())?),
            None => None,
        };
        if let (Some(from), Some(to)) = (from, to)
            && from.format("%Y-%m-%d") > to.format("%Y-%m-%d")
        {
            return Err(invalid());
        }
        if let Some(from) = from {
            range_start = Some(local_midnight(from, &date_timezone)?);
        }
        if let Some(to) = to {
            range_end = Some(local_midnight(to.plus(1.days()), &date_timezone)?);
        }
    }

    let workspace_id = auth.workspace_id;
    let submission_rows: Vec<SubmissionRow> = match (range_start, range_end) {
        (Some(start), Some(end)) => db::query!(
            "SELECT answers::text AS answers, created_at FROM submissions
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND is_sample = false
                   AND created_at >= {start} AND created_at < {end}
                 ORDER BY created_at ASC, id ASC"
        )
        .select_as::<SubmissionRow>()
        .await
        .map_err(unavailable)?,
        (Some(start), None) => db::query!(
            "SELECT answers::text AS answers, created_at FROM submissions
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND is_sample = false
                   AND created_at >= {start}
                 ORDER BY created_at ASC, id ASC"
        )
        .select_as::<SubmissionRow>()
        .await
        .map_err(unavailable)?,
        (None, Some(end)) => db::query!(
            "SELECT answers::text AS answers, created_at FROM submissions
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND is_sample = false
                   AND created_at < {end}
                 ORDER BY created_at ASC, id ASC"
        )
        .select_as::<SubmissionRow>()
        .await
        .map_err(unavailable)?,
        (None, None) => db::query!(
            "SELECT answers::text AS answers, created_at FROM submissions
                 WHERE workspace_id = {workspace_id} AND asset_id = {asset_id} AND is_sample = false
                 ORDER BY created_at ASC, id ASC"
        )
        .select_as::<SubmissionRow>()
        .await
        .map_err(unavailable)?,
    };

    let mut rows = Vec::with_capacity(submission_rows.len());
    for row in submission_rows {
        let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers).map_err(unavailable)?;
        rows.push(RowData {
            answers,
            created_at: row.created_at,
        });
    }
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let widgets = dashboard
        .widgets
        .iter()
        .map(|widget| evaluate_widget(widget, &page.fields_by_id, &rows, total, &timezone))
        .collect();
    let columns = build_columns(&page);
    let title = page.title.clone();
    let available_versions = page.available_versions.clone();

    Ok(DashboardAggregateDto {
        asset_id,
        title,
        data_as_of: laravel::now().timestamp(),
        report_revision: compute_revision(asset_id, &dashboard, total),
        completeness: "complete".to_owned(),
        timezone,
        total,
        search_active: false,
        available_versions,
        columns,
        facets: Vec::new(),
        has_approval_versions: page.has_approval_versions,
        can_save_presentation: true,
        widgets,
        warnings: Vec::new(),
    })
}
