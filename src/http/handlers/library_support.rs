use laravel::http::{HeaderValue, Response, StatusCode, header};
use laravel::prelude::*;

use crate::dto::library::LibraryAssetDto;

pub fn safe_header_filename(raw: &str) -> String {
    let sanitized: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii() && !character.is_ascii_control() && character != '"' && character != '\\' {
                character
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = sanitized.trim();
    if trimmed.is_empty() {
        "file".to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn file_response(asset: &LibraryAssetDto, bytes: Vec<u8>) -> Response {
    let content_length = bytes.len().to_string();
    let disposition = format!(
        "attachment; filename=\"{}\"",
        safe_header_filename(&asset.original_name)
    );
    let content_type = HeaderValue::from_str(&asset.mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}
