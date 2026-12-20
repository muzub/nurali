use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::dto::shortlinks::AssetDto;

/// Distinguishes an omitted field (`None`, keep the stored value) from an explicit JSON
/// `null` (`Some(None)`, clear the stored value).
fn deserialize_present_nullable_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChoiceDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct FieldDto {
    pub id: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub label: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub options: Vec<ChoiceDto>,
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default)]
    pub default_value: String,
    /// Optional master-data lookup binding. Stored on the field snapshot and used by
    /// `GET /api/v1/datasets/page-links` and the dataset archive usage check.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "masterId")]
    pub master_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "masterVersion")]
    pub master_version: Option<i32>,
    #[serde(default, skip_serializing_if = "String::is_empty", alias = "keyColumn")]
    pub key_column: String,
    #[serde(default, skip_serializing_if = "String::is_empty", alias = "lookupField")]
    pub lookup_field: String,
    #[serde(default, skip_serializing_if = "String::is_empty", alias = "lookupColumn")]
    pub lookup_column: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharedReportSettingsDto {
    pub enabled: bool,
    pub id_scoped: bool,
    pub protected: bool,
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<String>,
    pub visible_fields: Vec<String>,
    pub allow_export: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewCriterionDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, alias = "fieldIds", skip_serializing_if = "Vec::is_empty")]
    pub field_ids: Vec<String>,
    #[serde(default, alias = "allowNotApplicable", skip_serializing_if = "Option::is_none")]
    pub allow_not_applicable: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SharedReportSettingsInput {
    pub enabled: Option<bool>,
    pub id_scoped: Option<bool>,
    pub protected: Option<bool>,
    pub password: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_string")]
    pub start_at: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_string")]
    pub end_at: Option<Option<String>>,
    pub visible_fields: Option<Vec<String>>,
    pub allow_export: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PageOfficerDto {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "userId")]
    pub user_id: Option<String>,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(alias = "startTime")]
    pub start_time: String,
    #[serde(alias = "endTime")]
    pub end_time: String,
    #[serde(default)]
    pub days: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub active: bool,
}

impl Default for PageOfficerDto {
    fn default() -> Self {
        Self {
            id: String::new(),
            user_id: None,
            email: String::new(),
            name: None,
            role: None,
            start_time: String::new(),
            end_time: String::new(),
            days: Vec::new(),
            notes: None,
            active: true,
        }
    }
}

fn default_assignment_mode() -> String {
    "broadcast".to_owned()
}

