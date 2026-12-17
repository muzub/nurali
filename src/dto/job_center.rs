use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobDto {
    pub kind: String,
    pub id: Uuid,
    pub status: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<Uuid>,
    pub resource_type: String,
    pub attempts: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub steps_done: i32,
    pub steps_total: i32,
    pub actions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobPageDto {
    pub items: Vec<JobDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub sheets_jobs_available: bool,
}

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobListQuery {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub project_id: Option<String>,
    pub from: Option<String>,
    pub until: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OperationsQuery {
    pub kind: Option<String>,
    pub status: Option<String>,
    pub project_id: Option<String>,
    pub from: Option<String>,
    pub until: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

impl From<OperationsQuery> for JobListQuery {
    fn from(value: OperationsQuery) -> Self {
        Self {
            kind: value.kind,
            status: value.status,
            project_id: value.project_id,
            from: value.from,
            until: value.until,
            cursor: value.cursor,
            limit: value.limit,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct JobActionRequest {
    pub expected_updated_at: Option<Timestamp>,
    pub confirm_duplicate_delivery: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobFiltersDto {
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub until: Option<String>,
    pub limit: i64,
}
