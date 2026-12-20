use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::tz::TimeZone;
use laravel::time::{Dates, Timestamp, ToSpan, civil};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_APPROVE, PERM_RESPONSES, PERM_SENSITIVE};
use crate::dto::pages::{FieldDto, SubmissionAnswerDto};
use crate::dto::response_query::{
    QueryBucketDto, QueryCellDto, QueryColumnDto, QueryComparisonEffectDto, QueryComparisonInput,
    QueryComparisonOptionEffectDto, QueryComparisonResultDto, QueryFacetDto, QueryFieldSummaryDto, QueryNarrativeDto,
    QueryOptionDto, QueryResolvedDateRangeDto, QueryRowDto, ResponseQueryRequest, ResponseQueryResultDto,
};
use crate::services::pages::{self, StoredPageSettings};
use crate::services::workspace_settings;
use crate::support::AppError;

const POLICY_VERSION: &str = "response-query-v1";
const CONTENT_FIELD_TYPES: &[&str] = &["heading", "markdown", "break"];
const STATE_OPERATORS: &[&str] = &[
    "empty",
    "not_empty",
    "not_applicable",
    "not_present",
    "invalid",
    "has_file",
    "no_file",
];
const ONE_VALUE_OPERATORS: &[&str] = &["eq", "gte", "lte", "contains", "starts_with"];
const TWO_VALUE_OPERATORS: &[&str] = &["between", "bucket", "bucket_closed"];
const SET_OPERATORS: &[&str] = &["in", "none", "any", "all"];
const MAX_RECORDS: usize = 250_000;
const MAX_COLUMNS: usize = 500;
const MAX_CELL_BUDGET: usize = 500_000;
const MAX_ANSWERS_BYTES: usize = 64 * 1024 * 1024;
const MAX_FIELD_SUMMARY_DISTRIBUTION: usize = 12;
pub const MAX_QUERY_BODY_BYTES: usize = 64 * 1024;

fn invalid() -> AppError {
    AppError::InvalidQuery
}

fn unavailable(error: impl std::fmt::Display) -> AppError {
    tracing::warn!(%error, "response query is unavailable");
    AppError::ResponseQueryUnavailable
}

fn too_large() -> AppError {
    AppError::QueryTooLarge
}

fn clean_text(value: &str, max_bytes: usize) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.len() > max_bytes || trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_owned())
}

fn has_control(value: &str) -> bool {
    value.chars().any(char::is_control)
}

#[derive(Debug, Clone)]
struct OptionDef {
    value: String,
    label: String,
    value_lower: String,
    label_lower: String,
}

impl OptionDef {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        let value = value.into();
        let label = label.into();
        let value_lower = value.trim().to_lowercase();
        let label_lower = label.trim().to_lowercase();
        Self {
            value: value.trim().to_owned(),
            label: label.trim().to_owned(),
            value_lower,
            label_lower,
        }
    }
}

fn option_defs(field: &FieldDto) -> Vec<OptionDef> {
    let mut seen = HashSet::new();
    let mut defs = Vec::new();
    for option in &field.options {
        let value = option.id.trim();
        let label = option.label.trim();
        if value.is_empty() && label.is_empty() {
            continue;
        }
        let value = if value.is_empty() { label } else { value };
        let label = if label.is_empty() { value } else { label };
        let def = OptionDef::new(value, label);
        if seen.insert(def.value_lower.clone()) {
            defs.push(def);
        }
    }
    defs
}

fn option_match(defs: &[OptionDef], raw: &str) -> Option<OptionDef> {
    let needle = raw.trim().to_lowercase();
    defs.iter()
        .find(|def| def.value_lower == needle || def.label_lower == needle)
        .cloned()
}

#[derive(Debug, Clone)]
struct VersionSchema {
    fields_by_id: HashMap<String, FieldDto>,
    field_order: Vec<String>,
    html_ids: HashSet<String>,
    approval: Option<bool>,
}

fn parse_version_schema(fields_snapshot: &str, settings_snapshot: &str) -> Result<VersionSchema, AppError> {
    let mut fields: Vec<FieldDto> = serde_json::from_str(fields_snapshot).map_err(unavailable)?;
    let mut approval = None;
    let mut html_ids = HashSet::new();
    if let Ok(settings) = serde_json::from_str::<StoredPageSettings>(settings_snapshot) {
        approval = Some(settings.approval);
        for field in pages::html_fields_as_page_fields(&settings.html_fields) {
            if !fields.iter().any(|existing| existing.id == field.id) {
                html_ids.insert(field.id.clone());
                fields.push(field);
            }
        }
    } else if let Ok(value) = serde_json::from_str::<Value>(settings_snapshot) {
        approval = value.get("approval").and_then(Value::as_bool);
    }
    let field_order = fields.iter().map(|field| field.id.clone()).collect();
    let fields_by_id = fields
        .into_iter()
        .map(|field| (field.id.clone(), field))
        .collect::<HashMap<_, _>>();
    Ok(VersionSchema {
        fields_by_id,
        field_order,
        html_ids,
        approval,
    })
}

struct DraftSchema {
    fields: Vec<FieldDto>,
}

fn parse_draft_schema(fields_text: &str, settings_text: &str) -> Result<DraftSchema, AppError> {
    let mut fields: Vec<FieldDto> = serde_json::from_str(fields_text).map_err(unavailable)?;
    if let Ok(settings) = serde_json::from_str::<StoredPageSettings>(settings_text) {
        for field in pages::html_fields_as_page_fields(&settings.html_fields) {
            if !fields.iter().any(|existing| existing.id == field.id) {
                fields.push(field);
            }
        }
    }
    Ok(DraftSchema { fields })
}

fn field_operators(field_type: &str) -> Vec<String> {
    let mut operators = vec!["empty", "not_empty", "not_applicable", "not_present", "invalid"];
    match field_type {
        "choice" | "dropdown" => operators.extend(["in", "none"]),
        "checkboxes" => operators.extend(["in", "none", "any", "all"]),
        "lookup" => operators.extend(["in", "eq"]),
        "number" | "rating" => operators.extend(["eq", "gte", "lte", "between", "bucket", "bucket_closed"]),
        "date" => operators.extend(["eq", "gte", "lte", "between"]),
        "file" => operators.extend(["has_file", "no_file"]),
        "terms" => operators.push("eq"),
        _ => operators.extend(["eq", "contains", "starts_with"]),
    }
    operators.into_iter().map(str::to_owned).collect()
}

fn is_numeric_type(field_type: &str) -> bool {
    matches!(field_type, "number" | "rating")
}

fn is_option_type(field_type: &str) -> bool {
    matches!(field_type, "choice" | "dropdown" | "checkboxes" | "lookup")
}

#[derive(Debug, Clone)]
struct ColumnDef {
    dto: QueryColumnDto,
    numeric: bool,
    option_type: bool,
    options: Vec<OptionDef>,
}

fn build_columns(versions: &BTreeMap<i32, VersionSchema>, draft: &DraftSchema, can_sensitive: bool) -> Vec<ColumnDef> {
    let mut ids: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for schema in versions.values().rev() {
        for field_id in &schema.field_order {
            if seen.insert(field_id.clone()) {
                ids.push(field_id.clone());
            }
        }
    }
    for field in &draft.fields {
        if seen.insert(field.id.clone()) {
            ids.push(field.id.clone());
        }
    }

    let mut pin_ids = HashSet::new();
    let mut sensitive_ids = HashSet::new();
    let mut html_ids = HashSet::new();
    for schema in versions.values() {
        for (id, field) in &schema.fields_by_id {
            if field.field_type.trim().eq_ignore_ascii_case("pin") {
                pin_ids.insert(id.clone());
            }
            if field.sensitive {
                sensitive_ids.insert(id.clone());
            }
            if schema.html_ids.contains(id) {
                html_ids.insert(id.clone());
            }
        }
    }
    for field in &draft.fields {
        if field.field_type.trim().eq_ignore_ascii_case("pin") {
            pin_ids.insert(field.id.clone());
        }
        if field.sensitive {
            sensitive_ids.insert(field.id.clone());
        }
    }

    let mut columns = Vec::new();
    for field_id in ids {
        if pin_ids.contains(&field_id) {
            continue;
        }
        let mut latest: Option<&FieldDto> = None;
        let mut field_versions = Vec::new();
        for (version, schema) in versions.iter().rev() {
            if let Some(field) = schema.fields_by_id.get(&field_id) {
                field_versions.push(*version);
                if latest.is_none() {
                    latest = Some(field);
                }
            }
        }
        if latest.is_none() {
            latest = draft.fields.iter().find(|field| field.id == field_id);
        }
        let Some(field) = latest else {
            continue;
        };
        let field_type = field.field_type.trim().to_ascii_lowercase();
        if CONTENT_FIELD_TYPES.contains(&field_type.as_str()) {
            continue;
        }
        let sensitive = sensitive_ids.contains(&field_id);
        if sensitive && !can_sensitive {
            continue;
        }
        let options = option_defs(field);
        let option_type = is_option_type(&field_type);
        let filter_mode = if option_type && !options.is_empty() {
            if options.len() < 20 { "checkbox" } else { "search" }
        } else {
            "none"
        };
        let searchable = !matches!(field_type.as_str(), "file" | "terms");
        let sortable = !matches!(field_type.as_str(), "file" | "checkboxes");
        let source = if html_ids.contains(&field_id) { "html" } else { "page" };
        columns.push(ColumnDef {
            dto: QueryColumnDto {
                key: field_id.clone(),
                field_id: field_id.clone(),
                label: field.label.trim().to_owned(),
                field_type: field_type.clone(),
                versions: field_versions,
                sensitive,
                searchable,
                sortable,
                operators: field_operators(&field_type),
                filter_mode: filter_mode.to_owned(),
                source: source.to_owned(),
                options: Vec::new(),
            },
            numeric: is_numeric_type(&field_type),
            option_type,
            options,
        });
    }
    columns
}

#[derive(Debug, Clone, Default)]
struct CellOption {
    value: String,
    label: String,
}

#[derive(Debug, Clone, Default)]
struct CellValue {
    state: String,
    dto: QueryCellDto,
    number: Option<f64>,
    bool_value: Option<bool>,
    set_values: Vec<String>,
    options: Vec<CellOption>,
    compare_texts: Vec<String>,
    search_blob: String,
    date_text: Option<String>,
}

impl CellValue {
    fn new(state: &str, value: Option<Value>, display: Option<String>) -> Self {
        Self {
            state: state.to_owned(),
            dto: QueryCellDto {
                state: state.to_owned(),
                value,
                display,
            },
            ..Self::default()
        }
    }

    fn missing() -> Self {
        Self::new("missing", None, None)
    }

    fn not_present() -> Self {
        Self::new("not_present", None, None)
    }

    fn invalid() -> Self {
        Self::new("invalid", None, None)
    }

    fn restricted() -> Self {
        Self::new("restricted", None, None)
    }

    fn unknown_timezone(display: String) -> Self {
        let lower = display.to_lowercase();
        Self {
            state: "unknown_timezone".to_owned(),
            dto: QueryCellDto {
                state: "unknown_timezone".to_owned(),
                value: Some(Value::String(display.clone())),
                display: Some(display),
            },
            compare_texts: vec![lower.clone()],
            search_blob: lower,
            ..Self::default()
        }
    }
}

