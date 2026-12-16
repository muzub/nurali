use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportJobDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Uuid>,
    pub asset_id: Uuid,
    pub requester_id: Uuid,
    pub format: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_token: Option<String>,
    pub file_name: String,
    pub file_size: i64,
    pub row_count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportJobResponseDto {
    pub job: ExportJobDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExportJobListDto {
    pub jobs: Vec<ExportJobDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ExportJobRequest {
    pub format: Option<String>,
    #[serde(alias = "statusFilter")]
    pub status_filter: Option<String>,
    #[serde(alias = "dateFrom")]
    pub date_from: Option<String>,
    #[serde(alias = "dateTo")]
    pub date_to: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CreateExportJobWebRequest {
    pub asset_id: Option<Uuid>,
    pub format: Option<String>,
    #[serde(alias = "statusFilter")]
    pub status_filter: Option<String>,
    #[serde(alias = "dateFrom")]
    pub date_from: Option<String>,
    #[serde(alias = "dateTo")]
    pub date_to: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportJobInput {
    pub format: Option<String>,
    pub status_filter: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}

impl From<ExportJobRequest> for ExportJobInput {
    fn from(value: ExportJobRequest) -> Self {
        Self {
            format: value.format,
            status_filter: value.status_filter,
            date_from: value.date_from,
            date_to: value.date_to,
        }
    }
}

impl From<CreateExportJobWebRequest> for ExportJobInput {
    fn from(value: CreateExportJobWebRequest) -> Self {
        Self {
            format: value.format,
            status_filter: value.status_filter,
            date_from: value.date_from,
            date_to: value.date_to,
        }
    }
}

#[laravel::query]
pub struct ExportSubmissionsQuery {
    pub format: Option<String>,
}

#[laravel::query]
pub struct ReportsPageQuery {
    pub page: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportAbilitiesDto {
    pub export: bool,
    pub sensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportDownloadDto {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
}
