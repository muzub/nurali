use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Option<Uuid>,
    pub owner_id: Uuid,
    #[serde(rename = "type")]
    pub asset_type: String,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub status: String,
    pub color: String,
    pub revision: i32,
    pub clicks: i64,
    pub views: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkSettingsDto {
    pub target: String,
    pub protected: bool,
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    pub utm: BTreeMap<String, String>,
    pub redirect_mode: String,
    pub delay_seconds: i64,
    pub status_code: i64,
    pub open_in_new_tab: bool,
    pub custom_title: String,
    pub custom_message: String,
    pub button_label: String,
    pub notice_text: String,
    pub theme_color: String,
    pub show_branding: bool,
    pub fallback_url: String,
    pub max_clicks: i64,
    pub pass_query: bool,
    pub og_title: String,
    pub og_desc: String,
}

#[laravel::input]
pub struct LinkSettingsInput {
    pub target: Option<String>,
    pub protected: Option<bool>,
    pub password: Option<String>,
    pub expires: Option<String>,
    pub utm: Option<BTreeMap<String, String>>,
    pub redirect_mode: Option<String>,
    pub delay_seconds: Option<i64>,
    pub status_code: Option<i64>,
    pub open_in_new_tab: Option<bool>,
    pub custom_title: Option<String>,
    pub custom_message: Option<String>,
    pub button_label: Option<String>,
    pub notice_text: Option<String>,
    pub theme_color: Option<String>,
    pub show_branding: Option<bool>,
    pub fallback_url: Option<String>,
    pub max_clicks: Option<i64>,
    pub pass_query: Option<bool>,
    pub og_title: Option<String>,
    pub og_desc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetDraftDto {
    pub asset_id: Uuid,
    pub link: LinkSettingsDto,
    pub revision: i32,
    pub updated_by: Option<Uuid>,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetDetailDto {
    pub asset: AssetDto,
    pub draft: AssetDraftDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AssetListDto {
    pub assets: Vec<AssetDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShortLinkAbilitiesDto {
    pub create: bool,
    pub edit: bool,
    pub publish: bool,
}

#[laravel::input]
pub struct InitialDraftRequest {
    pub link: Option<LinkSettingsInput>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CreateAssetRequest {
    pub project_id: Option<Uuid>,
    #[serde(rename = "type")]
    pub asset_type: Option<String>,
    pub title: Option<String>,
    pub slug: Option<String>,
    pub initial_draft: Option<InitialDraftRequest>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateDraftRequest {
    pub expected_revision: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub slug: Option<String>,
    pub link: Option<LinkSettingsInput>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockRequest {
    #[serde(default)]
    pub password: Option<String>,
}

#[laravel::query]
pub struct AssetQuery {
    #[serde(rename = "type")]
    pub asset_type: Option<String>,
    pub project_id: Option<Uuid>,
    pub status: Option<String>,
}

#[laravel::query]
pub struct QrQuery {
    pub format: Option<String>,
    pub size: Option<String>,
    pub fg: Option<String>,
    pub bg: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicLinkDto {
    pub asset_id: Uuid,
    #[serde(rename = "type")]
    pub asset_type: String,
    pub title: String,
    pub description: String,
    pub slug: String,
    pub version: i32,
    pub available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unavailable_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub protected: bool,
    pub password_set: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    pub redirect_mode: String,
    pub delay_seconds: i64,
    pub status_code: i64,
    pub open_in_new_tab: bool,
    pub custom_title: String,
    pub custom_message: String,
    pub button_label: String,
    pub notice_text: String,
    pub theme_color: String,
    pub show_branding: bool,
    pub fallback_url: String,
    pub max_clicks: i64,
    pub pass_query: bool,
    pub og_title: String,
    pub og_desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolveResponse {
    pub target_url: String,
    pub fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockResponse {
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrafficSummaryDto {
    pub total_views: i64,
    pub total_clicks: i64,
    pub total_redirects: i64,
    pub ctr: f64,
    pub unique_visitors: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BreakdownDto {
    pub label: String,
    pub count: i64,
    pub percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimelinePointDto {
    pub date: String,
    pub views: i64,
    pub clicks: i64,
    pub redirects: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TrafficEventDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub project_id: Option<Uuid>,
    pub asset_id: Uuid,
    pub event_type: String,
    pub target_url: String,
    pub block_id: String,
    pub channel: String,
    pub device: String,
    pub browser: String,
    pub os: String,
    pub referrer: String,
    pub ip_hash: String,
    pub source: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetAnalyticsDto {
    pub asset_id: Uuid,
    pub timeline_window_days: i32,
    pub summary: TrafficSummaryDto,
    pub devices: Vec<BreakdownDto>,
    pub channels: Vec<BreakdownDto>,
    pub timeline: Vec<TimelinePointDto>,
    pub recent_events: Vec<TrafficEventDto>,
}
