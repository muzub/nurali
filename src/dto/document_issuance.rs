use std::collections::BTreeMap;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

pub use crate::dto::documents::PreviewDocxRequest;
use crate::dto::documents::{DocumentBlockDto, DocumentSettingsDto, DocumentTemplateDto, DocumentTemplateInput};

pub fn redacted_document_metadata(metadata: &Value) -> Value {
    match metadata {
        Value::Object(map) => {
            let mut redacted = map.clone();
            redacted.remove("request_sha256");
            redacted.remove("render_sha256");
            Value::Object(redacted)
        }
        Value::Null => Value::Object(serde_json::Map::new()),
        other => other.clone(),
    }
}

fn serialize_redacted_metadata<S>(value: &Value, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    redacted_document_metadata(value).serialize(serializer)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssuedDocumentDto {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub asset_id: Uuid,
    pub submission_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_template_id: Option<Uuid>,
    pub template_name: String,
    pub letter_number: String,
    pub letter_date: String,
    pub issue_city: String,
    pub signer_name: String,
    pub signer_nip: String,
    pub signer_title: String,
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_by: Option<Uuid>,
    pub issued_by_name: String,
    pub issued_at: Timestamp,
    #[serde(default, serialize_with = "serialize_redacted_metadata")]
    pub metadata: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SubmissionDocumentsViewDto {
    pub templates: Vec<DocumentTemplateDto>,
    pub issued_documents: Vec<IssuedDocumentDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_template_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_rule_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_letter_number: Option<String>,
    pub settings: DocumentSettingsDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_message: Option<String>,
    pub include_sensitive: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct IssueDocumentRequest {
    #[serde(default, alias = "verifiedRows")]
    pub verified_rows: Option<Vec<Vec<String>>>,
    #[serde(default, alias = "expectedSettingsRevision")]
    pub expected_settings_revision: Option<i64>,
    #[serde(default, alias = "templateId")]
    pub template_id: Option<Uuid>,
    #[serde(default)]
    pub template: Option<DocumentTemplateInput>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default, alias = "recordIssuance")]
    pub record_issuance: Option<bool>,
    #[serde(default, alias = "issueKey")]
    pub issue_key: Option<Uuid>,
    #[serde(default, alias = "autoLetterNumber")]
    pub auto_letter_number: Option<bool>,
    #[serde(default, alias = "letterNumber")]
    pub letter_number: Option<String>,
    #[serde(default, alias = "letterDate")]
    pub letter_date: Option<String>,
    #[serde(default, alias = "issueCity")]
    pub issue_city: Option<String>,
    #[serde(default, alias = "signerName")]
    pub signer_name: Option<String>,
    #[serde(default, alias = "signerNip")]
    pub signer_nip: Option<String>,
    #[serde(default, alias = "signerTitle")]
    pub signer_title: Option<String>,
    #[serde(default, alias = "confirmSignatureImage")]
    pub confirm_signature_image: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DocxIssueDownloadDto {
    pub file_name: String,
    pub bytes: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_id: Option<Uuid>,
    pub settings_revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IssueResponseDto {
    pub settings_revision: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<IssuedDocumentDto>,
    pub template: DocumentTemplateDto,
    pub rendered_blocks: Vec<DocumentBlockDto>,
    pub variables: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_text: Option<String>,
    pub matched_auto: bool,
}
