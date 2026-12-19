use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::cookie::{Cookie, SameSite};
use laravel::http::{Created, HeaderMap, IntoResponse, Response, StatusCode, UploadedFile};
use laravel::prelude::*;
use laravel::time::ToSpan;
use laravel::validation::Valid;

use crate::auth::Principal;
use crate::dto::discussion::{
    AccessListDto, AccessListQuery, DiscussionActionRequest, DiscussionActionResultDto, DiscussionAttachmentDto,
    DiscussionThreadDto, DiscussionThreadQuery, IssueDiscussionLinkRequest, IssuedDiscussionLinkDto,
    MarkReadResponseDto, PublicDiscussionExchangeRequest, WhatsAppIntentRequest, WhatsAppIntentResponseDto,
};
use crate::http::handlers::discussion_support::discussion_file_response;
use crate::services::discussion as discussion_service;
use crate::services::discussion_access as discussion_access_service;
use crate::services::discussion_links as discussion_links_service;
use crate::support::{AppError, ClientIp, parse_uuid};

#[laravel::input]
#[validate(anyone)]
pub struct DiscussionUploadForm {
    pub file: Option<UploadedFile>,
}

pub async fn upload_attachment(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Valid(form): Valid<DiscussionUploadForm>,
) -> laravel::Result<Created<DiscussionAttachmentDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let Some(file) = form.file else {
        return Err(AppError::ClarificationInvalidFile.into());
    };
    let auth = principal.auth_user();
    let created = discussion_service::upload_attachment(&auth, asset_id, submission_id, file).await?;
    Ok(Created(created))
}

pub async fn download_attachment(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission, file)): Params<(String, String, String)>,
) -> laravel::Result<Response> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let (file, bytes) = discussion_service::download_staff_attachment(&auth, asset_id, submission_id, &file).await?;
    Ok(discussion_file_response(&file, bytes))
}

pub async fn public_file(headers: HeaderMap, Params(file): Params<String>) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let (attachment, bytes) = discussion_links_service::public_download_attachment(cookie.as_deref(), &file).await?;
    Ok(discussion_file_response(&attachment, bytes))
}

const MAX_BODY_BYTES: usize = 64 * 1024;
const NO_STORE: &str = "private, no-store";
const SESSION_COOKIE_HOURS: i64 = 12;

fn decode_discussion_body<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, AppError> {
    if body.is_empty() || body.len() > MAX_BODY_BYTES {
        return Err(AppError::InvalidBody);
    }
    serde_json::from_slice(body).map_err(|_| AppError::InvalidBody)
}

pub async fn thread(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Query(query): Query<DiscussionThreadQuery>,
) -> laravel::Result<Json<DiscussionThreadDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_service::list_thread(
            &auth,
            asset_id,
            submission_id,
            query.before.as_deref(),
            query.limit.as_deref(),
        )
        .await?,
    ))
}

pub async fn action(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<DiscussionActionResultDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: DiscussionActionRequest = decode_discussion_body(body.as_ref())?;
    Ok(Json(
        discussion_service::perform_action(&auth, asset_id, submission_id, request).await?,
    ))
}

pub async fn mark_read(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
) -> laravel::Result<Json<MarkReadResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_service::mark_read(&auth, asset_id, submission_id).await?,
    ))
}

pub async fn whatsapp_intent(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<WhatsAppIntentResponseDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: WhatsAppIntentRequest = decode_discussion_body(body.as_ref())?;
    Ok(Json(
        discussion_service::record_whatsapp_intent(&auth, asset_id, submission_id, request).await?,
    ))
}

pub async fn issue_link(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    body: Bytes,
) -> laravel::Result<Json<IssuedDiscussionLinkDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    let request: IssueDiscussionLinkRequest = decode_discussion_body(body.as_ref())?;
    Ok(Json(
        discussion_links_service::issue_link(&auth, asset_id, submission_id, request).await?,
    ))
}

