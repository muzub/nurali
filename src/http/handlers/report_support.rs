use laravel::http::{HeaderValue, Response, StatusCode, header};
use laravel::prelude::*;

use crate::dto::reports::{ExportJobRequest, ReportDownloadDto};

pub fn decode_export_job_request(body: &[u8]) -> ExportJobRequest {
    if body.is_empty() {
        return ExportJobRequest::default();
    }
    serde_json::from_slice(body).unwrap_or_default()
}

pub fn safe_header_filename(raw: &str) -> String {
    raw.chars()
        .filter(|character| !character.is_control() && *character != '"' && *character != '\\')
        .collect::<String>()
        .trim()
        .to_owned()
}

pub fn file_response(download: ReportDownloadDto) -> Response {
    let content_length = download.bytes.len().to_string();
    let disposition = format!("attachment; filename=\"{}\"", safe_header_filename(&download.file_name));
    let content_type = HeaderValue::from_str(&download.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = download.bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}
