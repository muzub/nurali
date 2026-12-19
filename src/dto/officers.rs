use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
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

#[laravel::query]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct OfficersKpiQuery {
    pub kind: Option<String>,
    pub search: Option<String>,
    pub only_on_duty: Option<String>,
    pub on_duty: Option<String>,
    pub active_only: Option<String>,
    pub only_active: Option<String>,
    pub project_id: Option<String>,
    pub asset_id: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClaimResultDto {
    pub success: bool,
    pub submission_id: Uuid,
    pub assigned_officer_id: String,
    pub assigned_officer_name: String,
    pub assigned_officer_email: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OfficerKpiDto {
    pub id: String,
    pub display_name: String,
    pub role_label: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    pub on_duty: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duty_schedule: Option<String>,
    pub assigned_pages: Vec<String>,
    pub assigned_page_ids: Vec<String>,
    pub total_assigned: i64,
    pub active_queue: i64,
    pub resolved_count: i64,
    pub total_reviews: i64,
    pub messages_sent: i64,
    pub total_chat_messages: i64,
    pub status_breakdown: BTreeMap<String, i64>,
    pub clarifications_sent: i64,
    pub clarifications_replied: i64,
    pub links_issued: i64,
    pub links_opened: i64,
    pub median_first_action_minutes: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_first_response_minutes: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avg_resolution_minutes: Option<f64>,
    pub sla_breached_count: i64,
    pub sla_breaches: i64,
    pub sla_compliance_rate: f64,
    pub active_within_range: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_active_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_activity_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OfficersKpiReportDto {
    pub scope: String,
    pub date_from: String,
    pub date_to: String,
    pub total_officers: i64,
    pub active_officers: i64,
    pub internal_officers: i64,
    pub external_officers: i64,
    pub on_duty_now: i64,
    pub total_queue_active: i64,
    pub total_resolved: i64,
    pub overall_sla_compliance: f64,
    pub officers: Vec<OfficerKpiDto>,
}
