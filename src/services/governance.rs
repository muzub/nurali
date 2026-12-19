use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::governance::{SnapshotDownload, SnapshotMetaDto, SnapshotStatusDto, TriggerSnapshotRequest};
use crate::support::AppError;

pub const MAX_EXPORT_ROWS: i64 = 50_000;
pub const MAX_EXPORT_BYTES: i64 = 33_554_432;
const NOTES: &str =
    "Excludes physical file bytes, account credentials, session tokens, and encrypted application secrets.";

pub fn validate_export_limits(record_count: i64, raw_bytes: i64) -> bool {
    record_count <= MAX_EXPORT_ROWS && raw_bytes <= MAX_EXPORT_BYTES
}

pub struct WorkspaceExport {
    pub workspace: Value,
    pub tables: Vec<(String, Vec<Value>)>,
}

impl WorkspaceExport {
    fn table_count(&self) -> i64 {
        i64::try_from(self.tables.len()).unwrap_or(i64::MAX)
    }

    fn record_count(&self) -> i64 {
        let count: usize = self.tables.iter().map(|(_, rows)| rows.len()).sum();
        i64::try_from(count).unwrap_or(i64::MAX)
    }
}

async fn ensure_governance_role(auth: &AuthUser, super_only: bool) -> Result<(), AppError> {
    let workspace_id = auth.workspace_id;
    let user_id = auth.id;
    let role_id: Option<String> = db::query!(
        "SELECT m.role_id
         FROM memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = {workspace_id} AND m.user_id = {user_id}
           AND m.is_active = true AND u.is_active = true
         LIMIT 1"
    )
    .select_one_as::<String>()
    .await
    .map_err(|_| AppError::InternalError)?;
    let Some(role_id) = role_id else {
        return Err(AppError::Forbidden);
    };
    let allowed = if super_only {
        role_id == ROLE_SUPER_ADMIN
    } else {
        matches!(role_id.as_str(), ROLE_ADMIN | ROLE_SUPER_ADMIN)
    };
    if allowed { Ok(()) } else { Err(AppError::Forbidden) }
}

