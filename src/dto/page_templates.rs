use serde::{Deserialize, Serialize};

use crate::dto::pages::{FieldDto, ReviewCriterionDto};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageTemplateSettingsDto {
    pub collect_responses: bool,
    pub receipt: bool,
    pub approval: bool,
    pub ticket: bool,
    pub show_tracking_stages: bool,
    pub enable_sla_tracking: bool,
    pub sla_hours: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub review_criteria: Vec<ReviewCriterionDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageTemplateDto {
    pub id: String,
    pub title: String,
    pub short_title: String,
    pub description: String,
    pub category: String,
    pub color: String,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    pub highlights: Vec<String>,
    pub fields: Vec<FieldDto>,
    pub settings: PageTemplateSettingsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageTemplateCatalogDto {
    pub templates: Vec<PageTemplateDto>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ApplyPageTemplateRequest {
    pub template_id: Option<String>,
    pub expected_revision: Option<i64>,
}