fn default_sla_hours() -> i64 {
    24
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageSettingsDto {
    pub locale: String,
    pub collect_responses: bool,
    pub allow_manual: bool,
    pub receipt: bool,
    pub approval: bool,
    pub protected: bool,
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<String>,
    pub unique_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_field_id: Option<String>,
    pub ticket: bool,
    pub show_tracking_stages: bool,
    pub result_mode: String,
    #[serde(default)]
    pub checkin_pin_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_expires: Option<String>,
    pub shared_report: SharedReportSettingsDto,
    #[serde(default)]
    pub review_criteria: Vec<ReviewCriterionDto>,
    #[serde(default)]
    pub enable_quick_actions: bool,
    #[serde(default)]
    pub require_ui_sign_in: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub google_allowed_domains: Option<String>,
    #[serde(default)]
    pub officers: Vec<PageOfficerDto>,
    #[serde(default)]
    pub notify_officers: bool,
    #[serde(default)]
    pub notify_only_on_duty: bool,
    #[serde(default = "default_assignment_mode")]
    pub assignment_mode: String,
    #[serde(default)]
    pub enable_sla_tracking: bool,
    #[serde(default = "default_sla_hours")]
    pub sla_hours: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escalate_to_email: Option<String>,
    #[serde(default)]
    pub escalation_timeout_hours: i64,
    #[serde(default)]
    pub html_collect: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html_source: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub html_fields: Vec<crate::dto::html_sandbox::HtmlFieldInfoDto>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PageSettingsInput {
    pub locale: Option<String>,
    pub collect_responses: Option<bool>,
    pub allow_manual: Option<bool>,
    pub receipt: Option<bool>,
    pub approval: Option<bool>,
    pub protected: Option<bool>,
    pub password: Option<String>,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub unique_key: Option<bool>,
    pub unique_field_id: Option<String>,
    pub ticket: Option<bool>,
    pub show_tracking_stages: Option<bool>,
    pub result_mode: Option<String>,
    pub checkin_pin: Option<String>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_string")]
    pub pin_expires: Option<Option<String>>,
    pub shared_report: Option<SharedReportSettingsInput>,
    pub review_criteria: Option<Vec<ReviewCriterionDto>>,
    pub enable_quick_actions: Option<bool>,
    pub require_ui_sign_in: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_present_nullable_string")]
    pub google_allowed_domains: Option<Option<String>>,
    pub officers: Option<Vec<PageOfficerDto>>,
    pub notify_officers: Option<bool>,
    pub notify_only_on_duty: Option<bool>,
    pub assignment_mode: Option<String>,
    pub enable_sla_tracking: Option<bool>,
    pub sla_hours: Option<i64>,
    pub escalate_to_email: Option<String>,
    pub escalation_timeout_hours: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageDraftDto {
    pub asset_id: Uuid,
    pub fields: Vec<FieldDto>,
    pub settings: PageSettingsDto,
    pub revision: i32,
    pub updated_by: Option<Uuid>,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageDetailDto {
    pub asset: AssetDto,
    pub draft: PageDraftDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageListDto {
    pub pages: Vec<AssetDto>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PageInitialDraft {
    pub fields: Option<Vec<FieldDto>>,
    pub settings: Option<PageSettingsInput>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct CreatePageRequest {
    pub project_id: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub initial_draft: Option<PageInitialDraft>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UpdatePageDraftRequest {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub fields: Option<Vec<FieldDto>>,
    pub settings: Option<PageSettingsInput>,
}

#[derive(Debug, Clone, Default)]
pub struct PageInitialDraftInput {
    pub fields: Option<Vec<FieldDto>>,
    pub settings: Option<PageSettingsInput>,
}

#[derive(Debug, Clone, Default)]
pub struct CreatePageInput {
    pub project_id: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub initial_draft: Option<PageInitialDraftInput>,
}

impl From<PageInitialDraft> for PageInitialDraftInput {
    fn from(value: PageInitialDraft) -> Self {
        Self {
            fields: value.fields,
            settings: value.settings,
        }
    }
}

impl From<CreatePageRequest> for CreatePageInput {
    fn from(value: CreatePageRequest) -> Self {
        Self {
            project_id: value.project_id,
            title: value.title,
            description: value.description,
            slug: value.slug,
            initial_draft: value.initial_draft.map(PageInitialDraftInput::from),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct UpdatePageDraftInput {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub fields: Option<Vec<FieldDto>>,
    pub settings: Option<PageSettingsInput>,
}

impl From<UpdatePageDraftRequest> for UpdatePageDraftInput {
    fn from(value: UpdatePageDraftRequest) -> Self {
        Self {
            expected_revision: value.expected_revision,
            title: value.title,
            description: value.description,
            slug: value.slug,
            fields: value.fields,
            settings: value.settings,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicPageSettingsDto {
    pub locale: String,
    pub collect_responses: bool,
    pub allow_manual: bool,
    pub receipt: bool,
    pub approval: bool,
    pub protected: bool,
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_at: Option<String>,
    pub unique_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_field_id: Option<String>,
    pub ticket: bool,
    pub show_tracking_stages: bool,
    pub result_mode: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicPageHtmlDto {
    pub file_name: String,
    pub source: String,
    pub fields: Vec<crate::dto::html_sandbox::HtmlFieldInfoDto>,
    pub collect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicPageDto {
    pub asset_id: Uuid,
    #[serde(rename = "type")]
    pub asset_type: String,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub version: i32,
    pub color: String,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<FieldDto>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<PublicPageHtmlDto>,
    pub settings: PublicPageSettingsDto,
    #[serde(default)]
    pub require_ui_sign_in: bool,
    #[serde(default)]
    pub visitor_signed_in: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visitor_email: Option<String>,
    #[serde(default)]
    pub visitor_sign_in_configured: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockPageRequest {
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockPageResponse {
    pub page: PublicPageDto,
    pub unlock_token: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct SubmitRequest {
    pub expected_version: Option<i32>,
    #[serde(default)]
    pub answers: BTreeMap<String, serde_json::Value>,
    pub unlock_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReceiptDto {
    pub submission_id: Uuid,
    pub receipt_number: String,
    pub submitted_at: Timestamp,
    pub status: String,
    pub status_label: String,
    pub status_category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmitResponseDto {
    pub success: bool,
    pub receipt: ReceiptDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubmissionAnswerDto {
    pub field_id: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub label: String,
    pub value: serde_json::Value,
    #[serde(default)]
    pub pin_protected: bool,
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubmissionDto {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Uuid,
    pub version: i32,
    pub status: String,
    pub review_stage: String,
    pub review_revision: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_reason: Option<String>,
    pub receipt_number: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_key_value: Option<String>,
    pub answers: BTreeMap<String, SubmissionAnswerDto>,
    pub client_ip: String,
    pub user_agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_elapsed_minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_remaining_minutes: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_due_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sla_should_escalate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_sla: Option<crate::dto::ticket_sla::TicketSlaDto>,
    pub is_sample: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(default)]
    pub has_ticket: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_in_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket_revoked_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anonymized_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<SubmissionNoteDto>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_state: Option<crate::dto::clarifications::ReviewStateDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notifications: Option<Vec<crate::dto::officers::ReviewNotificationDto>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddNoteRequest {
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubmissionNoteDto {
    pub id: Uuid,
    pub submission_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_id: Option<Uuid>,
    pub author_name: String,
    pub note: String,
    pub audience: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AddNoteResponse {
    pub note: SubmissionNoteDto,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnonymizeRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnonymizeResponseDto {
    pub success: bool,
    pub submission: SubmissionDto,
    pub anonymized_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubmissionListDto {
    pub submissions: Vec<SubmissionDto>,
    pub page: i64,
    pub limit: i64,
    pub total: i64,
    pub total_pages: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewCheckInput {
    #[serde(default)]
    pub criterion_id: Option<String>,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub evidence: Option<Vec<String>>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ReviewActionRequest {
    pub action: Option<String>,
    pub expected_revision: Option<i64>,
    pub reason: Option<String>,
    pub acknowledge_impact: Option<bool>,
    pub checks: Option<Vec<ReviewCheckInput>>,
}

#[derive(Debug, Clone, Default)]
pub struct ReviewActionInput {
    pub action: Option<String>,
    pub expected_revision: Option<i64>,
    pub reason: Option<String>,
    pub acknowledge_impact: Option<bool>,
    pub checks: Option<Vec<ReviewCheckInput>>,
}

impl From<ReviewActionRequest> for ReviewActionInput {
    fn from(value: ReviewActionRequest) -> Self {
        Self {
            action: value.action,
            expected_revision: value.expected_revision,
            reason: value.reason,
            acknowledge_impact: value.acknowledge_impact,
            checks: value.checks,
        }
    }
}

#[laravel::query]
pub struct SubmissionListQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub status: Option<String>,
}

#[laravel::query]
pub struct ResponsesPageQuery {
    pub page: Option<String>,
    pub asset: Option<String>,
    pub submission: Option<String>,
    pub page_no: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageAbilitiesDto {
    pub create: bool,
    pub edit: bool,
    pub publish: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResponseAbilitiesDto {
    pub review: bool,
    pub decide: bool,
}
