use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TemplateDto {
    pub id: String,
    pub group: String,
    pub name: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TemplateGroupDto {
    pub id: String,
    pub label: String,
    pub channel: String,
    pub selectable: bool,
    pub variables: Vec<String>,
    pub required: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MessageTemplatesDocumentDto {
    pub revision: i64,
    pub groups: Vec<TemplateGroupDto>,
    pub templates: Vec<TemplateDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SaveMessageTemplatesRequest {
    pub revision: i64,
    pub templates: Vec<TemplateDto>,
}