fn value_is_missing(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn parse_number_value(value: &Value) -> Option<f64> {
    let number = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

fn parse_terms_value(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => match number.as_i64() {
            Some(1) => Some(true),
            Some(0) => Some(false),
            _ => None,
        },
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => Some(true),
            "false" | "0" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn parse_calendar_date(raw: &str) -> Option<civil::Date> {
    let trimmed = raw.trim();
    if trimmed.len() != 10 {
        return None;
    }
    let date = trimmed.parse::<civil::Date>().ok()?;
    (date.format("%Y-%m-%d") == trimmed).then_some(date)
}

fn parse_rfc3339_with_offset(raw: &str) -> Option<Timestamp> {
    let trimmed = raw.trim();
    let (_, time_part) = trimmed.split_once('T')?;
    if !(time_part.ends_with('Z') || time_part.contains('+') || time_part.contains('-')) || !time_part.contains(':') {
        return None;
    }
    trimmed.parse::<Timestamp>().ok()
}

fn parse_local_datetime(raw: &str) -> bool {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 16 || bytes[4] != b'-' || bytes[7] != b'-' || !matches!(bytes[10], b'T' | b' ') {
        return false;
    }
    if bytes[13] != b':' {
        return false;
    }
    parse_calendar_date(&trimmed[..10]).is_some()
        && !trimmed.ends_with('Z')
        && !trimmed[10..].contains('+')
        && !trimmed[10..].contains('-')
}

fn format_number(value: f64, precision: usize) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let factor = 10_f64.powi(i32::try_from(precision).unwrap_or(2));
    let rounded = (value * factor).round() / factor;
    if rounded.fract().abs() < f64::EPSILON {
        format!("{rounded:.0}")
    } else {
        let text = format!("{rounded:.precision$}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn evaluate_cell(field: &FieldDto, answer: Option<&SubmissionAnswerDto>, can_sensitive: bool) -> CellValue {
    let field_type = field.field_type.trim().to_ascii_lowercase();
    if field_type == "pin" {
        return CellValue::restricted();
    }
    let Some(answer) = answer else {
        return CellValue::missing();
    };
    if answer.pin_protected || (answer.sensitive && !can_sensitive) || (field.sensitive && !can_sensitive) {
        return CellValue::restricted();
    }
    let raw = &answer.value;
    if value_is_missing(raw) {
        return CellValue::missing();
    }
    match field_type.as_str() {
        "number" | "rating" => {
            let Some(number) = parse_number_value(raw) else {
                return CellValue::invalid();
            };
            if field_type == "rating"
                && (!number.is_finite() || number.fract() != 0.0 || !(1.0..=5.0).contains(&number))
            {
                return CellValue::invalid();
            }
            let display = match raw {
                Value::String(text) => text.trim().to_owned(),
                other => other.to_string(),
            };
            let lower = display.to_lowercase();
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(raw.clone()),
                    display: Some(display.clone()),
                },
                number: Some(number),
                compare_texts: vec![lower.clone()],
                search_blob: lower,
                ..CellValue::default()
            }
        }
        "terms" => {
            let Some(flag) = parse_terms_value(raw) else {
                return CellValue::invalid();
            };
            if field.required && !flag {
                return CellValue::invalid();
            }
            let display = if flag { "Ya" } else { "Tidak" }.to_owned();
            let mut compare = vec![display.to_lowercase()];
            compare.push(if flag { "true".to_owned() } else { "false".to_owned() });
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(Value::Bool(flag)),
                    display: Some(display),
                },
                bool_value: Some(flag),
                compare_texts: compare,
                ..CellValue::default()
            }
        }
        "choice" | "dropdown" => {
            let Some(text) = raw.as_str() else {
                return CellValue::invalid();
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return CellValue::missing();
            }
            let defs = option_defs(field);
            let canonical = if defs.is_empty() {
                OptionDef::new(trimmed, trimmed)
            } else {
                match option_match(&defs, trimmed) {
                    Some(def) => def,
                    None => return CellValue::invalid(),
                }
            };
            let mut compare = vec![
                canonical.label_lower.clone(),
                canonical.value_lower.clone(),
                trimmed.to_lowercase(),
            ];
            compare.sort();
            compare.dedup();
            let mut search = canonical.label_lower.clone();
            search.push(' ');
            search.push_str(&canonical.value_lower);
            search.push(' ');
            search.push_str(&trimmed.to_lowercase());
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(Value::String(canonical.value.clone())),
                    display: Some(canonical.label.clone()),
                },
                set_values: vec![canonical.label_lower.clone()],
                options: vec![CellOption {
                    value: canonical.value.clone(),
                    label: canonical.label.clone(),
                }],
                compare_texts: compare,
                search_blob: search,
                ..CellValue::default()
            }
        }
        "checkboxes" => {
            let Some(items) = raw.as_array() else {
                return CellValue::invalid();
            };
            let defs = option_defs(field);
            let mut seen = HashSet::new();
            let mut options = Vec::new();
            let mut set_values = Vec::new();
            let mut compare = Vec::new();
            let mut search = Vec::new();
            for item in items {
                let Some(text) = item.as_str() else {
                    return CellValue::invalid();
                };
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let canonical = if defs.is_empty() {
                    OptionDef::new(trimmed, trimmed)
                } else {
                    match option_match(&defs, trimmed) {
                        Some(def) => def,
                        None => return CellValue::invalid(),
                    }
                };
                if !seen.insert(canonical.value_lower.clone()) {
                    continue;
                }
                compare.push(canonical.label_lower.clone());
                compare.push(canonical.value_lower.clone());
                search.push(canonical.label_lower.clone());
                set_values.push(canonical.label_lower.clone());
                options.push(CellOption {
                    value: canonical.value.clone(),
                    label: canonical.label.clone(),
                });
            }
            if options.is_empty() {
                return CellValue::missing();
            }
            compare.sort();
            compare.dedup();
            let display = options
                .iter()
                .map(|option| option.label.clone())
                .collect::<Vec<_>>()
                .join(", ");
            let values = options
                .iter()
                .map(|option| Value::String(option.value.clone()))
                .collect::<Vec<_>>();
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(Value::Array(values)),
                    display: Some(display),
                },
                set_values,
                options,
                compare_texts: compare,
                search_blob: search.join(" "),
                ..CellValue::default()
            }
        }
        "date" => {
            let Some(text) = raw.as_str() else {
                return CellValue::invalid();
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return CellValue::missing();
            }
            if let Some(date) = parse_calendar_date(trimmed) {
                let key = date.format("%Y-%m-%d");
                CellValue {
                    state: "answered".to_owned(),
                    dto: QueryCellDto {
                        state: "answered".to_owned(),
                        value: Some(Value::String(key.clone())),
                        display: Some(key.clone()),
                    },
                    compare_texts: vec![key.clone(), trimmed.to_lowercase()],
                    search_blob: key.clone(),
                    date_text: Some(key),
                    ..CellValue::default()
                }
            } else if let Some(timestamp) = parse_rfc3339_with_offset(trimmed) {
                let date = timestamp
                    .in_tz("UTC")
                    .map(|zoned| zoned.date().format("%Y-%m-%d"))
                    .unwrap_or_else(|_| trimmed[..10.min(trimmed.len())].to_owned());
                let lower = trimmed.to_lowercase();
                CellValue {
                    state: "answered".to_owned(),
                    dto: QueryCellDto {
                        state: "answered".to_owned(),
                        value: Some(Value::String(trimmed.to_owned())),
                        display: Some(trimmed.to_owned()),
                    },
                    compare_texts: vec![lower.clone(), date.clone()],
                    search_blob: lower,
                    date_text: Some(date),
                    ..CellValue::default()
                }
            } else if parse_local_datetime(trimmed) {
                CellValue::unknown_timezone(trimmed.to_owned())
            } else {
                CellValue::invalid()
            }
        }
        "file" => {
            let Some(text) = raw.as_str() else {
                return CellValue::invalid();
            };
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return CellValue::missing();
            }
            if Uuid::parse_str(trimmed).is_err() {
                return CellValue::invalid();
            }
            let lower = trimmed.to_lowercase();
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(Value::String(trimmed.to_owned())),
                    display: Some(trimmed.to_owned()),
                },
                compare_texts: vec![lower.clone()],
                search_blob: lower,
                ..CellValue::default()
            }
        }
        _ => {
            let Some(text) = raw.as_str() else {
                return CellValue::invalid();
            };
            let display = text.trim().to_owned();
            if display.is_empty() {
                return CellValue::missing();
            }
            let lower = display.to_lowercase();
            let defs = option_defs(field);
            if let Some(def) = option_match(&defs, &display) {
                return CellValue {
                    state: "answered".to_owned(),
                    dto: QueryCellDto {
                        state: "answered".to_owned(),
                        value: Some(Value::String(def.value.clone())),
                        display: Some(def.label.clone()),
                    },
                    set_values: vec![def.label_lower.clone()],
                    options: vec![CellOption {
                        value: def.value.clone(),
                        label: def.label.clone(),
                    }],
                    compare_texts: vec![def.label_lower.clone(), def.value_lower.clone(), lower.clone()],
                    search_blob: format!("{} {} {}", def.label_lower, def.value_lower, lower),
                    ..CellValue::default()
                };
            }
            CellValue {
                state: "answered".to_owned(),
                dto: QueryCellDto {
                    state: "answered".to_owned(),
                    value: Some(Value::String(display.clone())),
                    display: Some(display),
                },
                compare_texts: vec![lower.clone()],
                search_blob: lower,
                ..CellValue::default()
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct PreparedSearch {
    active: bool,
    field: Option<String>,
    needle: String,
}

#[derive(Debug, Clone)]
enum DateField {
    Submitted,
    Column(String),
}

#[derive(Debug, Clone)]
struct PreparedDate {
    field: DateField,
    from: Option<String>,
    to: Option<String>,
    start: Option<Timestamp>,
    end: Option<Timestamp>,
}

#[derive(Debug, Clone)]
struct PreparedFilter {
    field: String,
    operator: String,
    values: Vec<String>,
    numbers: Vec<f64>,
    bools: Vec<bool>,
    dates: Vec<String>,
    set_values: Vec<String>,
}

#[derive(Debug, Clone)]
enum SortKey {
    Submitted,
    Receipt,
    Column(String),
}

#[derive(Debug, Clone)]
struct PreparedSort {
    key: SortKey,
    desc: bool,
}

#[derive(Debug, Clone)]
struct PreparedComparison {
    from: Option<String>,
    to: Option<String>,
    start: Option<Timestamp>,
    end: Option<Timestamp>,
    versions: Option<HashSet<i32>>,
    versions_output: Vec<i32>,
}

#[derive(Debug, Clone)]
struct PreparedQuery {
    page: i64,
    limit: i64,
    timezone: String,
    search: PreparedSearch,
    date: PreparedDate,
    filters: Vec<PreparedFilter>,
    sorts: Vec<PreparedSort>,
    selected_versions: Option<HashSet<i32>>,
    option_field: Option<String>,
    option_search: Option<String>,
    option_offset: i64,
    review_status: Option<String>,
    review_category: Option<String>,
    review_queue: Option<String>,
    assigned_to: Option<String>,
    actor_email: Option<String>,
    comparison: Option<PreparedComparison>,
}

fn validate_timezone(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("UTC".to_owned());
    }
    if trimmed.len() > 100
        || has_control(trimmed)
        || trimmed.chars().any(char::is_whitespace)
        || trimmed.eq_ignore_ascii_case("local")
        || TimeZone::get(trimmed).is_err()
    {
        return Err(invalid());
    }
    Ok(trimmed.to_owned())
}

fn validate_time_field(raw: &str, columns: &[ColumnDef]) -> Result<DateField, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("submitted") || trimmed.eq_ignore_ascii_case("created_at") {
        return Ok(DateField::Submitted);
    }
    let Some(column) = columns.iter().find(|column| column.dto.field_id == trimmed) else {
        return Err(invalid());
    };
    if column.dto.field_type != "date" {
        return Err(invalid());
    }
    Ok(DateField::Column(column.dto.field_id.clone()))
}

