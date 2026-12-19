use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SampleDataStatusDto {
    pub exists: bool,
    pub items_count: i64,
    pub published_pages_count: i64,
    pub links_count: i64,
    pub datasets_count: i64,
    pub option_lists_count: i64,
    pub library_assets_count: i64,
    pub document_templates_count: i64,
    pub submissions_count: i64,
    pub project_name: Option<String>,
    pub generated_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeleteSampleDataResultDto {
    pub deleted_items: i64,
    pub deleted_assets: i64,
    pub deleted_submissions: i64,
    pub deleted_datasets: i64,
    pub deleted_option_lists: i64,
    pub deleted_library_assets: i64,
    pub deleted_document_templates: i64,
    pub deleted_project: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeleteSampleDataRequest {
    #[serde(default)]
    pub acknowledge: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SampleResponsesStatsDto {
    pub sample_count: i64,
    pub can_purge: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PurgeSampleResponsesResultDto {
    pub purged: i64,
    pub message: String,
}
