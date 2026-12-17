use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResponseOverviewDto {
    pub total_responses: i64,
    pub actionable_pending: i64,
    pub page_counts: BTreeMap<String, i64>,
    pub page_pending_counts: BTreeMap<String, i64>,
    pub time_series: Vec<OverviewBucketDto>,
    pub data_as_of: Timestamp,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverviewBucketDto {
    pub date: String,
    pub views: i64,
    pub responses: i64,
    pub clicks: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OverviewFiltersDto {
    pub project_id: Option<Uuid>,
    pub days: i64,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnalyticsProjectDto {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AnalyticsPageSummaryDto {
    pub asset_id: Uuid,
    pub title: String,
    pub slug: String,
    pub responses: i64,
    pub pending: i64,
}

#[laravel::query]
pub struct ResponseOverviewQuery {
    pub project_id: Option<String>,
    pub days: Option<String>,
    pub timezone: Option<String>,
}

#[laravel::query]
pub struct AnalyticsQuery {
    pub project_id: Option<String>,
    pub days: Option<String>,
    pub timezone: Option<String>,
}