fn local_midnight(date: civil::Date, timezone: &str) -> Result<Timestamp, AppError> {
    date.at(0, 0, 0, 0)
        .in_tz(timezone)
        .map(|zoned| zoned.timestamp())
        .map_err(unavailable)
}

fn valid_decimal(raw: &str) -> bool {
    let text = raw.trim();
    if text.is_empty() || text.len() > 100 {
        return false;
    }
    let mut chars = text.chars().peekable();
    if matches!(chars.peek(), Some('+') | Some('-')) {
        chars.next();
    }
    let mut digits = 0usize;
    let mut dot = false;
    let mut exponent: Option<String> = None;
    while let Some(ch) = chars.next() {
        if ch == 'e' || ch == 'E' {
            exponent = Some(chars.collect());
            break;
        }
        if ch == '.' {
            if dot {
                return false;
            }
            dot = true;
            continue;
        }
        if ch.is_ascii_digit() {
            digits += 1;
            continue;
        }
        return false;
    }
    if digits == 0 {
        return false;
    }
    if let Some(exp) = exponent {
        if exp.is_empty() || exp.len() > 4 {
            return false;
        }
        let exp_chars: Vec<char> = exp.chars().collect();
        let start = usize::from(matches!(exp_chars.first(), Some('+') | Some('-')));
        let digits_part = &exp_chars[start..];
        if digits_part.is_empty() || digits_part.len() > 3 || !digits_part.iter().all(char::is_ascii_digit) {
            return false;
        }
    }
    true
}

fn parse_decimal_filter(raw: &str, allow_fraction: bool) -> Option<f64> {
    let text = raw.trim();
    if allow_fraction && text.contains('/') {
        let mut parts = text.split('/');
        let numerator = parts.next()?;
        let denominator = parts.next()?;
        if parts.next().is_some() || numerator.is_empty() || denominator.is_empty() {
            return None;
        }
        if numerator.len() + 1 + denominator.len() > 200 || numerator.len() > 100 || denominator.len() > 100 {
            return None;
        }
        if !numerator.bytes().all(|b| b.is_ascii_digit() || b == b'+' || b == b'-')
            || !denominator
                .bytes()
                .all(|b| b.is_ascii_digit() || b == b'+' || b == b'-')
        {
            return None;
        }
        let numerator = numerator.parse::<f64>().ok()?;
        let denominator = denominator.parse::<f64>().ok()?;
        if denominator == 0.0 {
            return None;
        }
        let value = numerator / denominator;
        return value.is_finite().then_some(value);
    }
    if !valid_decimal(text) || text.len() > 100 {
        return None;
    }
    let value = text.parse::<f64>().ok()?;
    value.is_finite().then_some(value)
}

fn normalize_filter_option(column: &ColumnDef, raw: &str) -> String {
    if column.option_type
        && let Some(def) = option_match(&column.options, raw)
    {
        return def.label_lower;
    }
    raw.trim().to_lowercase()
}

fn parse_comparison(
    input: QueryComparisonInput,
    main_timezone: &str,
    columns: &[ColumnDef],
    available_versions: &[i32],
) -> Result<PreparedComparison, AppError> {
    let mut versions_set: Option<HashSet<i32>> = None;
    if let Some(versions) = input.versions.as_ref() {
        if versions.len() > 1000 {
            return Err(invalid());
        }
        let mut set = HashSet::new();
        for version in versions {
            if *version <= 0 || !available_versions.contains(version) {
                return Err(invalid());
            }
            set.insert(*version);
        }
        if !set.is_empty() {
            versions_set = Some(set);
        }
    }
    let mut versions_output: Vec<i32> = match versions_set.as_ref() {
        Some(set) => set.iter().copied().collect(),
        None => available_versions.to_vec(),
    };
    versions_output.sort_unstable();
    versions_output.dedup();

    let date = input.date.unwrap_or_default();
    if let Some(field) = date.field.as_deref().map(str::trim).filter(|field| !field.is_empty()) {
        validate_time_field(field, columns)?;
    }
    if let Some(zone) = date.timezone.as_deref().map(str::trim).filter(|zone| !zone.is_empty()) {
        validate_timezone(zone)?;
    }
    let from_date = match date.from.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => Some(parse_calendar_date(raw).ok_or_else(invalid)?),
        None => None,
    };
    let to_date = match date.to.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(raw) => Some(parse_calendar_date(raw).ok_or_else(invalid)?),
        None => None,
    };
    if let (Some(from), Some(to)) = (from_date, to_date)
        && from > to
    {
        return Err(invalid());
    }
    let start = from_date.map(|date| local_midnight(date, main_timezone)).transpose()?;
    let end = to_date
        .map(|date| local_midnight(date.plus(1.days()), main_timezone))
        .transpose()?;
    Ok(PreparedComparison {
        from: from_date.map(|date| date.format("%Y-%m-%d")),
        to: to_date.map(|date| date.format("%Y-%m-%d")),
        start,
        end,
        versions: versions_set,
        versions_output,
    })
}

