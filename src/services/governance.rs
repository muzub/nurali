use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::auth::{AuthUser, PERM_CREATE, PERM_EDIT, PERM_MASTER, ROLE_ADMIN, ROLE_SUPER_ADMIN};
use crate::dto::governance::{
    BulkCommitRequestDto, BulkCommitResultDto, FactoryResetRequest, FactoryResetResponseDto, RowErrorDto,
    SnapshotDownload, SnapshotMetaDto, SnapshotStatusDto, StagingPreviewRequest, StagingReportDto,
    TriggerSnapshotRequest,
};
use crate::dto::master_data::CreateDatasetInput;
use crate::services::{audit, master_data, workspace_settings};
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

pub fn sample_csv(entity: &str) -> Result<(String, &'static str), AppError> {
    let normalized = entity.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(AppError::InvalidEntity);
    }
    let content = match normalized.as_str() {
        "users" | "user" | "staf" => "name,email,role_id,project_slugs,color\n",
        "masters" | "master" | "masterdata" | "lookup" => "nim_nik,nama_lengkap,program_studi,status_aktif\n",
        "submissions" | "submission" | "responses" => "serial,submitted_at,status,nama_lengkap,nomor_telepon,catatan\n",
        _ => return Err(AppError::InvalidEntity),
    };
    Ok((format!("sample_{normalized}_template.csv"), content))
}

pub fn can_preview_import(auth: &AuthUser) -> bool {
    matches!(auth.role_id.as_str(), ROLE_ADMIN | ROLE_SUPER_ADMIN)
        || auth.has_permission(PERM_CREATE)
        || auth.has_permission(PERM_EDIT)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportEntity {
    Users,
    Masters,
}

fn normalize_import_entity(raw: &str) -> Result<ImportEntity, AppError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "users" | "user" | "staf" => Ok(ImportEntity::Users),
        "masters" | "master" | "masterdata" => Ok(ImportEntity::Masters),
        _ => Err(AppError::ImportValidationFailed),
    }
}

fn sniff_delimiter(input: &str) -> char {
    let chars: Vec<char> = input.chars().collect();
    let mut in_quotes = false;
    let mut tabs = 0usize;
    let mut commas = 0usize;
    let mut semicolons = 0usize;
    let mut index = 0usize;
    while index < chars.len() {
        let current = chars[index];
        if in_quotes {
            if current == '"' {
                if index + 1 < chars.len() && chars[index + 1] == '"' {
                    index += 2;
                    continue;
                }
                in_quotes = false;
            }
            index += 1;
            continue;
        }
        match current {
            '"' => in_quotes = true,
            '\n' | '\r' => break,
            '\t' => tabs += 1,
            ',' => commas += 1,
            ';' => semicolons += 1,
            _ => {}
        }
        index += 1;
    }
    if tabs > commas && tabs > semicolons {
        '\t'
    } else if semicolons > commas {
        ';'
    } else {
        ','
    }
}

