use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PageReadinessRequest {
    #[serde(alias = "expectedRevision", alias = "expected_revision")]
    pub expected_revision: Option<i64>,
    #[serde(alias = "fingerprint", alias = "expectedFingerprint")]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReadinessIssueDto {
    pub code: String,
    pub severity: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    pub fix_target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageReadinessDto {
    pub revision: i32,
    pub status: String,
    pub fingerprint: String,
    pub checked_at: Timestamp,
    pub issues: Vec<ReadinessIssueDto>,
}
