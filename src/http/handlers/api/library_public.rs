use laravel::axum::body::Bytes;
use laravel::http::HeaderMap;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::dto::library::{LibraryPublicContentQuery, LibraryUnlockRequest};
use crate::http::handlers::{library_support, master_data_support::decode_json};
use crate::services::library as library_service;
use crate::support::{AppError, ClientIp};

fn cookie_header(headers: &HeaderMap) -> Option<String> {
    let values: Vec<&str> = headers
        .get_all("cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect();
    if values.is_empty() {
        None
    } else {
        Some(values.join("; "))
    }
}

fn download_flag(raw: Option<&str>) -> bool {
    raw.map(str::trim)
        .is_some_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(_) => Err(AppError::ServiceUnavailable),
    }
}

pub async fn meta(Params(slug): Params<String>, request: Request) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let cookies = cookie_header(request.headers());
    let dto = library_service::public_library_meta(&slug, cookies.as_deref()).await?;
    Ok(Json(dto).with_header("cache-control", "private, no-store"))
}

pub async fn unlock(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    body: Bytes,
) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    if body.len() > 4096 {
        return Err(AppError::InvalidBody.into());
    }
    enforce_rate_limit(&format!("library-unlock:{slug}:{ip}"), 5).await?;
    let request: LibraryUnlockRequest = decode_json(body.as_ref())?;
    let cookies = cookie_header(&headers);
    let unlocked =
        library_service::unlock_public_library(&slug, request.password.as_deref(), cookies.as_deref()).await?;
    let mut response = Json(unlocked.response).with_header("cache-control", "private, no-store");
    if let Some(cookie) = unlocked.set_cookie {
        response = response.with_header("set-cookie", cookie);
    }
    Ok(response)
}

pub async fn content(
    Params(slug): Params<String>,
    Query(query): Query<LibraryPublicContentQuery>,
    request: Request,
) -> laravel::Result<Response> {
    serve(slug, query.download.as_deref(), request, false).await
}

pub async fn thumb(
    Params(slug): Params<String>,
    Query(query): Query<LibraryPublicContentQuery>,
    request: Request,
) -> laravel::Result<Response> {
    serve(slug, query.download.as_deref(), request, true).await
}

async fn serve(slug: String, download_raw: Option<&str>, request: Request, thumb: bool) -> laravel::Result<Response> {
    let slug = slug.trim().to_owned();
    let download = download_flag(download_raw);
    let cookies = cookie_header(request.headers());
    let payload = library_service::public_library_content(&slug, download, cookies.as_deref(), thumb).await?;
    Ok(library_support::public_library_response(payload))
}
