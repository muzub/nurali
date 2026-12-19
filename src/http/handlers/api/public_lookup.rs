use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::cookie::{Cookie, SameSite};
use laravel::http::HeaderMap;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::auth::Principal;
use crate::dto::master_data::{PublicLookupQuery, PublicLookupRequest};
use crate::services::master_data as master_data_service;
use crate::support::{AppError, ClientIp};

const MAX_PUBLIC_LOOKUP_BODY_BYTES: usize = 8192;

fn decode_lookup_body<T: DeserializeOwned>(body: &[u8], message: &str) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_PUBLIC_LOOKUP_BODY_BYTES {
        return Err(AppError::InvalidRequest(message.to_owned()));
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidRequest(message.to_owned()))
}

fn cookie_header(headers: &HeaderMap) -> Option<String> {
    let joined = headers
        .get_all("cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .collect::<Vec<_>>()
        .join("; ");
    (!joined.is_empty()).then_some(joined)
}

fn secure_cookies() -> bool {
    laravel::config().app.url.trim().starts_with("https://")
}

pub async fn show(
    Params(slug): Params<String>,
    Query(mut query): Query<PublicLookupQuery>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    auth: Option<Authenticated<Principal>>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(raw_query) = request.uri().query() {
        for (name, value) in url::form_urlencoded::parse(raw_query.as_bytes()) {
            match name.as_ref() {
                "field_id" => query.field_id = Some(value.into_owned()),
                "key" => query.key = Some(value.into_owned()),
                _ => {}
            }
        }
    }
    let staff = auth.map(|Authenticated(principal)| principal.auth_user());
    let cookie = cookie_header(&headers);
    let result = master_data_service::public_lookup(
        &slug,
        query.field_id.as_deref().unwrap_or_default(),
        query.key.as_deref().unwrap_or_default(),
        cookie.as_deref(),
        staff.as_ref(),
        &ip.to_string(),
    )
    .await?;
    Ok(Json(result).with_header("cache-control", "private, no-store"))
}

pub async fn lookup(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    auth: Option<Authenticated<Principal>>,
    body: Bytes,
) -> laravel::Result<Response> {
    let payload: PublicLookupRequest = decode_lookup_body(body.as_ref(), "Invalid lookup request")?;
    let staff = auth.map(|Authenticated(principal)| principal.auth_user());
    let cookie = cookie_header(&headers);
    let result = master_data_service::public_lookup(
        &slug,
        &payload.field_id,
        &payload.key,
        cookie.as_deref(),
        staff.as_ref(),
        &ip.to_string(),
    )
    .await?;
    Ok(Json(result).with_header("cache-control", "private, no-store"))
}

pub async fn otp_start(Params(slug): Params<String>, ClientIp(ip): ClientIp, body: Bytes) -> laravel::Result<Response> {
    let payload: PublicLookupRequest = decode_lookup_body(body.as_ref(), "Enter a lookup value")?;
    let response =
        master_data_service::start_lookup_otp(&slug, &payload.field_id, &payload.key, &ip.to_string()).await?;
    Ok(Json(response).with_header("cache-control", "private, no-store"))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct LookupVerifyBody {
    field_id: String,
    key: String,
    challenge_id: Option<String>,
    code: String,
}

pub async fn otp_verify(
    Params(slug): Params<String>,
    ClientIp(ip): ClientIp,
    body: Bytes,
) -> laravel::Result<Response> {
    let payload: LookupVerifyBody = decode_lookup_body(body.as_ref(), "Enter the verification code")?;
    let challenge_id = payload
        .challenge_id
        .as_deref()
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .unwrap_or_else(Uuid::nil);
    let verified = master_data_service::verify_lookup_otp(
        &slug,
        &payload.field_id,
        &payload.key,
        challenge_id,
        &payload.code,
        &ip.to_string(),
    )
    .await?;
    let cookie = Cookie::new(verified.cookie_name, verified.cookie_value)
        .max_age(10.minutes())
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(secure_cookies());
    Ok(Json(verified.response)
        .with_cookie(cookie)
        .with_header("cache-control", "private, no-store"))
}
