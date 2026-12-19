use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotMetaDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator_name: Option<String>,
    pub kind: String,
    pub format: String,
    pub filename: String,
    pub size_bytes: i64,
    pub table_count: i64,
    pub record_count: i64,
    pub sha256: String,
    pub status: String,
    pub notes: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotStatusDto {
    pub database_engine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_snapshot_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_snapshot_meta: Option<SnapshotMetaDto>,
    pub scheduled_enabled: bool,
    pub schedule_cron: String,
    pub next_scheduled_at: Timestamp,
    pub backup_retention_days: i64,
    pub health: String,
    pub recent_snapshots: Vec<SnapshotMetaDto>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TriggerSnapshotRequest {
    pub kind: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SnapshotDownload {
    pub filename: String,
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct StagingPreviewRequest {
    pub entity: Option<String>,
    pub rows: Option<Vec<Vec<String>>>,
    pub raw_csv: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RowErrorDto {
    pub row: i64,
    pub column: String,
    pub value: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StagingReportDto {
    pub entity: String,
    pub total_rows: i64,
    pub valid_rows: i64,
    pub invalid_rows: i64,
    pub warnings: i64,
    pub headers: Vec<String>,
    pub errors: Vec<RowErrorDto>,
    pub preview_data: Vec<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct BulkCommitRequestDto {
    pub project_id: Option<String>,
    pub title: Option<String>,
    pub key_column: Option<String>,
    pub columns: Option<Vec<String>>,
    pub entity: Option<String>,
    pub auto_account: Option<bool>,
    pub rows: Option<Vec<BTreeMap<String, Value>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BulkCommitResultDto {
    pub entity: String,
    pub imported: i64,
    pub updated: i64,
    pub created: i64,
    pub skipped: i64,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct FactoryResetRequest {
    pub password: Option<String>,
    pub phrase: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FactoryResetResponseDto {
    pub success: bool,
    pub message: String,
}
