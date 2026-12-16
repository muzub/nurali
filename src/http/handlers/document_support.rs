use serde_json::Value;

use crate::dto::document_issuance::IssueDocumentRequest;
use crate::dto::documents::{
    CreateDocumentTemplateRequest, UpdateDocumentSettingsRequest, UpdateDocumentTemplateRequest,
};
use crate::support::AppError;

const MAX_SETTINGS_BYTES: usize = 64 * 1024;
const MAX_TEMPLATE_BYTES: usize = 512 * 1024;
const MAX_ISSUE_BYTES: usize = 512 * 1024;

pub fn decode_update_settings_request(body: &[u8]) -> Result<UpdateDocumentSettingsRequest, AppError> {
    if body.is_empty() || body.len() > MAX_SETTINGS_BYTES {
        return Err(AppError::InvalidInput("invalid document settings payload".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("invalid document settings payload".to_owned()))
}

pub fn decode_create_template_request(body: &[u8]) -> Result<CreateDocumentTemplateRequest, AppError> {
    if body.is_empty() || body.len() > MAX_TEMPLATE_BYTES {
        return Err(AppError::InvalidInput("invalid document template payload".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("invalid document template payload".to_owned()))
}

pub fn decode_update_template_request(body: &[u8]) -> Result<UpdateDocumentTemplateRequest, AppError> {
    if body.is_empty() || body.len() > MAX_TEMPLATE_BYTES {
        return Err(AppError::InvalidInput("invalid document template payload".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("invalid document template payload".to_owned()))
}

pub fn decode_issue_request(body: &[u8]) -> Result<IssueDocumentRequest, AppError> {
    if body.is_empty() || body.len() > MAX_ISSUE_BYTES {
        return Err(AppError::InvalidInput("invalid issue request payload".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("invalid issue request payload".to_owned()))
}

pub fn parse_expected_revision_query(raw: Option<&str>) -> Result<Option<i64>, AppError> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    trimmed
        .parse::<i64>()
        .map(Some)
        .map_err(|_| AppError::InvalidInput("expected_revision must be an integer".to_owned()))
}

pub fn parse_expected_revision_body(body: &[u8]) -> Result<Option<i64>, AppError> {
    if body.is_empty() {
        return Ok(None);
    }
    let value: Value = serde_json::from_slice(body)
        .map_err(|_| AppError::InvalidInput("invalid document template payload".to_owned()))?;
    let Some(object) = value.as_object() else {
        return Err(AppError::InvalidInput("invalid document template payload".to_owned()));
    };
    let Some(raw) = object
        .get("expected_revision")
        .or_else(|| object.get("expectedRevision"))
    else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    raw.as_i64()
        .map(Some)
        .ok_or_else(|| AppError::InvalidInput("expected_revision must be an integer".to_owned()))
}