fn session_cookie_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all("cookie")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .find_map(discussion_links_service::extract_session_cookie)
}

fn csrf_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.trim().to_owned())
}

pub async fn workspace_access(
    Authenticated(principal): Authenticated<Principal>,
    Query(query): Query<AccessListQuery>,
) -> laravel::Result<Json<AccessListDto>> {
    let auth = principal.auth_user();
    Ok(Json(
        discussion_access_service::workspace_access_list(&auth, query).await?,
    ))
}

pub async fn page_access(
    Authenticated(principal): Authenticated<Principal>,
    Params(asset): Params<String>,
    Query(query): Query<AccessListQuery>,
) -> laravel::Result<Json<AccessListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_access_service::page_access_list(&auth, asset_id, query).await?,
    ))
}

pub async fn response_access(
    Authenticated(principal): Authenticated<Principal>,
    Params((asset, submission)): Params<(String, String)>,
    Query(query): Query<AccessListQuery>,
) -> laravel::Result<Json<AccessListDto>> {
    let asset_id = parse_uuid(&asset)?;
    let submission_id = parse_uuid(&submission)?;
    let auth = principal.auth_user();
    Ok(Json(
        discussion_access_service::response_access_list(&auth, asset_id, submission_id, query).await?,
    ))
}

pub async fn public_access(headers: HeaderMap) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let list = discussion_links_service::public_access_list(cookie.as_deref()).await?;
    Ok(Json(list).with_header("cache-control", NO_STORE))
}

pub async fn public_exchange(ClientIp(ip): ClientIp, body: Bytes) -> laravel::Result<Response> {
    if body.is_empty() || body.len() > 16 * 1024 {
        return Err(AppError::InvalidBody.into());
    }
    let request: PublicDiscussionExchangeRequest =
        serde_json::from_slice(body.as_ref()).map_err(|_| AppError::InvalidBody)?;
    let outcome = discussion_links_service::exchange(&ip.to_string(), request).await?;
    let cookie = Cookie::new(outcome.cookie_name.clone(), outcome.session_token.clone())
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(outcome.secure)
        .max_age(SESSION_COOKIE_HOURS.hours());
    Ok(Json(outcome.response)
        .with_header("cache-control", NO_STORE)
        .with_cookie(cookie))
}

pub async fn public_context(headers: HeaderMap) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let context = discussion_links_service::public_context(cookie.as_deref()).await?;
    Ok(Json(context).with_header("cache-control", NO_STORE))
}

pub async fn public_action(ClientIp(ip): ClientIp, headers: HeaderMap, body: Bytes) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let csrf = csrf_from_headers(&headers);
    let result =
        discussion_links_service::public_action(&ip.to_string(), cookie.as_deref(), csrf.as_deref(), body.as_ref())
            .await?;
    Ok(Json(result).with_header("cache-control", NO_STORE))
}

pub async fn public_upload_attachment(
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Valid(form): Valid<DiscussionUploadForm>,
) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let csrf = csrf_from_headers(&headers);
    let Some(file) = form.file else {
        return Err(AppError::ClarificationInvalidFile.into());
    };
    let uploaded =
        discussion_links_service::public_upload_attachment(&ip.to_string(), cookie.as_deref(), csrf.as_deref(), file)
            .await?;
    Ok((StatusCode::CREATED, Json(uploaded))
        .into_response()
        .with_header("cache-control", NO_STORE))
}

pub async fn public_logout(headers: HeaderMap) -> laravel::Result<Response> {
    let cookie = session_cookie_from_headers(&headers);
    let csrf = csrf_from_headers(&headers);
    let response = discussion_links_service::public_logout(cookie.as_deref(), csrf.as_deref()).await?;
    let secure = laravel::config().app.url.trim().starts_with("https://");
    let cookie_name = discussion_links_service::cookie_name(secure);
    let removal = Cookie::new(cookie_name, "")
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(secure);
    Ok(Json(response)
        .with_header("cache-control", NO_STORE)
        .without_cookie(removal))
}