async fn read_workspace_export(workspace_id: Uuid) -> Result<WorkspaceExport, AppError> {
    let workspace_rows: Vec<String> = db::query!(
        "SELECT to_jsonb(t)::text AS payload
         FROM workspaces t
         WHERE t.id = {workspace_id}"
    )
    .select_as::<String>()
    .await
    .map_err(|error| {
        tracing::error!(%error, "governance export workspace lookup failed");
        AppError::ExportFailed
    })?;
    if workspace_rows.len() != 1 {
        return Err(AppError::ExportFailed);
    }
    let workspace: Value = serde_json::from_str(&workspace_rows[0]).map_err(|_| AppError::ExportFailed)?;

    let mut record_count: i64 = 0;
    let mut raw_bytes: i64 = 0;

    macro_rules! export_rows {
        ($sql:literal) => {{
            let raw_rows: Vec<String> = db::query!($sql)
                .select_as::<String>()
                .await
                .map_err(|error| {
                    tracing::error!(%error, "governance export table query failed");
                    AppError::ExportFailed
                })?;
            let mut rows = Vec::with_capacity(raw_rows.len());
            for raw in raw_rows {
                record_count += 1;
                raw_bytes += i64::try_from(raw.len()).unwrap_or(i64::MAX);
                if !validate_export_limits(record_count, raw_bytes) {
                    return Err(AppError::ExportFailed);
                }
                let value: Value = serde_json::from_str(&raw).map_err(|_| AppError::ExportFailed)?;
                rows.push(value);
            }
            rows
        }};
    }

    let tables: Vec<(String, Vec<Value>)> = vec![
        (
            "users".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM users t
                 WHERE t.id IN (SELECT user_id FROM memberships WHERE workspace_id = {workspace_id})
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        ("workspaces".to_owned(), vec![workspace.clone()]),
        (
            "roles".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM roles t
                 WHERE t.workspace_id = {workspace_id} OR t.workspace_id IS NULL
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "role_permissions".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM role_permissions t
                 WHERE t.role_id IN (
                     SELECT id FROM roles WHERE workspace_id = {workspace_id} OR workspace_id IS NULL
                 )
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "workspace_features".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM workspace_features t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "memberships".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM memberships t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "projects".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM projects t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "project_memberships".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM project_memberships t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "datasets".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM datasets t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "dataset_versions".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM dataset_versions t
                 WHERE t.dataset_id IN (SELECT id FROM datasets WHERE workspace_id = {workspace_id})
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "dataset_rows".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM dataset_rows t
                 WHERE t.version_id IN (
                     SELECT dv.id FROM dataset_versions dv
                     JOIN datasets d ON d.id = dv.dataset_id
                     WHERE d.workspace_id = {workspace_id}
                 )
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "option_lists".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM option_lists t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "assets".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM assets t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "asset_drafts".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM asset_drafts t
                 WHERE t.asset_id IN (SELECT id FROM assets WHERE workspace_id = {workspace_id})
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "asset_published_versions".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM asset_published_versions t
                 WHERE t.asset_id IN (SELECT id FROM assets WHERE workspace_id = {workspace_id})
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "submissions".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM submissions t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "submission_clarifications".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM submission_clarifications t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "clarification_files".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM clarification_files t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "library_assets".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM library_assets t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "traffic_events".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM traffic_events t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "audit_events".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM audit_events t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "submission_events".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM submission_events t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "submission_sla_events".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM submission_sla_events t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
        (
            "submission_discussion_messages".to_owned(),
            export_rows!(
                "SELECT to_jsonb(t)::text AS payload
                 FROM submission_discussion_messages t
                 WHERE t.workspace_id = {workspace_id}
                 ORDER BY to_jsonb(t)::text ASC"
            ),
        ),
    ];
    Ok(WorkspaceExport { workspace, tables })
}

fn build_json_snapshot(
    export: &WorkspaceExport,
    workspace_id: Uuid,
    exported_at: Timestamp,
) -> Result<String, AppError> {
    let mut tables = serde_json::Map::new();
    for (name, rows) in &export.tables {
        tables.insert(name.clone(), Value::Array(rows.clone()));
    }
    let mut root = serde_json::Map::new();
    root.insert(
        "metadata".to_owned(),
        json!({
            "schema_version": 1,
            "workspace_id": workspace_id,
            "exported_at": exported_at,
            "scope": "workspace_database_data",
            "excluded": ["file_bytes", "account_credentials", "session_tokens"],
        }),
    );
    root.insert("workspace".to_owned(), export.workspace.clone());
    root.insert("tables".to_owned(), Value::Object(tables));
    for (name, rows) in &export.tables {
        if name != "workspaces" {
            root.insert(name.clone(), Value::Array(rows.clone()));
        }
    }
    serde_json::to_string(&Value::Object(root)).map_err(|_| AppError::ExportFailed)
}

fn build_sql_dump(export: &WorkspaceExport) -> Result<String, AppError> {
    let mut sql =
        String::from("-- Nuralink PostgreSQL 16 workspace dump\nBEGIN;\nSET LOCAL standard_conforming_strings = on;\n");
    for (table, rows) in &export.tables {
        if rows.is_empty() {
            continue;
        }
        let json_rows = serde_json::to_string(rows).map_err(|_| AppError::ExportFailed)?;
        let escaped = json_rows.replace('\'', "''");
        sql.push_str(&format!(
            "INSERT INTO \"{table}\" SELECT * FROM jsonb_populate_recordset(NULL::\"{table}\", '{escaped}'::jsonb) ON CONFLICT DO NOTHING;\n"
        ));
    }
    sql.push_str("COMMIT;\n");
    Ok(sql)
}

fn filename_prefix(workspace_id: Uuid) -> String {
    workspace_id.to_string().chars().take(8).collect()
}

fn timestamp_suffix(exported_at: Timestamp) -> String {
    exported_at.format("%Y%m%d_%H%M%S").to_string()
}

#[derive(db::FromRow)]
struct SnapshotRow {
    id: Uuid,
    workspace_id: Uuid,
    created_by: Option<Uuid>,
    creator_name: String,
    kind: String,
    format: String,
    filename: String,
    size_bytes: i64,
    table_count: i32,
    record_count: i64,
    sha256: String,
    status: String,
    notes: String,
    created_at: Timestamp,
}

impl SnapshotRow {
    fn into_meta(self) -> SnapshotMetaDto {
        let creator_name = self.creator_name.trim();
        SnapshotMetaDto {
            id: self.id,
            workspace_id: self.workspace_id,
            created_by: self.created_by,
            creator_name: Some(if creator_name.is_empty() {
                "System".to_owned()
            } else {
                creator_name.to_owned()
            }),
            kind: self.kind,
            format: self.format,
            filename: self.filename,
            size_bytes: self.size_bytes,
            table_count: i64::from(self.table_count),
            record_count: self.record_count,
            sha256: self.sha256,
            status: self.status,
            notes: self.notes,
            created_at: self.created_at,
        }
    }
}

async fn creator_name(user_id: Uuid) -> String {
    #[derive(db::FromRow)]
    struct NameRow {
        name: String,
    }
    let row: Option<NameRow> = db::query!("SELECT name FROM users WHERE id = {user_id}")
        .select_one_as::<NameRow>()
        .await
        .ok()
        .flatten();
    row.map(|row| row.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "System".to_owned())
}

pub async fn snapshot_status(auth: &AuthUser) -> Result<SnapshotStatusDto, AppError> {
    ensure_governance_role(auth, false).await?;
    let workspace_id = auth.workspace_id;
    let rows: Vec<SnapshotRow> = db::query!(
        "SELECT id, workspace_id, created_by, creator_name, kind, format, filename, size_bytes, table_count,
                record_count, sha256, status, notes, created_at
         FROM governance_snapshots
         WHERE workspace_id = {workspace_id}
         ORDER BY created_at DESC, id DESC
         LIMIT 10"
    )
    .select_as::<SnapshotRow>()
    .await
    .map_err(|_| AppError::InternalError)?;
    let recent: Vec<SnapshotMetaDto> = rows.into_iter().map(SnapshotRow::into_meta).collect();
    let last = recent.first().cloned();
    let last_snapshot_at = last.as_ref().map(|meta| meta.created_at);
    let zero = Timestamp::from_second(0).unwrap_or_else(|_| laravel::now().timestamp());
    Ok(SnapshotStatusDto {
        database_engine: "PostgreSQL 16".to_owned(),
        last_snapshot_at,
        last_snapshot_meta: last,
        scheduled_enabled: false,
        schedule_cron: "Not configured".to_owned(),
        next_scheduled_at: zero,
        backup_retention_days: 0,
        health: "manual_only".to_owned(),
        recent_snapshots: recent,
    })
}

pub async fn trigger_snapshot(auth: &AuthUser, raw_body: &[u8]) -> Result<SnapshotMetaDto, AppError> {
    ensure_governance_role(auth, true).await?;
    let request = if raw_body.is_empty() {
        TriggerSnapshotRequest::default()
    } else {
        serde_json::from_slice::<TriggerSnapshotRequest>(raw_body).unwrap_or_default()
    };
    let requested_kind = request.kind.unwrap_or_default().trim().to_ascii_lowercase();
    let kind = if requested_kind.is_empty() {
        "manual".to_owned()
    } else {
        requested_kind
    };
    let is_json = kind == "json";
    let format = if is_json { "json" } else { "sql" };
    let workspace_id = auth.workspace_id;
    let exported_at = laravel::now().timestamp();
    let prefix = filename_prefix(workspace_id);
    let suffix = timestamp_suffix(exported_at);
    let filename = if is_json {
        format!("tautan_snapshot_{prefix}_{suffix}.json")
    } else {
        format!("tautan_backup_{prefix}_{suffix}.sql")
    };
    let export = read_workspace_export(workspace_id)
        .await
        .map_err(|_| AppError::SnapshotFailed)?;
    let plaintext = if is_json {
        build_json_snapshot(&export, workspace_id, exported_at).map_err(|_| AppError::SnapshotFailed)?
    } else {
        build_sql_dump(&export).map_err(|_| AppError::SnapshotFailed)?
    };
    let size_bytes = i64::try_from(plaintext.len()).unwrap_or(i64::MAX);
    let sha256 = hex::encode(Sha256::digest(plaintext.as_bytes()));
    let payload_enc = laravel::crypt::encrypt_string(&plaintext).map_err(|_| AppError::SnapshotFailed)?;
    let table_count = i32::try_from(export.table_count()).unwrap_or(i32::MAX);
    let record_count = export.record_count();
    let creator = creator_name(auth.id).await;
    let created_by = auth.id;
    let snapshot_id = laravel::str::uuid7();
    let inserted: Result<Option<Uuid>, _> = db::query!(
        "INSERT INTO governance_snapshots
         (id, workspace_id, created_by, creator_name, kind, format, filename, size_bytes, table_count,
          record_count, sha256, status, notes, payload_enc, created_at)
         VALUES ({snapshot_id}, {workspace_id}, {created_by}, {creator}, {kind}, {format}, {filename},
                 {size_bytes}, {table_count}, {record_count}, {sha256}, 'completed', {NOTES}, {payload_enc},
                 {exported_at})
         RETURNING id"
    )
    .insert_returning_as::<Uuid>()
    .await;
    if inserted.is_err() {
        return Err(AppError::SnapshotFailed);
    }
    Ok(SnapshotMetaDto {
        id: snapshot_id,
        workspace_id,
        created_by: Some(auth.id),
        creator_name: Some(creator),
        kind,
        format: format.to_owned(),
        filename,
        size_bytes,
        table_count: i64::from(table_count),
        record_count,
        sha256,
        status: "completed".to_owned(),
        notes: NOTES.to_owned(),
        created_at: exported_at,
    })
}

pub async fn download_snapshot(auth: &AuthUser, snapshot_id: Uuid) -> Result<SnapshotDownload, AppError> {
    if ensure_governance_role(auth, true).await.is_err() {
        return Err(AppError::SnapshotAccessDenied);
    }
    let workspace_id = auth.workspace_id;
    let row: Option<SnapshotRow> = db::query!(
        "SELECT id, workspace_id, created_by, creator_name, kind, format, filename, size_bytes, table_count,
                record_count, sha256, status, notes, created_at
         FROM governance_snapshots
         WHERE id = {snapshot_id} AND workspace_id = {workspace_id} AND status = 'completed'
         LIMIT 1"
    )
    .select_one_as::<SnapshotRow>()
    .await
    .map_err(|_| AppError::SnapshotUnavailable)?;
    let Some(row) = row else {
        return Err(AppError::SnapshotUnavailable);
    };
    let payload_enc: Option<String> = db::query!(
        "SELECT payload_enc FROM governance_snapshots WHERE id = {snapshot_id} AND workspace_id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await
    .map_err(|_| AppError::SnapshotUnavailable)?;
    let Some(payload_enc) = payload_enc else {
        return Err(AppError::SnapshotUnavailable);
    };
    let plaintext = laravel::crypt::decrypt_string(&payload_enc).map_err(|_| AppError::SnapshotUnavailable)?;
    let bytes = plaintext.into_bytes();
    let checksum = hex::encode(Sha256::digest(&bytes));
    if checksum != row.sha256 || i64::try_from(bytes.len()).unwrap_or(i64::MAX) != row.size_bytes {
        return Err(AppError::SnapshotUnavailable);
    }
    let content_type = if row.format == "json" {
        "application/json"
    } else {
        "application/octet-stream"
    };
    Ok(SnapshotDownload {
        filename: row.filename,
        content_type,
        bytes,
    })
}

pub async fn export_json(auth: &AuthUser) -> Result<SnapshotDownload, AppError> {
    ensure_governance_role(auth, true).await?;
    let workspace_id = auth.workspace_id;
    let exported_at = laravel::now().timestamp();
    let export = read_workspace_export(workspace_id).await?;
    let plaintext = build_json_snapshot(&export, workspace_id, exported_at)?;
    let prefix = filename_prefix(workspace_id);
    let suffix = timestamp_suffix(exported_at);
    Ok(SnapshotDownload {
        filename: format!("tautan_snapshot_{prefix}_{suffix}.json"),
        content_type: "application/json",
        bytes: plaintext.into_bytes(),
    })
}

pub async fn export_sql(auth: &AuthUser) -> Result<SnapshotDownload, AppError> {
    ensure_governance_role(auth, true).await?;
    let workspace_id = auth.workspace_id;
    let exported_at = laravel::now().timestamp();
    let export = read_workspace_export(workspace_id).await?;
    let plaintext = build_sql_dump(&export)?;
    let prefix = filename_prefix(workspace_id);
    let suffix = timestamp_suffix(exported_at);
    Ok(SnapshotDownload {
        filename: format!("tautan_pg16_dump_{prefix}_{suffix}.sql"),
        content_type: "application/sql",
        bytes: plaintext.into_bytes(),
    })
}
