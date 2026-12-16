use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::{Map, Value};

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::dto::audit::{AuditEventDto, AuditListDto};
use crate::support::AppError;

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;
const REDACTED: &str = "[REDACTED]";
const SENSITIVE_KEY_PATTERNS: &[&str] = &[
    "pass",
    "pwd",
    "token",
    "secret",
    "nik",
    "ktp",
    "credential",
    "pin",
    "auth",
    "cvv",
    "card",
    "api_key",
    "apikey",
    "private_key",
];

#[derive(db::FromRow)]
struct AuditEventRow {
    id: Uuid,
    workspace_id: Uuid,
    user_id: Option<Uuid>,
    action: String,
    target_type: String,
    target_id: String,
    metadata: String,
    created_at: Timestamp,
    actor_name: Option<String>,
    actor_email: Option<String>,
}

pub fn redact_metadata(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut redacted = Map::new();
            for (key, entry) in map {
                if is_sensitive_key(key) {
                    redacted.insert(key.clone(), Value::String(REDACTED.to_owned()));
                } else {
                    redacted.insert(key.clone(), redact_metadata(entry));
                }
            }
            Value::Object(redacted)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_metadata).collect()),
        other => other.clone(),
    }
}

pub async fn record_event(
    workspace_id: Uuid,
    user_id: Option<Uuid>,
    action: &str,
    target_type: &str,
    target_id: &str,
    metadata: Value,
) -> Result<(), AppError> {
    let event_id = laravel::str::uuid7();
    let sanitized = redact_metadata(&metadata);
    let metadata_text = serde_json::to_string(&sanitized).unwrap_or_else(|_| "{}".to_owned());

    db::query!(
        "INSERT INTO audit_events
         (id, workspace_id, user_id, action, target_type, target_id, metadata, created_at)
         VALUES ({event_id}, {workspace_id}, {user_id}, {action}, {target_type}, {target_id},
                 {metadata_text}::jsonb, clock_timestamp())"
    )
    .insert()
    .await
    .map_err(|_| AppError::InternalError)?;

    Ok(())
}

pub async fn record_for(
    auth: &AuthUser,
    action: &str,
    target_type: &str,
    target_id: &str,
    metadata: Value,
) -> Result<(), AppError> {
    record_event(
        auth.workspace_id,
        Some(auth.id),
        action,
        target_type,
        target_id,
        metadata,
    )
    .await
}

pub async fn list_events(
    auth: &AuthUser,
    limit_raw: Option<&str>,
    offset_raw: Option<&str>,
) -> Result<AuditListDto, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }

    let limit = parse_limit(limit_raw);
    let offset = parse_offset(offset_raw);
    let workspace_id = auth.workspace_id;
    let rows = db::query!(
        "SELECT e.id, e.workspace_id, e.user_id, e.action, e.target_type, e.target_id,
                e.metadata::text AS metadata, e.created_at,
                u.name AS actor_name, u.email AS actor_email
         FROM audit_events e
         LEFT JOIN users u ON u.id = e.user_id
         WHERE e.workspace_id = {workspace_id}
         ORDER BY e.created_at DESC, e.id DESC
         LIMIT {limit} OFFSET {offset}"
    )
    .select_as::<AuditEventRow>()
    .await
    .map_err(|_| AppError::InternalError)?;

    let mut events = Vec::with_capacity(rows.len());
    for row in rows {
        let metadata = serde_json::from_str::<Value>(&row.metadata).map_err(|_| AppError::InternalError)?;
        events.push(AuditEventDto {
            id: row.id,
            workspace_id: row.workspace_id,
            actor_name: row.actor_name,
            actor_email: row.actor_email,
            user_id: row.user_id,
            action: row.action,
            target_type: row.target_type,
            target_id: row.target_id,
            metadata,
            created_at: row.created_at,
        });
    }
    let audit = events.clone();

    Ok(AuditListDto { events, audit })
}

fn is_sensitive_key(key: &str) -> bool {
    let lowered = key.to_lowercase();
    SENSITIVE_KEY_PATTERNS.iter().any(|pattern| lowered.contains(pattern))
}

fn parse_limit(raw: Option<&str>) -> i64 {
    raw.map(str::trim)
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| (1..=MAX_LIMIT).contains(value))
        .unwrap_or(DEFAULT_LIMIT)
}

fn parse_offset(raw: Option<&str>) -> i64 {
    raw.map(str::trim)
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value >= 0)
        .unwrap_or(0)
}
