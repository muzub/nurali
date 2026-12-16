use laravel::http::{HeaderValue, Response, StatusCode, header};
use laravel::prelude::*;
use laravel::str::Uuid;
use serde_json::Value;

use crate::dto::document_issuance::IssueDocumentRequest;
use crate::dto::documents::{
    CreateDocumentTemplateRequest, PreviewDocxRequest, UpdateDocumentSettingsRequest, UpdateDocumentTemplateRequest,
};
use crate::http::handlers::report_support::safe_header_filename;
use crate::support::AppError;

const MAX_SETTINGS_BYTES: usize = 64 * 1024;
const MAX_TEMPLATE_BYTES: usize = 512 * 1024;
const MAX_ISSUE_BYTES: usize = 512 * 1024;
pub const DOCX_CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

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

pub fn decode_preview_docx_request(body: &[u8]) -> Result<PreviewDocxRequest, AppError> {
    if body.is_empty() || body.len() > MAX_TEMPLATE_BYTES {
        return Err(AppError::InvalidInput("invalid preview docx payload".to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidInput("invalid preview docx payload".to_owned()))
}

pub fn is_docx_format(request: &IssueDocumentRequest) -> bool {
    request
        .format
        .as_deref()
        .map(str::trim)
        .is_some_and(|format| format.eq_ignore_ascii_case("docx"))
}

pub fn docx_file_response(file_name: &str, bytes: Vec<u8>, record_id: Option<Uuid>) -> Response {
    let content_length = bytes.len().to_string();
    let disposition = format!("attachment; filename=\"{}\"", safe_header_filename(file_name));
    let mut response = bytes.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(DOCX_CONTENT_TYPE));
    let mut response = response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length);
    if let Some(record_id) = record_id {
        response = response.with_header("x-document-record-id", record_id.to_string());
    }
    response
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