fn parse_request_query(
    input: Value,
    columns: &[ColumnDef],
    available_versions: &[i32],
    actor_email: Option<String>,
) -> Result<PreparedQuery, AppError> {
    let request: ResponseQueryRequest = serde_json::from_value(input).map_err(|_| invalid())?;

    let page = match request.page.unwrap_or(0) {
        0 => 1,
        value if (0..=1_000_000).contains(&value) => value,
        _ => return Err(invalid()),
    };
    let limit = match request.limit.unwrap_or(0) {
        0 => 20,
        value if (0..=100).contains(&value) => value,
        _ => return Err(invalid()),
    };

    let mut selected_versions: Option<HashSet<i32>> = None;
    if let Some(versions) = request.versions.as_ref() {
        if versions.len() > 1000 {
            return Err(invalid());
        }
        let mut set = HashSet::new();
        for version in versions {
            if *version <= 0 || !available_versions.contains(version) {
                return Err(invalid());
            }
            set.insert(*version);
        }
        if !set.is_empty() {
            selected_versions = Some(set);
        }
    }

    let search_input = request.search.unwrap_or_default();
    let search_text = search_input.text.unwrap_or_default();
    if search_text.chars().count() > 200 || search_text.len() > 800 {
        return Err(invalid());
    }
    let needle = search_text.trim().to_lowercase();
    let mode = search_input.mode.unwrap_or_default().trim().to_lowercase();
    if !mode.is_empty() && mode != "contains" {
        return Err(invalid());
    }
    let search_field = search_input.field.unwrap_or_default().trim().to_owned();
    let field = if search_field.is_empty() {
        None
    } else if search_field.eq_ignore_ascii_case("receipt") {
        Some("receipt".to_owned())
    } else {
        let Some(column) = columns.iter().find(|column| column.dto.field_id == search_field) else {
            return Err(invalid());
        };
        if !column.dto.searchable {
            return Err(invalid());
        }
        Some(column.dto.field_id.clone())
    };
    let search = PreparedSearch {
        active: !needle.is_empty(),
        field,
        needle,
    };

    let time_field_input = request.time_field.unwrap_or_default();
    validate_time_field(&time_field_input, columns)?;
    let date_input = request.date.unwrap_or_default();
    let date_field_raw = date_input
        .field
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(time_field_input);
    let date_field = validate_time_field(&date_field_raw, columns)?;
    let timezone = validate_timezone(date_input.timezone.as_deref().unwrap_or(""))?;
    let from_raw = date_input.from.unwrap_or_default();
    let to_raw = date_input.to.unwrap_or_default();
    let from_trimmed = from_raw.trim();
    let to_trimmed = to_raw.trim();
    let from_date = if from_trimmed.is_empty() {
        None
    } else {
        Some(parse_calendar_date(from_trimmed).ok_or_else(invalid)?)
    };
    let to_date = if to_trimmed.is_empty() {
        None
    } else {
        Some(parse_calendar_date(to_trimmed).ok_or_else(invalid)?)
    };
    if let (Some(from), Some(to)) = (from_date, to_date)
        && from > to
    {
        return Err(invalid());
    }
    let start = from_date.map(|date| local_midnight(date, &timezone)).transpose()?;
    let end = to_date
        .map(|date| local_midnight(date.plus(1.days()), &timezone))
        .transpose()?;
    let date = PreparedDate {
        field: date_field,
        from: from_date.map(|date| date.format("%Y-%m-%d")),
        to: to_date.map(|date| date.format("%Y-%m-%d")),
        start,
        end,
    };

    let raw_filters = request.filters.unwrap_or_default();
    if raw_filters.len() > 10 {
        return Err(invalid());
    }
    let mut filters = Vec::new();
    let mut seen_filters = HashSet::new();
    for raw in raw_filters {
        let field = raw.field.unwrap_or_default().trim().to_owned();
        if field.is_empty() {
            return Err(invalid());
        }
        let Some(column) = columns.iter().find(|column| column.dto.field_id == field) else {
            return Err(invalid());
        };
        let operator = raw.operator.unwrap_or_default().trim().to_lowercase();
        if operator.is_empty() || !column.dto.operators.iter().any(|item| item == &operator) {
            return Err(invalid());
        }
        let values: Vec<String> = raw
            .values
            .unwrap_or_default()
            .into_iter()
            .map(|value| value.trim().to_owned())
            .collect();
        if values.iter().any(|value| value.len() > 2000) {
            return Err(invalid());
        }
        if STATE_OPERATORS.contains(&operator.as_str()) {
            if !values.is_empty() {
                return Err(invalid());
            }
        } else if ONE_VALUE_OPERATORS.contains(&operator.as_str()) {
            if values.len() != 1 || values[0].is_empty() {
                return Err(invalid());
            }
        } else if TWO_VALUE_OPERATORS.contains(&operator.as_str()) {
            if values.len() != 2 || values.iter().any(|value| value.is_empty()) {
                return Err(invalid());
            }
        } else if SET_OPERATORS.contains(&operator.as_str()) {
            if values.is_empty() || values.len() > 50 || values.iter().any(|value| value.is_empty()) {
                return Err(invalid());
            }
        } else {
            return Err(invalid());
        }
        let key = (field.clone(), operator.clone(), values.clone());
        if !seen_filters.insert(key) {
            return Err(invalid());
        }

        let mut prepared = PreparedFilter {
            field: field.clone(),
            operator: operator.clone(),
            values: values.clone(),
            numbers: Vec::new(),
            bools: Vec::new(),
            dates: Vec::new(),
            set_values: Vec::new(),
        };
        if column.numeric {
            if matches!(
                operator.as_str(),
                "in" | "none" | "any" | "all" | "contains" | "starts_with"
            ) {
                return Err(invalid());
            }
            let allow_fraction = matches!(operator.as_str(), "bucket" | "bucket_closed");
            for value in &values {
                let number = parse_decimal_filter(value, allow_fraction).ok_or_else(invalid)?;
                prepared.numbers.push(number);
            }
            if TWO_VALUE_OPERATORS.contains(&operator.as_str()) && prepared.numbers[0] > prepared.numbers[1] {
                return Err(invalid());
            }
        } else if column.dto.field_type == "terms" {
            if operator != "eq" || values.len() != 1 {
                return Err(invalid());
            }
            let lower = values[0].to_lowercase();
            let flag = match lower.as_str() {
                "true" => true,
                "false" => false,
                _ => return Err(invalid()),
            };
            prepared.bools.push(flag);
        } else if column.dto.field_type == "date" {
            if !matches!(operator.as_str(), "eq" | "gte" | "lte" | "between") {
                return Err(invalid());
            }
            for value in &values {
                let date = parse_calendar_date(value).ok_or_else(invalid)?;
                prepared.dates.push(date.format("%Y-%m-%d"));
            }
            if TWO_VALUE_OPERATORS.contains(&operator.as_str()) && prepared.dates[0] > prepared.dates[1] {
                return Err(invalid());
            }
        } else if SET_OPERATORS.contains(&operator.as_str()) {
            if column.dto.field_type == "file" {
                return Err(invalid());
            }
            for value in &values {
                prepared.set_values.push(normalize_filter_option(column, value));
            }
        } else if matches!(operator.as_str(), "eq" | "contains" | "starts_with") {
            prepared.values = values.iter().map(|value| value.to_lowercase()).collect();
        } else {
            return Err(invalid());
        }
        filters.push(prepared);
    }

    let raw_sorts = request.sort.unwrap_or_default();
    if raw_sorts.len() > 3 {
        return Err(invalid());
    }
    let mut sorts = Vec::new();
    let mut seen_sorts = HashSet::new();
    for raw in raw_sorts {
        let field = raw.field.unwrap_or_default().trim().to_owned();
        if field.is_empty() || !seen_sorts.insert(field.clone()) {
            return Err(invalid());
        }
        let direction = raw.direction.unwrap_or_default().trim().to_lowercase();
        if direction != "asc" && direction != "desc" {
            return Err(invalid());
        }
        let key = if field.eq_ignore_ascii_case("submitted") || field.eq_ignore_ascii_case("created_at") {
            SortKey::Submitted
        } else if field.eq_ignore_ascii_case("receipt") {
            SortKey::Receipt
        } else {
            let Some(column) = columns.iter().find(|column| column.dto.field_id == field) else {
                return Err(invalid());
            };
            if !column.dto.sortable {
                return Err(invalid());
            }
            SortKey::Column(column.dto.field_id.clone())
        };
        sorts.push(PreparedSort {
            key,
            desc: direction == "desc",
        });
    }
    if sorts.is_empty() {
        sorts.push(PreparedSort {
            key: SortKey::Submitted,
            desc: true,
        });
    }

    let option_field_raw = request.option_field.unwrap_or_default().trim().to_owned();
    let option_field = if option_field_raw.is_empty() {
        None
    } else {
        let Some(column) = columns.iter().find(|column| column.dto.field_id == option_field_raw) else {
            return Err(invalid());
        };
        if column.dto.filter_mode == "none" {
            return Err(invalid());
        }
        Some(column.dto.field_id.clone())
    };
    let option_search_raw = request.option_search.unwrap_or_default();
    if option_search_raw.chars().count() > 200 || option_search_raw.len() > 800 {
        return Err(invalid());
    }
    let option_search = clean_text(&option_search_raw, 800).map(|value| value.to_lowercase());
    let option_offset = request.option_offset.unwrap_or(0);
    if !(0..=100_000).contains(&option_offset) {
        return Err(invalid());
    }

    if let Some(export_columns) = request.export_columns.as_ref() {
        if export_columns.len() > 500 {
            return Err(invalid());
        }
        let mut seen = HashSet::new();
        for raw in export_columns {
            let key = raw.trim();
            if key.is_empty() || !columns.iter().any(|column| column.dto.key == key) || !seen.insert(key.to_owned()) {
                return Err(invalid());
            }
            if seen.len() > 500 {
                return Err(invalid());
            }
        }
    }

    let review_status = request.review_status.and_then(|value| {
        let lower = value.trim().to_lowercase();
        (!lower.is_empty()).then_some(lower)
    });
    if let Some(status) = review_status.as_deref()
        && !matches!(status, "pending" | "approved" | "rejected" | "not_applicable")
    {
        return Err(invalid());
    }
    let review_category = request.review_category.and_then(|value| {
        let lower = value.trim().to_lowercase();
        (!lower.is_empty()).then_some(lower)
    });
    if let Some(category) = review_category.as_deref()
        && !matches!(category, "pending" | "in_progress" | "approved" | "rejected")
    {
        return Err(invalid());
    }
    let review_queue = request.review_queue.and_then(|value| {
        let lower = value.trim().to_lowercase();
        (!lower.is_empty()).then_some(lower)
    });
    if let Some(queue) = review_queue.as_deref()
        && !matches!(
            queue,
            "needs_review" | "waiting_for_sender" | "reply_received" | "completed" | "my_tasks" | "unassigned"
        )
    {
        return Err(invalid());
    }
    let assigned_to_raw = request.assigned_to.unwrap_or_default();
    let assigned_to_trimmed = assigned_to_raw.trim();
    if assigned_to_trimmed.len() > 100 || has_control(assigned_to_trimmed) {
        return Err(invalid());
    }
    let assigned_to = if assigned_to_trimmed.is_empty() {
        None
    } else if assigned_to_trimmed.eq_ignore_ascii_case("me") {
        Some("me".to_owned())
    } else if assigned_to_trimmed.eq_ignore_ascii_case("unassigned") {
        Some("unassigned".to_owned())
    } else {
        Some(assigned_to_trimmed.to_owned())
    };

    let comparison = match request.comparison {
        Some(input) => Some(parse_comparison(input, &timezone, columns, available_versions)?),
        None => None,
    };

    Ok(PreparedQuery {
        page,
        limit,
        timezone,
        search,
        date,
        filters,
        sorts,
        selected_versions,
        option_field,
        option_search,
        option_offset,
        review_status,
        review_category,
        review_queue,
        assigned_to,
        actor_email,
        comparison,
    })
}

#[derive(Debug, Clone)]
struct SubmissionRaw {
    id: Uuid,
    version: i32,
    status: String,
    review_stage: String,
    review_revision: i64,
    receipt: String,
    answers: BTreeMap<String, SubmissionAnswerDto>,
    created_at: Timestamp,
    assigned_officer_id: Option<String>,
    assigned_officer_name: Option<String>,
    assigned_officer_email: Option<String>,
    is_sample: bool,
}

#[derive(Debug, Clone)]
struct EvaluatedRow {
    raw: SubmissionRaw,
    cells: HashMap<String, CellValue>,
    review_applicable: bool,
    review_policy_unknown: bool,
    review_category: String,
    review_label: String,
}

fn row_is_unassigned(row: &SubmissionRaw) -> bool {
    let blank = |value: &Option<String>| value.as_deref().map(str::trim).is_none_or(str::is_empty);
    blank(&row.assigned_officer_id) && blank(&row.assigned_officer_name) && blank(&row.assigned_officer_email)
}

fn row_assigned_to_me(row: &SubmissionRaw, auth_id: Uuid, actor_email: Option<&str>) -> bool {
    if row
        .assigned_officer_id
        .as_deref()
        .is_some_and(|value| value.eq_ignore_ascii_case(&auth_id.to_string()))
    {
        return true;
    }
    if let (Some(email), Some(assigned_email)) = (actor_email, row.assigned_officer_email.as_deref()) {
        return email.eq_ignore_ascii_case(assigned_email.trim());
    }
    false
}

fn cell_matches_search(cell: &CellValue, needle: &str) -> bool {
    if !matches!(cell.state.as_str(), "answered" | "unknown_timezone") {
        return false;
    }
    cell.search_blob.contains(needle)
}

fn filter_cell_matches(cell: &CellValue, column: &ColumnDef, filter: &PreparedFilter) -> bool {
    let operator = filter.operator.as_str();
    if STATE_OPERATORS.contains(&operator) {
        return match operator {
            "empty" | "no_file" => cell.state == "missing",
            "not_empty" | "has_file" => cell.state == "answered",
            "not_applicable" => cell.state == "not_applicable",
            "not_present" => cell.state == "not_present",
            "invalid" => cell.state == "invalid",
            _ => false,
        };
    }
    if cell.state != "answered" {
        return false;
    }
    if column.numeric {
        let Some(number) = cell.number else {
            return false;
        };
        return match operator {
            "eq" => filter
                .numbers
                .first()
                .is_some_and(|value| (number - value).abs() < 1e-9),
            "gte" => filter.numbers.first().is_some_and(|value| number >= *value),
            "lte" => filter.numbers.first().is_some_and(|value| number <= *value),
            "between" | "bucket_closed" => {
                filter.numbers.len() == 2 && number >= filter.numbers[0] && number <= filter.numbers[1]
            }
            "bucket" => filter.numbers.len() == 2 && number >= filter.numbers[0] && number < filter.numbers[1],
            _ => false,
        };
    }
    if column.dto.field_type == "terms" {
        return operator == "eq" && cell.bool_value == filter.bools.first().copied();
    }
    if column.dto.field_type == "date" {
        let Some(date) = cell.date_text.as_deref() else {
            return false;
        };
        return match operator {
            "eq" => filter.dates.first().is_some_and(|value| date == value),
            "gte" => filter.dates.first().is_some_and(|value| date >= value.as_str()),
            "lte" => filter.dates.first().is_some_and(|value| date <= value.as_str()),
            "between" => {
                filter.dates.len() == 2 && date >= filter.dates[0].as_str() && date <= filter.dates[1].as_str()
            }
            _ => false,
        };
    }
    if column.dto.field_type == "file" {
        return false;
    }
    match operator {
        "in" | "any" => {
            if !cell.set_values.is_empty() {
                filter.set_values.iter().any(|value| cell.set_values.contains(value))
            } else {
                filter
                    .set_values
                    .iter()
                    .any(|value| cell.compare_texts.iter().any(|text| text == value))
            }
        }
        "all" => {
            if filter.set_values.is_empty() {
                return false;
            }
            if !cell.set_values.is_empty() {
                filter.set_values.iter().all(|value| cell.set_values.contains(value))
            } else {
                filter
                    .set_values
                    .iter()
                    .all(|value| cell.compare_texts.iter().any(|text| text == value))
            }
        }
        "none" => {
            if !cell.set_values.is_empty() {
                filter.set_values.iter().all(|value| !cell.set_values.contains(value))
            } else {
                filter
                    .set_values
                    .iter()
                    .all(|value| !cell.compare_texts.iter().any(|text| text == value))
            }
        }
        "eq" => filter.values.first().is_some_and(|needle| {
            if column.option_type && !cell.set_values.is_empty() {
                let normalized = normalize_filter_option(column, needle);
                cell.set_values.contains(&normalized)
            } else {
                cell.compare_texts.iter().any(|text| text == needle)
            }
        }),
        "contains" => filter
            .values
            .first()
            .is_some_and(|needle| cell.compare_texts.iter().any(|text| text.contains(needle))),
        "starts_with" => filter
            .values
            .first()
            .is_some_and(|needle| cell.compare_texts.iter().any(|text| text.starts_with(needle))),
        _ => {
            let _ = column;
            false
        }
    }
}

