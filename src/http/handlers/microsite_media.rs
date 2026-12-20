use laravel::auth::Authenticated;
use laravel::http::{HeaderValue, IntoResponse, NoContent, Response, StatusCode, UploadedFile, header};
use laravel::prelude::*;
use laravel::validation::Valid;

use crate::auth::Principal;
use crate::http::handlers::library_support::safe_header_filename;
use crate::services::microsite_media as media_service;
use crate::support::parse_uuid;

#[laravel::input]
#[validate(anyone)]
pub struct WebMediaUploadForm {
    pub kind: Option<String>,
    pub file: Option<UploadedFile>,
}

pub async fn upload(
    Authenticated(principal): Authenticated<Principal>,
    Params(microsite): Params<String>,
    Valid(form): Valid<WebMediaUploadForm>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    let kind = form.kind.unwrap_or_default();
    let media = media_service::upload_media(&auth, asset_id, &kind, form.file).await?;
    Ok((StatusCode::CREATED, Json(serde_json::json!({ "media": media })))
        .with_header("cache-control", "private, no-store"))
}

pub async fn show(
    Authenticated(principal): Authenticated<Principal>,
    Params((microsite, media)): Params<(String, String)>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    let file = media_service::get_media(&auth, asset_id, &media).await?;
    let content_length = file.bytes.len().to_string();
    let content_type = HeaderValue::from_str(&file.media.mime_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition = format!(
        "inline; filename=\"{}\"",
        safe_header_filename(&file.media.original_name)
    );
    let etag = format!("\"{}\"", file.media.id);
    let mut response = file.bytes.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, content_type);
    Ok(response
        .with_status(StatusCode::OK)
        .with_header("content-disposition", disposition)
        .with_header("etag", etag)
        .with_header("x-content-type-options", "nosniff")
        .with_header("cache-control", "private, max-age=300")
        .with_header("content-length", content_length))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params((microsite, media)): Params<(String, String)>,
) -> laravel::Result<NoContent> {
    let asset_id = parse_uuid(&microsite)?;
    let auth = principal.auth_user();
    media_service::delete_media(&auth, asset_id, &media).await?;
    Ok(NoContent)
}
