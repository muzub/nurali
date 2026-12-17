use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::dto::pages::SharedReportSettingsDto;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharedReportMetaSettingsDto {
    pub enabled: bool,
    pub id_scoped: bool,
    pub protected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<String>,
    pub visible_fields: Vec<String>,
    pub allow_export: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharedReportMetaDto {
    pub asset_id: Uuid,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub settings: SharedReportMetaSettingsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FieldMetricDto {
    pub field_id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub total_answers: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_counts: Option<BTreeMap<String, i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating_average: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectedRecordDto {
    pub id: String,
    pub receipt: String,
    pub submitted_at: Timestamp,
    pub answers: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SharedReportDto {
    pub asset_id: Uuid,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub total_submissions: i64,
    pub metrics: BTreeMap<String, FieldMetricDto>,
    pub records: Vec<ProjectedRecordDto>,
    pub settings: SharedReportSettingsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportGrantDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Uuid,
    pub expires_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateReportGrantResponse {
    pub token: String,
    pub grant: ReportGrantDto,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UnlockReportRequest {
    pub password: String,
    pub grant: Option<String>,
    pub identity: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PublicReportExportRequest {
    pub password: Option<String>,
    pub grant: Option<String>,
    pub format: String,
    #[serde(alias = "dateFrom")]
    pub date_from: Option<String>,
    #[serde(alias = "dateTo")]
    pub date_to: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CreateReportGrantRequest {
    #[serde(alias = "submissionId")]
    pub submission_id: Option<String>,
    #[serde(alias = "expiresInMinutes")]
    pub expires_in_minutes: Option<i64>,
}

#[laravel::query]
pub struct PublicReportDataQuery {
    pub password: Option<String>,
    pub grant: Option<String>,
}
