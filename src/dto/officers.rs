use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewAssigneeDto {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub phone: String,
    pub role_label: String,
    pub active_queue: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub officer_id: Option<String>,
    pub on_duty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EligibleAssigneesDto {
    pub assignees: Vec<ReviewAssigneeDto>,
}

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EligibleAssigneesQuery {
    pub asset_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BulkReassignRequest {
    pub asset_id: Option<String>,
    pub from_officer_id: Option<String>,
    pub submission_ids: Option<Vec<String>>,
    pub to_user_id: Option<String>,
    pub reason: Option<String>,
    pub notify_assignee: Option<bool>,
    pub post_to_team_chat: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewNotificationDto {
    pub recipient: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BulkReassignResultDto {
    pub reassigned_count: i64,
    pub skipped_count: i64,
    pub target: ReviewAssigneeDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Vec<ReviewNotificationDto>>,
}
