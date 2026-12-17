use laravel::http::{HeaderValue, Response, StatusCode, header};
use laravel::prelude::*;
use serde_json::Value;

use crate::support::AppError;

const MAX_REQUEST_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct RestoreBackupRequest {
    pub backup: Value,
    pub acknowledge: bool,
    pub phrase: String,
}

pub fn download_response(file_name: &str, json: String) -> Response {
    let bytes = json.into_bytes();
    let content_length = bytes.len().to_string();
    let disposition = format!("attachment; filename=\"{file_name}\"");
    let mut response = bytes.into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "no-store")
        .with_header("content-length", content_length)
}

pub fn decode_preview_request(body: &[u8]) -> Result<Value, AppError> {
    let mut object = decode_envelope(body)?;
    match object.remove("backup") {
        Some(Value::Null) | None => Err(backup_required()),
        Some(backup) => Ok(backup),
    }
}

pub fn decode_restore_request(body: &[u8]) -> Result<RestoreBackupRequest, AppError> {
    let mut object = decode_envelope(body)?;
    let backup = match object.remove("backup") {
        Some(Value::Null) | None => return Err(backup_required()),
        Some(backup) => backup,
    };
    let acknowledge = object.get("acknowledge").and_then(Value::as_bool).unwrap_or(false);
    let phrase = object.get("phrase").and_then(Value::as_str).unwrap_or("").to_owned();
    Ok(RestoreBackupRequest {
        backup,
        acknowledge,
        phrase,
    })
}

fn decode_envelope(body: &[u8]) -> Result<serde_json::Map<String, Value>, AppError> {
    if body.len() > MAX_REQUEST_BYTES {
        return Err(AppError::InvalidBody);
    }
    match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(object)) => Ok(object),
        _ => Err(AppError::InvalidBody),
    }
}

fn backup_required() -> AppError {
    AppError::Validation {
        field: "backup",
        message: "backup archive is required".to_owned(),
    }
}
