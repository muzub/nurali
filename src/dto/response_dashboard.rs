use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardOptionCount {
    pub value: String,
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardHistogramBucket {
    pub label: String,
    pub lower: String,
    pub upper: String,
    pub count: i64,
    pub last: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardFieldSummary {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub eligible_n: i64,
    pub answered_n: i64,
    pub missing_n: i64,
    pub invalid_n: i64,
    pub not_applicable_n: i64,
    pub not_present_n: i64,
    pub unknown_eligibility_n: i64,
    pub unknown_timezone_n: i64,
    pub unverified_lookup_n: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub median: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sum: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub distribution: Vec<DashboardOptionCount>,
    pub distribution_truncated: bool,
    pub other_selections_n: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub histogram: Vec<DashboardHistogramBucket>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardBucket {
    pub date: String,
    pub count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardNarrative {
    pub template: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub base_n: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardWidgetResult {
    pub id: String,
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub base_n: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<DashboardFieldSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub summaries: Vec<DashboardFieldSummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub time_series: Vec<DashboardBucket>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub granularity: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub narratives: Vec<DashboardNarrative>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardColumn {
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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DashboardAggregateDto {
    pub asset_id: Uuid,
    pub title: String,
    pub data_as_of: Timestamp,
    pub report_revision: String,
    pub completeness: String,
    pub timezone: String,
    pub total: i64,
    pub search_active: bool,
    pub available_versions: Vec<i32>,
    pub columns: Vec<DashboardColumn>,
    pub facets: Vec<Value>,
    pub has_approval_versions: bool,
    pub can_save_presentation: bool,
    pub widgets: Vec<DashboardWidgetResult>,
    pub warnings: Vec<String>,
}