pub fn parse_csv(raw: &str) -> Result<Vec<Vec<String>>, AppError> {
    let input = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    if input.trim().is_empty() {
        return Err(AppError::ParseError);
    }
    let delimiter = sniff_delimiter(input);
    let chars: Vec<char> = input.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut at_row_start = true;
    let mut index = 0usize;
    while index < chars.len() {
        let current = chars[index];
        if in_quotes {
            if current == '"' {
                if index + 1 < chars.len() && chars[index + 1] == '"' {
                    field.push('"');
                    index += 2;
                    continue;
                }
                in_quotes = false;
                index += 1;
                continue;
            }
            field.push(current);
            index += 1;
            continue;
        }
        if !field_started && field.is_empty() && matches!(current, ' ' | '\t') {
            index += 1;
            continue;
        }
        if at_row_start && row.is_empty() && !field_started && current == '#' {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            if index < chars.len() {
                index += 1;
            }
            at_row_start = true;
            continue;
        }
        if current == '"' && !field_started && field.is_empty() {
            in_quotes = true;
            field_started = true;
            at_row_start = false;
            index += 1;
            continue;
        }
        if current == delimiter {
            row.push(field.trim().to_owned());
            field.clear();
            field_started = false;
            at_row_start = false;
            index += 1;
            continue;
        }
        if current == '\r' || current == '\n' {
            if current == '\r' && index + 1 < chars.len() && chars[index + 1] == '\n' {
                index += 1;
            }
            if field_started || !field.is_empty() || !row.is_empty() {
                row.push(field.trim().to_owned());
                field.clear();
                field_started = false;
                if !(row.len() == 1 && row[0].is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            at_row_start = true;
            index += 1;
            continue;
        }
        field.push(current);
        field_started = true;
        at_row_start = false;
        index += 1;
    }
    if in_quotes {
        return Err(AppError::ParseError);
    }
    if field_started || !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_owned());
        if !(row.len() == 1 && row[0].is_empty()) {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Err(AppError::ParseError);
    }
    Ok(rows)
}

fn email_shape_valid(raw: &str) -> bool {
    let value = raw.trim();
    if value.is_empty()
        || value
            .chars()
            .any(|character| character.is_whitespace() || matches!(character, '<' | '>' | ',' | ';'))
    {
        return false;
    }
    let mut parts = value.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn preview_email_valid(raw: &str) -> bool {
    let value = raw.trim();
    if let Some((display, rest)) = value.rsplit_once('<') {
        let Some(address) = rest.strip_suffix('>') else {
            return false;
        };
        return !display.contains('<') && email_shape_valid(address.trim());
    }
    email_shape_valid(value)
}

async fn build_staging_report(
    auth: &AuthUser,
    entity_text: &str,
    table: Vec<Vec<String>>,
) -> Result<StagingReportDto, AppError> {
    if !can_preview_import(auth) {
        return Err(AppError::Forbidden);
    }
    if entity_text.trim().is_empty() {
        return Err(AppError::InvalidForm);
    }
    let entity_kind = normalize_import_entity(entity_text)?;
    if table.is_empty() {
        return Err(AppError::ParseError);
    }
    let headers: Vec<String> = table[0]
        .iter()
        .map(|header| header.trim().to_ascii_lowercase())
        .collect();
    if headers.is_empty() || headers.iter().any(String::is_empty) {
        return Err(AppError::ImportValidationFailed);
    }
    let mut seen_headers = HashSet::new();
    if headers.iter().any(|header| !seen_headers.insert(header.clone())) {
        return Err(AppError::ImportValidationFailed);
    }
    let data_rows = &table[1..];
    if data_rows.is_empty() || data_rows.len() > 5000 {
        return Err(AppError::ImportValidationFailed);
    }
    let normalized_rows: Vec<Vec<String>> = data_rows
        .iter()
        .map(|row| {
            (0..headers.len())
                .map(|index| row.get(index).map(|value| value.trim().to_owned()).unwrap_or_default())
                .collect()
        })
        .collect();
    let mut errors: Vec<RowErrorDto> = Vec::new();
    let mut invalid_rows: HashSet<usize> = HashSet::new();
    match entity_kind {
        ImportEntity::Users => {
            let Some(name_index) = headers.iter().position(|header| header == "name") else {
                return Err(AppError::ImportValidationFailed);
            };
            let Some(email_index) = headers.iter().position(|header| header == "email") else {
                return Err(AppError::ImportValidationFailed);
            };
            let role_index = headers.iter().position(|header| header == "role_id");
            let mut seen_emails: HashSet<String> = HashSet::new();
            for (index, row) in normalized_rows.iter().enumerate() {
                let row_number = i64::try_from(index + 2).unwrap_or(i64::MAX);
                let name = row[name_index].trim();
                if name.is_empty() {
                    errors.push(RowErrorDto {
                        row: row_number,
                        column: "name".to_owned(),
                        value: row[name_index].clone(),
                        message: "name is required".to_owned(),
                    });
                    invalid_rows.insert(index);
                }
                let email_raw = row[email_index].trim();
                let email = email_raw.to_ascii_lowercase();
                if !preview_email_valid(email_raw) {
                    errors.push(RowErrorDto {
                        row: row_number,
                        column: "email".to_owned(),
                        value: row[email_index].clone(),
                        message: "email is invalid".to_owned(),
                    });
                    invalid_rows.insert(index);
                } else if !seen_emails.insert(email) {
                    errors.push(RowErrorDto {
                        row: row_number,
                        column: "email".to_owned(),
                        value: row[email_index].clone(),
                        message: "email is duplicated in batch".to_owned(),
                    });
                    invalid_rows.insert(index);
                }
                if let Some(role_index) = role_index {
                    let role = row[role_index].trim().to_ascii_lowercase();
                    if matches!(role.as_str(), "super" | "super_admin") {
                        errors.push(RowErrorDto {
                            row: row_number,
                            column: "role_id".to_owned(),
                            value: row[role_index].clone(),
                            message: "role is not allowed".to_owned(),
                        });
                        invalid_rows.insert(index);
                    }
                }
            }
        }
        ImportEntity::Masters => {
            if headers.len() < 2 {
                return Err(AppError::ImportValidationFailed);
            }
            let key_header = headers[0].clone();
            let mut seen_keys: HashSet<String> = HashSet::new();
            for (index, row) in normalized_rows.iter().enumerate() {
                let row_number = i64::try_from(index + 2).unwrap_or(i64::MAX);
                let key = row[0].trim();
                if key.is_empty() {
                    errors.push(RowErrorDto {
                        row: row_number,
                        column: key_header.clone(),
                        value: row[0].clone(),
                        message: "key is required".to_owned(),
                    });
                    invalid_rows.insert(index);
                } else if !seen_keys.insert(key.to_owned()) {
                    errors.push(RowErrorDto {
                        row: row_number,
                        column: key_header.clone(),
                        value: row[0].clone(),
                        message: "key is duplicated in batch".to_owned(),
                    });
                    invalid_rows.insert(index);
                }
            }
        }
    }
    let preview_data: Vec<BTreeMap<String, String>> = normalized_rows
        .iter()
        .take(100)
        .map(|row| {
            headers
                .iter()
                .cloned()
                .zip(row.iter().cloned())
                .collect::<BTreeMap<_, _>>()
        })
        .collect();
    let total_rows = i64::try_from(normalized_rows.len()).unwrap_or(i64::MAX);
    let invalid_count = i64::try_from(invalid_rows.len()).unwrap_or(i64::MAX);
    Ok(StagingReportDto {
        entity: entity_text.trim().to_ascii_lowercase(),
        total_rows,
        valid_rows: (total_rows - invalid_count).max(0),
        invalid_rows: invalid_count,
        warnings: 0,
        headers,
        errors,
        preview_data,
    })
}

pub async fn preview_staging_from_json(
    auth: &AuthUser,
    request: StagingPreviewRequest,
) -> Result<StagingReportDto, AppError> {
    if !can_preview_import(auth) {
        return Err(AppError::Forbidden);
    }
    let entity = request.entity.unwrap_or_default().trim().to_ascii_lowercase();
    if entity.is_empty() {
        return Err(AppError::InvalidForm);
    }
    if let Some(rows) = request.rows.filter(|rows| !rows.is_empty()) {
        return build_staging_report(auth, &entity, rows).await;
    }
    let raw = request.raw_csv.unwrap_or_default();
    if raw.trim().is_empty() {
        return Err(AppError::DataRequired);
    }
    let table = parse_csv(&raw)?;
    build_staging_report(auth, &entity, table).await
}

pub async fn preview_staging_from_csv(
    auth: &AuthUser,
    entity_raw: &str,
    raw_csv: &str,
) -> Result<StagingReportDto, AppError> {
    let entity = entity_raw.trim().to_ascii_lowercase();
    if entity.is_empty() {
        return Err(AppError::InvalidForm);
    }
    if !can_preview_import(auth) {
        return Err(AppError::Forbidden);
    }
    let table = parse_csv(raw_csv)?;
    build_staging_report(auth, &entity, table).await
}

struct ParsedUserRow {
    name: String,
    email: String,
    role_id: String,
}

pub async fn commit_staging(auth: &AuthUser, raw_body: &[u8]) -> Result<BulkCommitResultDto, AppError> {
    if ensure_governance_role(auth, false).await.is_err() {
        return Err(AppError::Forbidden);
    }
    let request: BulkCommitRequestDto = serde_json::from_slice(raw_body).map_err(|_| AppError::InvalidJson)?;
    if request.auto_account == Some(true) {
        return Err(AppError::CommitFailed);
    }
    let workspace_id = auth.workspace_id;
    let entity_text = request
        .entity
        .as_deref()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let entity_kind = match entity_text.as_str() {
        "users" | "user" | "staf" => ImportEntity::Users,
        "masters" | "master" | "masterdata" => ImportEntity::Masters,
        _ => return Err(AppError::CommitFailed),
    };
    let rows = request.rows.unwrap_or_default();
    if rows.is_empty() || rows.len() > 5000 {
        return Err(AppError::CommitFailed);
    }
    let row_count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
    match entity_kind {
        ImportEntity::Users => {
            let mut parsed_rows: Vec<ParsedUserRow> = Vec::with_capacity(rows.len());
            let mut seen_emails: HashSet<String> = HashSet::new();
            for row in &rows {
                let Some(Value::String(name_raw)) = row.get("name") else {
                    return Err(AppError::CommitFailed);
                };
                let Some(Value::String(email_raw)) = row.get("email") else {
                    return Err(AppError::CommitFailed);
                };
                let name = name_raw.trim().to_owned();
                if name.is_empty() {
                    return Err(AppError::CommitFailed);
                }
                let email = email_raw.trim().to_ascii_lowercase();
                if !email_shape_valid(&email) || !seen_emails.insert(email.clone()) {
                    return Err(AppError::CommitFailed);
                }
                let role_id = match row.get("role_id") {
                    None | Some(Value::Null) => "content_editor".to_owned(),
                    Some(Value::String(raw)) => {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            "content_editor".to_owned()
                        } else {
                            trimmed.to_owned()
                        }
                    }
                    Some(_) => return Err(AppError::CommitFailed),
                };
                let role_lower = role_id.to_ascii_lowercase();
                if matches!(role_lower.as_str(), "super" | "super_admin") {
                    return Err(AppError::Forbidden);
                }
                let exists: Option<String> = db::query!(
                    "SELECT id FROM roles
                     WHERE id = {role_id} AND (workspace_id = {workspace_id} OR workspace_id IS NULL)
                     LIMIT 1"
                )
                .select_one_as::<String>()
                .await
                .map_err(|_| AppError::CommitFailed)?;
                if exists.is_none() {
                    return Err(AppError::CommitFailed);
                }
                parsed_rows.push(ParsedUserRow { name, email, role_id });
            }
            let emails: Vec<String> = parsed_rows.iter().map(|row| row.email.clone()).collect();
            let actor_id = auth.id;
            let outcome: Result<Result<i64, AppError>, laravel::Error> = db::transaction(async |_| {
                let existing: Vec<String> =
                    db::query!("SELECT lower(email) AS email FROM users WHERE lower(email) IN ({...emails})")
                        .select_as::<String>()
                        .await?;
                if !existing.is_empty() {
                    return Ok(Err(AppError::CommitFailed));
                }
                for row in &parsed_rows {
                    let user_id = laravel::str::uuid7();
                    let name = &row.name;
                    let email = &row.email;
                    let role_id = &row.role_id;
                    let inserted = db::query!(
                        "INSERT INTO users (id, email, name, is_active, created_at, updated_at)
                         VALUES ({user_id}, {email}, {name}, true, now(), now())"
                    )
                    .insert()
                    .await;
                    if inserted.is_err() {
                        return Ok(Err(AppError::CommitFailed));
                    }
                    let membership = db::query!(
                        "INSERT INTO memberships (workspace_id, user_id, role_id, is_active, joined_at)
                         VALUES ({workspace_id}, {user_id}, {role_id}, true, now())"
                    )
                    .insert()
                    .await;
                    if membership.is_err() {
                        return Ok(Err(AppError::CommitFailed));
                    }
                }
                if audit::record_event(
                    workspace_id,
                    Some(actor_id),
                    "bulk_import_committed",
                    "workspace",
                    &workspace_id.to_string(),
                    json!({
                        "entity": "users",
                        "imported": row_count,
                        "created": row_count,
                        "updated": 0,
                        "skipped": 0,
                    }),
                )
                .await
                .is_err()
                {
                    return Ok(Err(AppError::CommitFailed));
                }
                Ok(Ok(row_count))
            })
            .await;
            let count = outcome.map_err(|error| {
                tracing::error!(%error, "bulk user import transaction failed");
                AppError::CommitFailed
            })??;
            Ok(BulkCommitResultDto {
                entity: "users".to_owned(),
                imported: count,
                updated: 0,
                created: count,
                skipped: 0,
            })
        }
        ImportEntity::Masters => {
            if !auth.has_permission(PERM_MASTER) {
                return Err(AppError::Forbidden);
            }
            let master_enabled = workspace_settings::is_feature_enabled(workspace_id, "master")
                .await
                .map_err(|_| AppError::CommitFailed)?;
            if !master_enabled {
                return Err(AppError::Forbidden);
            }
            let project_raw = request.project_id.unwrap_or_default();
            let project_id = Uuid::parse_str(project_raw.trim())
                .ok()
                .filter(|id| !id.is_nil())
                .ok_or(AppError::CommitFailed)?;
            #[derive(db::FromRow)]
            struct ProjectRow {
                is_archived: bool,
            }
            let project: Option<ProjectRow> = db::query!(
                "SELECT is_archived FROM projects WHERE id = {project_id} AND workspace_id = {workspace_id}"
            )
            .select_one_as::<ProjectRow>()
            .await
            .map_err(|_| AppError::CommitFailed)?;
            let Some(project) = project else {
                return Err(AppError::CommitFailed);
            };
            if project.is_archived || !auth.can_access_project(project_id) {
                return Err(AppError::Forbidden);
            }
            let title = request.title.as_deref().map(str::trim).unwrap_or_default().to_owned();
            if title.is_empty() {
                return Err(AppError::CommitFailed);
            }
            let columns: Vec<String> = match request.columns {
                Some(columns) if !columns.is_empty() => {
                    let mut seen = HashSet::new();
                    let mut cleaned = Vec::new();
                    for column in columns {
                        let trimmed = column.trim().to_owned();
                        if trimmed.is_empty() || !seen.insert(trimmed.clone()) {
                            return Err(AppError::CommitFailed);
                        }
                        cleaned.push(trimmed);
                    }
                    cleaned
                }
                _ => rows[0].keys().cloned().collect(),
            };
            if columns.is_empty() {
                return Err(AppError::CommitFailed);
            }
            let key_column = request
                .key_column
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| columns[0].clone());
            if !columns.contains(&key_column) {
                return Err(AppError::CommitFailed);
            }
            let mut dataset_rows: Vec<BTreeMap<String, String>> = Vec::with_capacity(rows.len());
            for row in &rows {
                let mut mapped = BTreeMap::new();
                for column in &columns {
                    let Some(Value::String(value)) = row.get(column) else {
                        return Err(AppError::CommitFailed);
                    };
                    mapped.insert(column.clone(), value.clone());
                }
                dataset_rows.push(mapped);
            }
            let created = master_data::create_dataset(
                auth,
                CreateDatasetInput {
                    project_id: Some(project_id),
                    title: title.clone(),
                    description: String::new(),
                    key_column,
                    columns,
                    rows: dataset_rows,
                },
            )
            .await;
            let created = match created {
                Ok(dataset) => dataset,
                Err(AppError::Forbidden) => return Err(AppError::Forbidden),
                Err(_) => return Err(AppError::CommitFailed),
            };
            let _ = audit::record_event(
                workspace_id,
                Some(auth.id),
                "bulk_import_committed",
                "workspace",
                &workspace_id.to_string(),
                json!({
                    "entity": "masters",
                    "dataset_id": created.dataset.id.to_string(),
                    "title": title,
                    "imported": row_count,
                    "created": 1,
                    "updated": 0,
                    "skipped": 0,
                }),
            )
            .await;
            Ok(BulkCommitResultDto {
                entity: "masters".to_owned(),
                imported: row_count,
                updated: 0,
                created: 1,
                skipped: 0,
            })
        }
    }
}