fn row_matches(
    row: &EvaluatedRow,
    query: &PreparedQuery,
    columns: &[ColumnDef],
    auth_id: Uuid,
    skip_filter_field: Option<&str>,
) -> bool {
    if let Some(selected) = query.selected_versions.as_ref()
        && !selected.contains(&row.raw.version)
    {
        return false;
    }
    if query.search.active {
        let needle = query.search.needle.as_str();
        let matched = match query.search.field.as_deref() {
            None => {
                row.raw.receipt.to_lowercase().contains(needle)
                    || columns.iter().any(|column| {
                        !column.dto.sensitive
                            && column.dto.searchable
                            && row
                                .cells
                                .get(&column.dto.field_id)
                                .is_some_and(|cell| cell_matches_search(cell, needle))
                    })
            }
            Some("receipt") => row.raw.receipt.to_lowercase().contains(needle),
            Some(field_id) => row
                .cells
                .get(field_id)
                .is_some_and(|cell| cell_matches_search(cell, needle)),
        };
        if !matched {
            return false;
        }
    }
    match &query.date.field {
        DateField::Submitted => {
            if let Some(start) = query.date.start
                && row.raw.created_at < start
            {
                return false;
            }
            if let Some(end) = query.date.end
                && row.raw.created_at >= end
            {
                return false;
            }
        }
        DateField::Column(field_id) => {
            let Some(cell) = row.cells.get(field_id) else {
                return false;
            };
            if cell.state != "answered" {
                return false;
            }
            let Some(date) = cell.date_text.as_deref() else {
                return false;
            };
            if let Some(from) = query.date.from.as_deref()
                && date < from
            {
                return false;
            }
            if let Some(to) = query.date.to.as_deref()
                && date > to
            {
                return false;
            }
        }
    }
    for filter in &query.filters {
        if skip_filter_field == Some(filter.field.as_str()) {
            continue;
        }
        let Some(column) = columns.iter().find(|column| column.dto.field_id == filter.field) else {
            return false;
        };
        let Some(cell) = row.cells.get(&filter.field) else {
            return false;
        };
        if !filter_cell_matches(cell, column, filter) {
            return false;
        }
    }
    if let Some(assigned) = query.assigned_to.as_deref() {
        let matched = match assigned {
            "me" => row_assigned_to_me(&row.raw, auth_id, query.actor_email.as_deref()),
            "unassigned" => row_is_unassigned(&row.raw),
            other => row
                .raw
                .assigned_officer_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(other)),
        };
        if !matched {
            return false;
        }
    }
    if let Some(status) = query.review_status.as_deref() {
        let matched = if status == "not_applicable" {
            !row.review_applicable && !row.review_policy_unknown
        } else {
            row.review_applicable && row.raw.status.trim().eq_ignore_ascii_case(status)
        };
        if !matched {
            return false;
        }
    }
    if let Some(category) = query.review_category.as_deref()
        && (!row.review_applicable || row.review_category != category)
    {
        return false;
    }
    if let Some(queue) = query.review_queue.as_deref() {
        if !row.review_applicable {
            return false;
        }
        let stage = row.raw.review_stage.trim().to_lowercase();
        let status = row.raw.status.trim().to_lowercase();
        let unfinished = status == "pending";
        let matched = match queue {
            "needs_review" => unfinished && matches!(stage.as_str(), "received" | "in_review" | "reply_received"),
            "waiting_for_sender" => unfinished && stage == "waiting_for_sender",
            "reply_received" => unfinished && stage == "reply_received",
            "completed" => matches!(row.review_category.as_str(), "approved" | "rejected"),
            "my_tasks" => unfinished && row_assigned_to_me(&row.raw, auth_id, query.actor_email.as_deref()),
            "unassigned" => unfinished && row_is_unassigned(&row.raw),
            _ => false,
        };
        if !matched {
            return false;
        }
    }
    true
}

fn compare_cells(a: &CellValue, b: &CellValue, column: &ColumnDef, desc: bool) -> Ordering {
    let a_answered = a.state == "answered";
    let b_answered = b.state == "answered";
    if a_answered != b_answered {
        return if a_answered { Ordering::Less } else { Ordering::Greater };
    }
    if !a_answered {
        return a.state.cmp(&b.state);
    }
    let base = if column.numeric {
        match (a.number, b.number) {
            (Some(left), Some(right)) => left.partial_cmp(&right).unwrap_or(Ordering::Equal),
            _ => Ordering::Equal,
        }
    } else if column.dto.field_type == "terms" {
        a.bool_value.cmp(&b.bool_value)
    } else {
        let left = a.dto.display.as_deref().unwrap_or_default().to_lowercase();
        let right = b.dto.display.as_deref().unwrap_or_default().to_lowercase();
        left.cmp(&right)
    };
    if desc { base.reverse() } else { base }
}

fn compare_rows(a: &EvaluatedRow, b: &EvaluatedRow, sorts: &[PreparedSort], columns: &[ColumnDef]) -> Ordering {
    for sort in sorts {
        let ordering = match &sort.key {
            SortKey::Submitted => a.raw.created_at.cmp(&b.raw.created_at),
            SortKey::Receipt => a.raw.receipt.to_lowercase().cmp(&b.raw.receipt.to_lowercase()),
            SortKey::Column(field_id) => {
                let Some(column) = columns.iter().find(|column| column.dto.field_id == *field_id) else {
                    continue;
                };
                let empty = CellValue::missing();
                let left = a.cells.get(field_id).unwrap_or(&empty);
                let right = b.cells.get(field_id).unwrap_or(&empty);
                compare_cells(left, right, column, sort.desc)
            }
        };
        let ordering = if matches!(sort.key, SortKey::Submitted | SortKey::Receipt) && sort.desc {
            ordering.reverse()
        } else {
            ordering
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    a.raw.id.to_string().cmp(&b.raw.id.to_string())
}

fn build_column_with_options(column: &ColumnDef, query: &PreparedQuery) -> QueryColumnDto {
    let mut dto = column.dto.clone();
    if column.options.is_empty() {
        return dto;
    }
    let mode = column.dto.filter_mode.as_str();
    let limit = if mode == "checkbox" { 19usize } else { 10usize };
    let offset = if query.option_field.as_deref() == Some(column.dto.field_id.as_str()) {
        usize::try_from(query.option_offset).unwrap_or(0)
    } else {
        0
    };
    let needle = if mode == "search" {
        query.option_search.as_deref()
    } else {
        None
    };
    let mut options: Vec<&OptionDef> = column
        .options
        .iter()
        .filter(|option| {
            needle.is_none_or(|needle| option.label_lower.contains(needle) || option.value_lower.contains(needle))
        })
        .collect();
    options.sort_by(|a, b| a.label_lower.cmp(&b.label_lower).then_with(|| a.value.cmp(&b.value)));
    dto.options = options
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|option| QueryOptionDto {
            value: option.value.clone(),
            label: option.label.clone(),
            count: None,
        })
        .collect();
    dto
}

fn build_facets(
    rows: &[EvaluatedRow],
    columns: &[ColumnDef],
    query: &PreparedQuery,
    auth_id: Uuid,
) -> Vec<QueryFacetDto> {
    let mut facets = Vec::new();
    for column in columns {
        if column.dto.sensitive || column.dto.filter_mode == "none" || column.options.is_empty() {
            continue;
        }
        let mut counts: BTreeMap<String, (OptionDef, i64)> = BTreeMap::new();
        for option in &column.options {
            counts.insert(option.value_lower.clone(), (option.clone(), 0));
        }
        for row in rows {
            if !row_matches(row, query, columns, auth_id, Some(&column.dto.field_id)) {
                continue;
            }
            let Some(cell) = row.cells.get(&column.dto.field_id) else {
                continue;
            };
            if cell.state != "answered" {
                continue;
            }
            for option in &cell.options {
                let key = option.value.to_lowercase();
                let entry = counts
                    .entry(key)
                    .or_insert_with(|| (OptionDef::new(option.value.clone(), option.label.clone()), 0));
                entry.1 = entry.1.saturating_add(1);
            }
        }
        let mode = column.dto.filter_mode.as_str();
        let limit = if mode == "checkbox" { 19usize } else { 10usize };
        let offset = if query.option_field.as_deref() == Some(column.dto.field_id.as_str()) {
            usize::try_from(query.option_offset).unwrap_or(0)
        } else {
            0
        };
        let needle = if mode == "search" {
            query.option_search.as_deref()
        } else {
            None
        };
        let mut options: Vec<(OptionDef, i64)> = counts
            .into_values()
            .filter(|(option, _)| {
                needle.is_none_or(|needle| option.label_lower.contains(needle) || option.value_lower.contains(needle))
            })
            .collect();
        options.sort_by(|(a, _), (b, _)| a.label_lower.cmp(&b.label_lower).then_with(|| a.value.cmp(&b.value)));
        let has_more = options.len() > offset.saturating_add(limit);
        let page = options
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|(option, count)| QueryOptionDto {
                value: option.value,
                label: option.label,
                count: Some(count),
            })
            .collect();
        facets.push(QueryFacetDto {
            field: column.dto.field_id.clone(),
            mode: mode.to_owned(),
            options: page,
            has_more,
            offset: i64::try_from(offset).unwrap_or(0),
        });
    }
    facets
}

fn summarize_field(column: &ColumnDef, rows: &[EvaluatedRow]) -> QueryFieldSummaryDto {
    let total = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    let mut summary = QueryFieldSummaryDto {
        key: column.dto.key.clone(),
        label: column.dto.label.clone(),
        field_type: column.dto.field_type.clone(),
        precision: 2,
        eligible_n: total,
        ..QueryFieldSummaryDto::default()
    };
    let mut numbers = Vec::new();
    let mut distribution_counts: BTreeMap<String, (String, i64)> = BTreeMap::new();
    for row in rows {
        let Some(cell) = row.cells.get(&column.dto.field_id) else {
            summary.missing_n = summary.missing_n.saturating_add(1);
            continue;
        };
        match cell.state.as_str() {
            "answered" => {
                summary.answered_n = summary.answered_n.saturating_add(1);
                if column.numeric
                    && let Some(number) = cell.number
                {
                    numbers.push(number);
                }
                if column.option_type || column.dto.field_type == "terms" {
                    if !cell.options.is_empty() {
                        for option in &cell.options {
                            let key = option.value.to_lowercase();
                            let entry = distribution_counts
                                .entry(key)
                                .or_insert_with(|| (option.label.clone(), 0));
                            entry.1 = entry.1.saturating_add(1);
                        }
                    } else if let Some(display) = cell.dto.display.as_ref() {
                        let key = display.to_lowercase();
                        let entry = distribution_counts.entry(key).or_insert_with(|| (display.clone(), 0));
                        entry.1 = entry.1.saturating_add(1);
                    }
                }
            }
            "missing" => summary.missing_n = summary.missing_n.saturating_add(1),
            "invalid" => summary.invalid_n = summary.invalid_n.saturating_add(1),
            "not_applicable" => summary.not_applicable_n = summary.not_applicable_n.saturating_add(1),
            "not_present" => {
                summary.not_present_n = summary.not_present_n.saturating_add(1);
                summary.eligible_n = summary.eligible_n.saturating_sub(1);
            }
            "unknown_timezone" => summary.unknown_timezone_n = summary.unknown_timezone_n.saturating_add(1),
            "unverified_lookup" => summary.unverified_lookup_n = summary.unverified_lookup_n.saturating_add(1),
            _ => {}
        }
    }
    if !numbers.is_empty() {
        numbers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let count = numbers.len();
        let sum: f64 = numbers.iter().sum();
        let mean = sum / count as f64;
        let median = if count % 2 == 1 {
            numbers[count / 2]
        } else {
            (numbers[count / 2 - 1] + numbers[count / 2]) / 2.0
        };
        summary.mean = Some(format_number(mean, 2));
        summary.median = Some(format_number(median, 2));
        summary.minimum = numbers.first().map(|value| format_number(*value, 2));
        summary.maximum = numbers.last().map(|value| format_number(*value, 2));
        summary.sum = Some(format_number(sum, 2));
    }
    if !distribution_counts.is_empty() {
        let mut entries: Vec<(String, i64)> = distribution_counts.into_values().collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        let total_entries = entries.len();
        let all_sum: i64 = entries.iter().map(|(_, count)| *count).sum();
        let taken: Vec<(String, i64)> = entries.into_iter().take(MAX_FIELD_SUMMARY_DISTRIBUTION).collect();
        let kept_sum: i64 = taken.iter().map(|(_, count)| *count).sum();
        summary.other_selections_n = all_sum.saturating_sub(kept_sum);
        summary.distribution = taken
            .into_iter()
            .map(|(label, count)| QueryOptionDto {
                value: label.clone(),
                label,
                count: Some(count),
            })
            .collect();
        summary.distribution_truncated = total_entries > MAX_FIELD_SUMMARY_DISTRIBUTION;
    }
    summary
}

