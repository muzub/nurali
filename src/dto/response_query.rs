use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryOptionDto {
    pub value: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct QuerySearchInput {
    pub text: Option<String>,
    pub field: Option<String>,
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct QueryDateRangeInput {
    pub field: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct QueryFilterInput {
    pub field: Option<String>,
    pub operator: Option<String>,
    pub values: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct QuerySortInput {
    pub field: Option<String>,
    pub direction: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct QueryComparisonInput {
    pub date: Option<QueryDateRangeInput>,
    pub versions: Option<Vec<i32>>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ResponseQueryRequest {
    pub search: Option<QuerySearchInput>,
    pub date: Option<QueryDateRangeInput>,
    pub filters: Option<Vec<QueryFilterInput>>,
    pub sort: Option<Vec<QuerySortInput>>,
    pub page: Option<i64>,
    pub limit: Option<i64>,
    pub time_field: Option<String>,
    pub option_field: Option<String>,
    pub option_search: Option<String>,
    pub option_offset: Option<i64>,
    pub versions: Option<Vec<i32>>,
    pub review_status: Option<String>,
    pub review_category: Option<String>,
    pub review_queue: Option<String>,
    pub assigned_to: Option<String>,
    pub export_columns: Option<Vec<String>>,
    pub comparison: Option<QueryComparisonInput>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryColumnDto {
    pub key: String,
    pub field_id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub versions: Vec<i32>,
    pub sensitive: bool,
    pub searchable: bool,
    pub sortable: bool,
    pub operators: Vec<String>,
    pub filter_mode: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<QueryOptionDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct QueryCellDto {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct QueryRowDto {
    pub id: Uuid,
    pub receipt: String,
    pub submitted_at: Timestamp,
    pub version: i32,
    pub review_revision: i64,
    pub review_applicable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_status: Option<String>,
    pub review_stage: String,
    pub review_label: String,
    pub review_category: String,
    pub review_actions_allowed: bool,
    pub review_policy_unknown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_officer_email: Option<String>,
    pub is_sample: bool,
    pub cells: BTreeMap<String, QueryCellDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryFacetDto {
    pub field: String,
    pub mode: String,
    pub options: Vec<QueryOptionDto>,
    pub has_more: bool,
    pub offset: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryFieldSummaryDto {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub precision: i64,
    pub eligible_n: i64,
    pub answered_n: i64,
    pub missing_n: i64,
    pub invalid_n: i64,
    pub not_applicable_n: i64,
    pub not_present_n: i64,
    pub unknown_eligibility_n: i64,
    pub unknown_timezone_n: i64,
    pub unverified_lookup_n: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub distribution: Vec<QueryOptionDto>,
    pub distribution_truncated: bool,
    pub other_selections_n: i64,
    #[serde(default)]
    pub unlisted_selections_n: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mean: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub median: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sum: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryBucketDto {
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryNarrativeDto {
    pub template: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub base_n: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryResolvedDateRangeDto {
    pub field: String,
    pub from: String,
    pub to: String,
    pub timezone: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryComparisonOptionEffectDto {
    pub value: String,
    pub label: String,
    pub current_count: i64,
    pub comparison_count: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_rate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison_rate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difference_points: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_risk: Option<String>,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryComparisonEffectDto {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub current_base_n: i64,
    pub comparison_base_n: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_mean: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison_mean: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pooled_mean: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mean_difference: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<QueryComparisonOptionEffectDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options_truncated: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct QueryComparisonResultDto {
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub total: i64,
    pub date: QueryResolvedDateRangeDto,
    pub versions: Vec<i32>,
    pub field_summaries: Vec<QueryFieldSummaryDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<QueryComparisonEffectDto>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ResponseQueryResultDto {
    pub policy_version: String,
    pub generated_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub search_active: bool,
    pub available_versions: Vec<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<QueryComparisonResultDto>,
    pub has_approval_versions: bool,
    pub activity_granularity: String,
    pub activity_base_n: i64,
    pub asset_id: Uuid,
    pub title: String,
    pub data_as_of: Timestamp,
    pub report_revision: String,
    pub query_fingerprint: String,
    pub completeness: String,
    pub timezone: String,
    pub columns: Vec<QueryColumnDto>,
    pub rows: Vec<QueryRowDto>,
    pub total: i64,
    pub page: i64,
    pub limit: i64,
    pub approval_scope_n: i64,
    pub aging_pending_n: i64,
    pub unknown_workflow_n: i64,
    pub review_statuses: BTreeMap<String, i64>,
    pub field_summaries: Vec<QueryFieldSummaryDto>,
    pub time_series: Vec<QueryBucketDto>,
    pub narratives: Vec<QueryNarrativeDto>,
    pub facets: Vec<QueryFacetDto>,
    pub warnings: Vec<String>,
    pub can_save_presentation: bool,
}
