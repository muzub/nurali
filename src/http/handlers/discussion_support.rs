use laravel::http::{HeaderValue, IntoResponse, Response, StatusCode, header};

use crate::http::handlers::library_support::safe_header_filename;
use crate::services::discussion::DiscussionFileRow;

pub fn discussion_file_response(file: &DiscussionFileRow, bytes: Vec<u8>) -> Response {
    let content_length = bytes.len().to_string();
    let disposition = format!(
        "attachment; filename=\"{}\"",
        safe_header_filename(&file.original_filename)
    );
    let content_type =
        HeaderValue::from_str(&file.mime_type).unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut response = bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, no-store")
        .with_header("content-length", content_length)
}