fn build_time_series(rows: &[EvaluatedRow], timezone: &str) -> Vec<QueryBucketDto> {
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for row in rows {
        let Ok(local) = row.raw.created_at.in_tz(timezone) else {
            continue;
        };
        let key = local.date().format("%Y-%m-%d");
        *counts.entry(key).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|(date, count)| QueryBucketDto { date, count })
        .collect()
}

fn format_hash(hasher: Sha256) -> String {
    hex::encode(hasher.finalize())
}

fn comparison_incompatibility(
    query: &PreparedQuery,
    comparison: &PreparedComparison,
    versions: &BTreeMap<i32, VersionSchema>,
    available_versions: &[i32],
) -> Option<String> {
    let effective: Vec<i32> = match comparison.versions.as_ref() {
        Some(set) => set.iter().copied().collect(),
        None => available_versions.to_vec(),
    };
    if effective.is_empty() {
        return Some("No published versions available for comparison".to_owned());
    }
    for version in effective {
        let Some(schema) = versions.get(&version) else {
            return Some(format!("Comparison version {version} is unavailable"));
        };
        for filter in &query.filters {
            if !schema.fields_by_id.contains_key(&filter.field) {
                return Some(format!(
                    "Filter field '{}' is not present in comparison versions",
                    filter.field
                ));
            }
        }
        if let Some(field) = query.search.field.as_deref()
            && field != "receipt"
            && !schema.fields_by_id.contains_key(field)
        {
            return Some(format!("Search field '{field}' is not present in comparison versions"));
        }
        if let DateField::Column(field) = &query.date.field
            && !schema.fields_by_id.contains_key(field)
        {
            return Some(format!("Date field '{field}' is not present in comparison versions"));
        }
    }
    None
}

fn date_ranges_overlap(
    primary_from: Option<&str>,
    primary_to: Option<&str>,
    comparison_from: Option<&str>,
    comparison_to: Option<&str>,
) -> bool {
    if let (Some(primary_to), Some(comparison_from)) = (primary_to, comparison_from)
        && comparison_from > primary_to
    {
        return false;
    }
    if let (Some(primary_from), Some(comparison_to)) = (primary_from, comparison_to)
        && primary_from > comparison_to
    {
        return false;
    }
    true
}

fn versions_intersect(primary: Option<&HashSet<i32>>, comparison: Option<&HashSet<i32>>) -> bool {
    match (primary, comparison) {
        (Some(primary), Some(comparison)) => primary.iter().any(|version| comparison.contains(version)),
        _ => true,
    }
}

fn combine_revisions(primary: &str, comparison: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(primary.as_bytes());
    hasher.update(b"|");
    hasher.update(comparison.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("response-query-v1:{}", &digest[..32])
}

fn summary_number(value: Option<&String>) -> Option<f64> {
    let number = value?.trim().parse::<f64>().ok()?;
    number.is_finite().then_some(number)
}

fn summary_precision(primary: &QueryFieldSummaryDto, comparison: &QueryFieldSummaryDto) -> usize {
    let max = primary.precision.max(comparison.precision);
    if max <= 0 {
        4
    } else {
        usize::try_from(max).unwrap_or(4).min(12)
    }
}

fn format_signed_points(value: f64) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.abs() < 0.05 {
        format!("{:0.1}", 0.0)
    } else if rounded > 0.0 {
        format!("+{rounded:.1}")
    } else {
        format!("{rounded:.1}")
    }
}

fn numeric_comparison_effect(
    column: &ColumnDef,
    primary: &QueryFieldSummaryDto,
    comparison: &QueryFieldSummaryDto,
) -> QueryComparisonEffectDto {
    let mut effect = QueryComparisonEffectDto {
        key: column.dto.key.clone(),
        label: column.dto.label.clone(),
        kind: "number".to_owned(),
        state: "suppressed".to_owned(),
        reason: None,
        unit: None,
        current_base_n: primary.answered_n,
        comparison_base_n: comparison.answered_n,
        current_mean: primary.mean.clone(),
        comparison_mean: comparison.mean.clone(),
        pooled_mean: None,
        mean_difference: None,
        options: Vec::new(),
        options_truncated: None,
    };
    if primary.answered_n < 20 || comparison.answered_n < 20 {
        effect.reason = Some("Small cohort suppression".to_owned());
        return effect;
    }
    let (Some(current_mean), Some(comparison_mean)) = (
        summary_number(primary.mean.as_ref()),
        summary_number(comparison.mean.as_ref()),
    ) else {
        effect.reason = Some("Summary mean unavailable".to_owned());
        return effect;
    };
    let current_sum = summary_number(primary.sum.as_ref()).unwrap_or(current_mean * primary.answered_n as f64);
    let comparison_sum =
        summary_number(comparison.sum.as_ref()).unwrap_or(comparison_mean * comparison.answered_n as f64);
    let precision = summary_precision(primary, comparison);
    let total_base = primary.answered_n.saturating_add(comparison.answered_n);
    effect.state = "available".to_owned();
    effect.reason = None;
    effect.mean_difference = Some(format_number(current_mean - comparison_mean, precision));
    if total_base > 0 {
        effect.pooled_mean = Some(format_number(
            (current_sum + comparison_sum) / total_base as f64,
            precision,
        ));
    } else {
        effect.state = "suppressed".to_owned();
        effect.reason = Some("Small cohort suppression".to_owned());
        effect.mean_difference = None;
    }
    effect
}

fn category_comparison_effect(
    column: &ColumnDef,
    primary: &QueryFieldSummaryDto,
    comparison: &QueryFieldSummaryDto,
) -> Option<QueryComparisonEffectDto> {
    if primary.distribution.is_empty() || comparison.distribution.is_empty() {
        return None;
    }
    let mut effect = QueryComparisonEffectDto {
        key: column.dto.key.clone(),
        label: column.dto.label.clone(),
        kind: "category".to_owned(),
        state: "suppressed".to_owned(),
        reason: None,
        unit: None,
        current_base_n: primary.answered_n,
        comparison_base_n: comparison.answered_n,
        current_mean: None,
        comparison_mean: None,
        pooled_mean: None,
        mean_difference: None,
        options: Vec::new(),
        options_truncated: None,
    };
    if primary.answered_n < 20 || comparison.answered_n < 20 {
        effect.reason = Some("Small cohort suppression".to_owned());
        return Some(effect);
    }
    let mut union: BTreeMap<String, (String, i64, i64)> = BTreeMap::new();
    for option in &primary.distribution {
        let key = option.value.to_lowercase();
        let entry = union.entry(key).or_insert_with(|| (option.label.clone(), 0, 0));
        if entry.0.is_empty() {
            entry.0 = option.label.clone();
        }
        entry.1 = entry.1.saturating_add(option.count.unwrap_or(0));
    }
    for option in &comparison.distribution {
        let key = option.value.to_lowercase();
        let entry = union.entry(key).or_insert_with(|| (option.label.clone(), 0, 0));
        if entry.0.is_empty() {
            entry.0 = option.label.clone();
        }
        entry.2 = entry.2.saturating_add(option.count.unwrap_or(0));
    }
    if union.is_empty() {
        return None;
    }
    let mut entries: Vec<(String, String, i64, i64)> = union
        .into_iter()
        .map(|(value, (label, current, compared))| (value, label, current, compared))
        .collect();
    entries.sort_by(|a, b| b.2.max(b.3).cmp(&a.2.max(a.3)).then_with(|| a.0.cmp(&b.0)));
    let truncated = entries.len() > 12;
    entries.truncate(12);
    let mut options = Vec::with_capacity(entries.len());
    for (value, label, current_count, comparison_count) in entries {
        let current_complement = primary.answered_n.saturating_sub(current_count);
        let comparison_complement = comparison.answered_n.saturating_sub(comparison_count);
        let suppressed =
            current_count < 5 || comparison_count < 5 || current_complement < 5 || comparison_complement < 5;
        if suppressed {
            options.push(QueryComparisonOptionEffectDto {
                value,
                label,
                current_count,
                comparison_count,
                current_rate: None,
                comparison_rate: None,
                difference_points: None,
                relative_risk: None,
                state: "suppressed".to_owned(),
                reason: Some("Small count or complement".to_owned()),
            });
            continue;
        }
        let current_rate = 100.0 * current_count as f64 / primary.answered_n as f64;
        let comparison_rate = 100.0 * comparison_count as f64 / comparison.answered_n as f64;
        let relative_risk = if comparison_rate <= 0.0 {
            "Not defined".to_owned()
        } else {
            format!("{:.2}", current_rate / comparison_rate)
        };
        options.push(QueryComparisonOptionEffectDto {
            value,
            label,
            current_count,
            comparison_count,
            current_rate: Some(format!("{current_rate:.1}")),
            comparison_rate: Some(format!("{comparison_rate:.1}")),
            difference_points: Some(format_signed_points(current_rate - comparison_rate)),
            relative_risk: Some(relative_risk),
            state: "available".to_owned(),
            reason: None,
        });
    }
    effect.state = "available".to_owned();
    effect.reason = None;
    effect.options = options;
    effect.options_truncated = Some(truncated);
    Some(effect)
}

