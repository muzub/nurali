use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ValidateHtmlInput {
    pub html: Option<String>,
    pub session_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HtmlFieldInfoDto {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub field_type: String,
    pub required: bool,
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HtmlValidationResultDto {
    pub clean_html: String,
    pub fields: Vec<HtmlFieldInfoDto>,
    pub form_count: i64,
    pub has_inputs: bool,
    pub size_bytes: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SavePageHtmlRequest {
    pub expected_revision: Option<i64>,
    pub file_name: Option<String>,
    pub html: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ActivatePageHtmlRequest {
    pub expected_revision: Option<i64>,
    pub active: Option<bool>,
}

#[laravel::query]
pub struct DeletePageHtmlQuery {
    pub expected_revision: Option<String>,
}

#[laravel::query]
pub struct PublicHtmlQuery {
    pub unlock_token: Option<String>,
    pub bridge_token: Option<String>,
}