pub async fn factory_reset(auth: &AuthUser, raw_body: &[u8]) -> Result<FactoryResetResponseDto, AppError> {
    ensure_governance_role(auth, true).await?;
    let request: FactoryResetRequest = serde_json::from_slice(raw_body).map_err(|_| AppError::InvalidJson)?;
    let phrase = request.phrase.unwrap_or_default();
    let phrase = phrase.trim();
    if !matches!(phrase, "RESET MY WORKSPACE DATA" | "FACTORY RESET") {
        return Err(AppError::PhraseMismatch);
    }
    let password = request.password.unwrap_or_default();
    let user_id = auth.id;
    let password_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as::<String>()
            .await
            .map_err(|_| AppError::ResetFailed)?;
    let Some(password_hash) = password_hash else {
        return Err(AppError::InvalidPassword);
    };
    if !laravel::hash::check(&password, &password_hash).await {
        return Err(AppError::InvalidPassword);
    }
    let workspace_id = auth.workspace_id;
    let actor_id = auth.id;
    let outcome: Result<Result<(), AppError>, laravel::Error> = db::transaction(async |_| {
        db::query!(
            "DELETE FROM sessions WHERE user_id IN (
                SELECT user_id FROM memberships WHERE workspace_id = {workspace_id}
            )"
        )
        .delete()
        .await?;
        db::query!("DELETE FROM api_tokens WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM email_outbox WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM governance_snapshots WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM issued_documents WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM document_templates WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM submissions WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM assets WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM datasets WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM option_lists WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM report_grants WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM sample_data_items WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM library_assets WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM microsites WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM visitor_sessions WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM maintenance_states WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM workspace_invitations WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM workspace_notification_settings WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM workspace_features WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM project_memberships WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM projects WHERE workspace_id = {workspace_id}")
            .delete()
            .await?;
        db::query!("DELETE FROM memberships WHERE workspace_id = {workspace_id} AND user_id <> {actor_id}")
            .delete()
            .await?;
        let general_project_id = laravel::str::uuid7();
        let project_name = "General";
        let project_description = "";
        let project_color = "#10b981";
        db::query!(
            "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
             VALUES ({general_project_id}, {workspace_id}, {project_name}, {project_description},
                     {project_color}, false, now(), now())"
        )
        .insert()
        .await?;
        db::query!(
            "INSERT INTO project_memberships (project_id, user_id, workspace_id, assigned_at)
             VALUES ({general_project_id}, {actor_id}, {workspace_id}, now())
             ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;
        if audit::record_event(
            workspace_id,
            Some(actor_id),
            "factory_reset_executed",
            "workspace",
            &workspace_id.to_string(),
            json!({
                "general_project_id": general_project_id.to_string(),
                "general_project_name": project_name,
            }),
        )
        .await
        .is_err()
        {
            return Ok(Err(AppError::ResetFailed));
        }
        Ok(Ok(()))
    })
    .await;
    outcome.map_err(|error| {
        tracing::error!(%error, "factory reset transaction failed");
        AppError::ResetFailed
    })??;
    Ok(FactoryResetResponseDto {
        success: true,
        message: "Workspace successfully reset to pristine factory state".to_owned(),
    })
}