fn build_comparison_effects(
    columns: &[ColumnDef],
    primary: &[QueryFieldSummaryDto],
    comparison: &[QueryFieldSummaryDto],
) -> Vec<QueryComparisonEffectDto> {
    let mut effects = Vec::new();
    for column in columns {
        if column.dto.sensitive {
            continue;
        }
        let Some(primary_summary) = primary.iter().find(|summary| summary.key == column.dto.key) else {
            continue;
        };
        let Some(comparison_summary) = comparison.iter().find(|summary| summary.key == column.dto.key) else {
            continue;
        };
        if primary_summary.eligible_n <= 0 || comparison_summary.eligible_n <= 0 {
            continue;
        }
        if primary_summary.field_type != comparison_summary.field_type {
            continue;
        }
        let field_type = primary_summary.field_type.as_str();
        if matches!(field_type, "number" | "rating") {
            effects.push(numeric_comparison_effect(column, primary_summary, comparison_summary));
        } else if (column.option_type || field_type == "terms")
            && let Some(effect) = category_comparison_effect(column, primary_summary, comparison_summary)
        {
            effects.push(effect);
        }
    }
    effects
}

fn compute_fingerprint(
    auth: &AuthUser,
    asset_id: Uuid,
    can_sensitive: bool,
    query: &PreparedQuery,
    columns: &[ColumnDef],
) -> String {
    let app_key = std::env::var("APP_KEY").unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(b"response-query-v1|");
    hasher.update(app_key.as_bytes());
    hasher.update(b"|");
    hasher.update(asset_id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(auth.id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(if can_sensitive { "sensitive" } else { "redacted" });
    hasher.update(b"|");
    hasher.update(query.page.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(query.limit.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(query.timezone.as_bytes());
    hasher.update(b"|");
    hasher.update(query.search.needle.as_bytes());
    hasher.update(b"|");
    hasher.update(query.search.field.as_deref().unwrap_or("").as_bytes());
    hasher.update(b"|");
    hasher.update(query.date.from.as_deref().unwrap_or("").as_bytes());
    hasher.update(b"|");
    hasher.update(query.date.to.as_deref().unwrap_or("").as_bytes());
    hasher.update(b"|");
    for filter in &query.filters {
        hasher.update(filter.field.as_bytes());
        hasher.update(b":");
        hasher.update(filter.operator.as_bytes());
        hasher.update(b":");
        for value in &filter.values {
            hasher.update(value.as_bytes());
            hasher.update(b",");
        }
        hasher.update(b"|");
    }
    if let Some(comparison) = query.comparison.as_ref() {
        hasher.update(b"compare|");
        hasher.update(comparison.from.as_deref().unwrap_or("").as_bytes());
        hasher.update(b"|");
        hasher.update(comparison.to.as_deref().unwrap_or("").as_bytes());
        hasher.update(b"|");
        for version in &comparison.versions_output {
            hasher.update(version.to_string().as_bytes());
            hasher.update(b",");
        }
        hasher.update(b"|");
    }
    for sort in &query.sorts {
        let field = match &sort.key {
            SortKey::Submitted => "submitted",
            SortKey::Receipt => "receipt",
            SortKey::Column(field) => field.as_str(),
        };
        hasher.update(field.as_bytes());
        hasher.update(if sort.desc { ":desc|" } else { ":asc|" });
    }
    for column in columns {
        hasher.update(column.dto.field_id.as_bytes());
        hasher.update(b",");
    }
    format_hash(hasher)
}

fn compute_report_revision(
    asset_id: Uuid,
    columns: &[ColumnDef],
    rows: &[EvaluatedRow],
    query: &PreparedQuery,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"response-query-v1|");
    hasher.update(asset_id.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(query.timezone.as_bytes());
    hasher.update(b"|");
    for column in columns {
        hasher.update(column.dto.field_id.as_bytes());
        hasher.update(b":");
        hasher.update(column.dto.field_type.as_bytes());
        hasher.update(b":");
        hasher.update(if column.dto.sensitive { b"1" } else { b"0" });
        hasher.update(b"|");
    }
    for row in rows {
        hasher.update(row.raw.id.to_string().as_bytes());
        hasher.update(b":");
        hasher.update(row.raw.version.to_string().as_bytes());
        hasher.update(b":");
        for column in columns {
            if let Some(cell) = row.cells.get(&column.dto.field_id) {
                hasher.update(cell.state.as_bytes());
                hasher.update(b":");
                if let Some(display) = cell.dto.display.as_deref() {
                    hasher.update(display.as_bytes());
                }
                hasher.update(b"|");
            } else {
                hasher.update(b"-|");
            }
        }
        hasher.update(b"\n");
    }
    let digest = format_hash(hasher);
    format!("response-query-v1:{}", &digest[..32])
}

async fn load_asset(auth: &AuthUser, asset_id: Uuid) -> Result<(String, Option<Uuid>), AppError> {
    if !auth.has_permission(PERM_RESPONSES) {
        return Err(AppError::Forbidden);
    }
    let workspace_id = auth.workspace_id;
    if !workspace_settings::is_feature_enabled(workspace_id, "pages")
        .await
        .map_err(unavailable)?
    {
        return Err(AppError::Forbidden);
    }
    #[derive(db::FromRow)]
    struct AssetRow {
        title: String,
        project_id: Option<Uuid>,
    }
    let asset: Option<AssetRow> = db::query!(
        "SELECT title, project_id FROM assets
         WHERE id = {asset_id} AND workspace_id = {workspace_id} AND type = 'page' AND deleted_at IS NULL"
    )
    .select_one_as::<AssetRow>()
    .await
    .map_err(unavailable)?;
    let Some(asset) = asset else {
        return Err(AppError::AssetNotFound);
    };
    if let Some(project_id) = asset.project_id
        && project_id != Uuid::nil()
        && !auth.can_access_project(project_id)
    {
        return Err(AppError::Forbidden);
    }
    Ok((asset.title, asset.project_id))
}

async fn load_page_context(
    auth: &AuthUser,
    asset_id: Uuid,
    can_sensitive: bool,
) -> Result<
    (
        String,
        Option<Uuid>,
        BTreeMap<i32, VersionSchema>,
        Vec<i32>,
        DraftSchema,
        Vec<ColumnDef>,
    ),
    AppError,
> {
    let _ = auth;
    let (title, project_id) = load_asset(auth, asset_id).await?;
    #[derive(db::FromRow)]
    struct VersionRow {
        version: i32,
        fields_snapshot: String,
        settings_snapshot: String,
    }
    #[derive(db::FromRow)]
    struct DraftRow {
        fields: String,
        settings: String,
    }
    let version_rows: Vec<VersionRow> = db::query!(
        "SELECT version, fields_snapshot::text AS fields_snapshot, settings_snapshot::text AS settings_snapshot
         FROM asset_published_versions
         WHERE asset_id = {asset_id}
         ORDER BY version DESC"
    )
    .select_as::<VersionRow>()
    .await
    .map_err(unavailable)?;
    let available_versions: Vec<i32> = version_rows.iter().map(|row| row.version).collect();
    let mut versions = BTreeMap::new();
    for row in version_rows {
        let schema = parse_version_schema(&row.fields_snapshot, &row.settings_snapshot)?;
        versions.insert(row.version, schema);
    }
    let draft_row: Option<DraftRow> = db::query!(
        "SELECT fields::text AS fields, settings::text AS settings
         FROM asset_drafts WHERE asset_id = {asset_id}"
    )
    .select_one_as::<DraftRow>()
    .await
    .map_err(unavailable)?;
    let draft = match draft_row {
        Some(row) => parse_draft_schema(&row.fields, &row.settings)?,
        None => DraftSchema { fields: Vec::new() },
    };
    let columns = build_columns(&versions, &draft, can_sensitive);
    if columns.len() > MAX_COLUMNS {
        return Err(too_large());
    }
    Ok((title, project_id, versions, available_versions, draft, columns))
}

async fn load_submissions(auth: &AuthUser, asset_id: Uuid) -> Result<Vec<SubmissionRaw>, AppError> {
    #[derive(db::FromRow)]
    struct Row {
        id: Uuid,
        version: i32,
        status: String,
        review_stage: String,
        review_revision: i64,
        receipt_number: String,
        answers: String,
        created_at: Timestamp,
        assigned_officer_id: Option<String>,
        assigned_officer_name: Option<String>,
        assigned_officer_email: Option<String>,
        is_sample: bool,
    }
    let workspace_id = auth.workspace_id;
    let rows: Vec<Row> = db::query!(
        "SELECT id, version, status, review_stage, review_revision, receipt_number, answers::text AS answers,
                created_at, assigned_officer_id, assigned_officer_name, assigned_officer_email, is_sample
         FROM submissions
         WHERE workspace_id = {workspace_id} AND asset_id = {asset_id}
         ORDER BY created_at DESC, id DESC"
    )
    .select_as::<Row>()
    .await
    .map_err(unavailable)?;
    if rows.len() > MAX_RECORDS {
        return Err(too_large());
    }
    let mut total_answer_bytes = 0usize;
    let mut answer_rows = Vec::with_capacity(rows.len());
    for row in rows {
        total_answer_bytes = total_answer_bytes.saturating_add(row.answers.len());
        if total_answer_bytes > MAX_ANSWERS_BYTES {
            return Err(too_large());
        }
        let answers: BTreeMap<String, SubmissionAnswerDto> = serde_json::from_str(&row.answers).map_err(unavailable)?;
        answer_rows.push((
            row.id,
            row.version,
            row.status,
            row.review_stage,
            row.review_revision,
            row.receipt_number,
            answers,
            row.created_at,
            row.assigned_officer_id,
            row.assigned_officer_name,
            row.assigned_officer_email,
            row.is_sample,
        ));
    }
    Ok(answer_rows
        .into_iter()
        .map(
            |(
                id,
                version,
                status,
                review_stage,
                review_revision,
                receipt,
                answers,
                created_at,
                assigned_officer_id,
                assigned_officer_name,
                assigned_officer_email,
                is_sample,
            )| SubmissionRaw {
                id,
                version,
                status,
                review_stage,
                review_revision,
                receipt,
                answers,
                created_at,
                assigned_officer_id,
                assigned_officer_name,
                assigned_officer_email,
                is_sample,
            },
        )
        .collect())
}

async fn actor_email(auth: &AuthUser) -> Option<String> {
    let user_id = auth.id;
    db::query!("SELECT email FROM users WHERE id = {user_id}")
        .scalar::<String>()
        .await
        .ok()
        .flatten()
        .map(|email| email.trim().to_lowercase())
}

pub async fn query_responses(
    auth: &AuthUser,
    asset_id: Uuid,
    input: Value,
) -> Result<ResponseQueryResultDto, AppError> {
    let can_sensitive = auth.has_permission(PERM_SENSITIVE);
    let (title, project_id, versions, available_versions, _draft, columns) =
        load_page_context(auth, asset_id, can_sensitive).await?;
    let email = actor_email(auth).await;
    let query = parse_request_query(input, &columns, &available_versions, email)?;
    let comparison_compatibility = query
        .comparison
        .as_ref()
        .and_then(|comparison| comparison_incompatibility(&query, comparison, &versions, &available_versions));
    let needed_versions: Option<HashSet<i32>> = if query.comparison.is_some() {
        match (
            query.selected_versions.as_ref(),
            query
                .comparison
                .as_ref()
                .and_then(|comparison| comparison.versions.as_ref()),
        ) {
            (Some(primary), Some(comparison)) => Some(primary.union(comparison).copied().collect()),
            _ => None,
        }
    } else {
        query.selected_versions.clone()
    };
    let raw_rows = load_submissions(auth, asset_id).await?;
    let candidate_count = raw_rows
        .iter()
        .filter(|row| {
            needed_versions
                .as_ref()
                .is_none_or(|selected| selected.contains(&row.version))
        })
        .count();
    if candidate_count.saturating_mul(columns.len()) > MAX_CELL_BUDGET {
        return Err(too_large());
    }
    let mut has_approval_versions = false;
    for schema in versions.values() {
        if schema.approval == Some(true) {
            has_approval_versions = true;
        }
    }
    let review_actions_allowed_base = auth.has_permission(PERM_APPROVE);

    let mut evaluated_rows = Vec::with_capacity(candidate_count);
    for raw in raw_rows {
        if let Some(selected) = needed_versions.as_ref()
            && !selected.contains(&raw.version)
        {
            continue;
        }
        let schema = versions.get(&raw.version);
        let review_policy_unknown = schema.is_none_or(|schema| schema.approval.is_none());
        let review_applicable = schema.and_then(|schema| schema.approval).unwrap_or(false);
        let status_lower = raw.status.trim().to_lowercase();
        let stage_lower = raw.review_stage.trim().to_lowercase();
        let review_label = match status_lower.as_str() {
            "approved" => "Approved".to_owned(),
            "rejected" => "Rejected".to_owned(),
            "pending" => "Pending".to_owned(),
            other => other.to_owned(),
        };
        let review_category = if !review_applicable {
            "not_applicable".to_owned()
        } else {
            match status_lower.as_str() {
                "approved" => "approved".to_owned(),
                "rejected" => "rejected".to_owned(),
                "pending" if matches!(stage_lower.as_str(), "in_review" | "reply_received") => "in_progress".to_owned(),
                "pending" => "pending".to_owned(),
                other => other.to_owned(),
            }
        };
        let mut cells = HashMap::new();
        for column in &columns {
            let cell = match schema.and_then(|schema| schema.fields_by_id.get(&column.dto.field_id)) {
                Some(field) => evaluate_cell(field, raw.answers.get(&column.dto.field_id), can_sensitive),
                None => CellValue::not_present(),
            };
            cells.insert(column.dto.field_id.clone(), cell);
        }
        evaluated_rows.push(EvaluatedRow {
            raw,
            cells,
            review_applicable,
            review_policy_unknown,
            review_category,
            review_label,
        });
    }

    let mut matched_indexes: Vec<usize> = evaluated_rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row_matches(row, &query, &columns, auth.id, None))
        .map(|(index, _)| index)
        .collect();
    matched_indexes
        .sort_by(|left, right| compare_rows(&evaluated_rows[*left], &evaluated_rows[*right], &query.sorts, &columns));
    let matched_rows: Vec<EvaluatedRow> = matched_indexes
        .iter()
        .map(|index| evaluated_rows[*index].clone())
        .collect();
    let total = i64::try_from(matched_rows.len()).unwrap_or(i64::MAX);
    let start = usize::try_from(query.page.saturating_sub(1).saturating_mul(query.limit)).unwrap_or(usize::MAX);
    let limit = usize::try_from(query.limit).unwrap_or(20);
    let sliced: Vec<EvaluatedRow> = matched_rows
        .iter()
        .skip(start.min(matched_rows.len()))
        .take(limit)
        .cloned()
        .collect();

    let column_dtos: Vec<QueryColumnDto> = columns
        .iter()
        .map(|column| build_column_with_options(column, &query))
        .collect();

    let rows: Vec<QueryRowDto> = sliced
        .iter()
        .map(|row| {
            let mut cells = BTreeMap::new();
            for column in &columns {
                if let Some(cell) = row.cells.get(&column.dto.field_id) {
                    cells.insert(column.dto.key.clone(), cell.dto.clone());
                }
            }
            QueryRowDto {
                id: row.raw.id,
                receipt: row.raw.receipt.clone(),
                submitted_at: row.raw.created_at,
                version: row.raw.version,
                review_revision: row.raw.review_revision,
                review_applicable: row.review_applicable,
                review_status: row.review_applicable.then(|| row.raw.status.trim().to_lowercase()),
                review_stage: row.raw.review_stage.clone(),
                review_label: row.review_label.clone(),
                review_category: row.review_category.clone(),
                review_actions_allowed: row.review_applicable && review_actions_allowed_base,
                review_policy_unknown: row.review_policy_unknown,
                assigned_officer_id: row.raw.assigned_officer_id.clone(),
                assigned_officer_name: row.raw.assigned_officer_name.clone(),
                assigned_officer_email: row.raw.assigned_officer_email.clone(),
                is_sample: row.raw.is_sample,
                cells,
            }
        })
        .collect();

    let facets = build_facets(&evaluated_rows, &columns, &query, auth.id);
    let field_summaries: Vec<QueryFieldSummaryDto> = columns
        .iter()
        .filter(|column| !column.dto.sensitive)
        .map(|column| summarize_field(column, &matched_rows))
        .collect();
    let time_series = build_time_series(&matched_rows, &query.timezone);
    let activity_base_n = i64::try_from(matched_rows.len()).unwrap_or(i64::MAX);

    let now = laravel::now().timestamp();
    let mut review_statuses = BTreeMap::new();
    review_statuses.insert("pending".to_owned(), 0i64);
    review_statuses.insert("approved".to_owned(), 0i64);
    review_statuses.insert("rejected".to_owned(), 0i64);
    review_statuses.insert("not_applicable".to_owned(), 0i64);
    let mut approval_scope_n = 0i64;
    let mut aging_pending_n = 0i64;
    let mut unknown_workflow_n = 0i64;
    let aging_cutoff_seconds = now.as_second().saturating_sub(24 * 60 * 60);
    for row in &matched_rows {
        if row.review_policy_unknown {
            unknown_workflow_n = unknown_workflow_n.saturating_add(1);
        }
        if row.review_applicable {
            approval_scope_n = approval_scope_n.saturating_add(1);
            let key = row.raw.status.trim().to_lowercase();
            if let Some(count) = review_statuses.get_mut(&key) {
                *count = count.saturating_add(1);
            }
            if row.review_category == "pending" && row.raw.created_at.as_second() < aging_cutoff_seconds {
                aging_pending_n = aging_pending_n.saturating_add(1);
            }
        } else if !row.review_policy_unknown
            && let Some(count) = review_statuses.get_mut("not_applicable")
        {
            *count = count.saturating_add(1);
        }
    }

    let mut narratives = vec![QueryNarrativeDto {
        template: "total_responses".to_owned(),
        text: format!("{total} respons cocok dengan filter yang diterapkan."),
        field: None,
        base_n: total,
    }];
    if let Some(first) = field_summaries
        .iter()
        .find(|summary| summary.answered_n > 0 && !summary.distribution.is_empty())
        && let Some(top) = first.distribution.first()
    {
        narratives.push(QueryNarrativeDto {
            template: "top_option".to_owned(),
            text: format!(
                "{} paling banyak dipilih: {} ({} jawaban).",
                first.label,
                top.label,
                top.count.unwrap_or(0)
            ),
            field: Some(first.key.clone()),
            base_n: first.answered_n,
        });
    }

    let query_fingerprint = compute_fingerprint(auth, asset_id, can_sensitive, &query, &columns);
    let primary_report_revision = compute_report_revision(asset_id, &columns, &matched_rows, &query);
    let mut report_revision = primary_report_revision.clone();
    let mut comparison_result: Option<QueryComparisonResultDto> = None;
    if let Some(comparison) = query.comparison.as_ref() {
        let date = QueryResolvedDateRangeDto {
            field: match &query.date.field {
                DateField::Submitted => "submitted".to_owned(),
                DateField::Column(field_id) => field_id.clone(),
            },
            from: comparison.from.clone().unwrap_or_default(),
            to: comparison.to.clone().unwrap_or_default(),
            timezone: query.timezone.clone(),
        };
        if let Some(reason) = comparison_compatibility {
            comparison_result = Some(QueryComparisonResultDto {
                state: "incompatible".to_owned(),
                reason: Some(reason),
                total: 0,
                date,
                versions: comparison.versions_output.clone(),
                field_summaries: Vec::new(),
                report_revision: None,
                overlap: None,
                overlap_reason: None,
                effects: Vec::new(),
            });
        } else {
            let mut comparison_query = query.clone();
            comparison_query.comparison = None;
            comparison_query.date = PreparedDate {
                field: query.date.field.clone(),
                from: comparison.from.clone(),
                to: comparison.to.clone(),
                start: comparison.start,
                end: comparison.end,
            };
            comparison_query.selected_versions = comparison.versions.clone();
            comparison_query.option_field = None;
            comparison_query.option_search = None;
            comparison_query.option_offset = 0;
            let mut comparison_indexes: Vec<usize> = evaluated_rows
                .iter()
                .enumerate()
                .filter(|(_, row)| row_matches(row, &comparison_query, &columns, auth.id, None))
                .map(|(index, _)| index)
                .collect();
            comparison_indexes.sort_by(|left, right| {
                evaluated_rows[*left]
                    .raw
                    .id
                    .to_string()
                    .cmp(&evaluated_rows[*right].raw.id.to_string())
            });
            let comparison_rows: Vec<EvaluatedRow> = comparison_indexes
                .iter()
                .map(|index| evaluated_rows[*index].clone())
                .collect();
            let comparison_total = i64::try_from(comparison_rows.len()).unwrap_or(i64::MAX);
            let comparison_summaries: Vec<QueryFieldSummaryDto> = columns
                .iter()
                .filter(|column| !column.dto.sensitive)
                .map(|column| summarize_field(column, &comparison_rows))
                .collect();
            let comparison_revision = compute_report_revision(asset_id, &columns, &comparison_rows, &comparison_query);
            let overlap = date_ranges_overlap(
                query.date.from.as_deref(),
                query.date.to.as_deref(),
                comparison.from.as_deref(),
                comparison.to.as_deref(),
            ) && versions_intersect(query.selected_versions.as_ref(), comparison.versions.as_ref());
            let overlap_reason =
                overlap.then(|| "Date ranges and versions overlap; effect measures are hidden.".to_owned());
            let effects = if overlap {
                Vec::new()
            } else {
                build_comparison_effects(&columns, &field_summaries, &comparison_summaries)
            };
            report_revision = combine_revisions(&primary_report_revision, &comparison_revision);
            comparison_result = Some(QueryComparisonResultDto {
                state: "available".to_owned(),
                reason: None,
                total: comparison_total,
                date,
                versions: comparison.versions_output.clone(),
                field_summaries: comparison_summaries,
                report_revision: Some(comparison_revision),
                overlap: Some(overlap),
                overlap_reason,
                effects,
            });
        }
    }

    Ok(ResponseQueryResultDto {
        policy_version: POLICY_VERSION.to_owned(),
        generated_at: now,
        project_id: project_id.filter(|id| *id != Uuid::nil()).map(|id| id.to_string()),
        search_active: query.search.active,
        available_versions: available_versions.clone(),
        comparison: comparison_result,
        has_approval_versions,
        activity_granularity: "day".to_owned(),
        activity_base_n,
        asset_id,
        title,
        data_as_of: now,
        report_revision,
        query_fingerprint,
        completeness: "complete".to_owned(),
        timezone: query.timezone.clone(),
        columns: column_dtos,
        rows,
        total,
        page: query.page,
        limit: query.limit,
        approval_scope_n,
        aging_pending_n,
        unknown_workflow_n,
        review_statuses,
        field_summaries,
        time_series,
        narratives,
        facets,
        warnings: Vec::new(),
        can_save_presentation: true,
    })
}
