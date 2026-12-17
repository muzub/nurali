use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct BackupCountsDto {
    pub projects: i64,
    pub datasets: i64,
    pub option_lists: i64,
    pub assets: i64,
    pub submissions: i64,
    pub document_templates: i64,
    pub features: i64,
    pub message_templates: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupSummaryDto {
    pub schema_version: u32,
    pub exported_at: Timestamp,
    pub workspace_name: String,
    pub counts: BackupCountsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupPreviewDto {
    pub summary: BackupSummaryDto,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreBackupResultDto {
    pub restored: bool,
    pub summary: BackupSummaryDto,
}
