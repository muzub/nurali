use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PresentationSort {
    pub field: String,
    pub direction: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PresentationWidget {
    pub id: String,
    #[serde(rename = "type")]
    pub widget_type: String,
    pub title: String,
    pub description: String,
    pub fields: Vec<String>,
    pub measure: String,
    pub variant: String,
    pub span: i64,
    pub remapped: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PresentationDashboard {
    pub kind: String,
    pub config_version: i64,
    pub versions: Vec<i64>,
    pub widgets: Vec<PresentationWidget>,
    pub id: String,
    pub name: String,
    pub preset: String,
    pub fields: Vec<String>,
    pub time_field: String,
    pub timezone: String,
    pub remapped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ResponsePresentationDto {
    pub widget_config_version: i64,
    pub revision: i64,
    pub preset: String,
    pub hidden_columns: Vec<String>,
    pub column_order: Vec<String>,
    pub fields: Vec<String>,
    pub sort: Vec<PresentationSort>,
    pub time_field: String,
    pub timezone: String,
    pub remapped: bool,
    pub dashboards: Vec<PresentationDashboard>,
    pub preferred_dashboard_id: String,
}

impl Default for ResponsePresentationDto {
    fn default() -> Self {
        Self {
            widget_config_version: 0,
            revision: 0,
            preset: "overview".to_owned(),
            hidden_columns: Vec::new(),
            column_order: Vec::new(),
            fields: Vec::new(),
            sort: Vec::new(),
            time_field: "submitted".to_owned(),
            timezone: "UTC".to_owned(),
            remapped: false,
            dashboards: Vec::new(),
            preferred_dashboard_id: String::new(),
        }
    }
}
