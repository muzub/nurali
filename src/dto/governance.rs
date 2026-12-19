use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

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
