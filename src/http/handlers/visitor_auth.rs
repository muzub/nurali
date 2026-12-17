use laravel::auth::social::{self, Provider};
use laravel::cookie::{Cookie, SameSite};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use crate::dto::visitor_sessions::VisitorAuthQuery;
use crate::services::google_auth;
use crate::services::pages;
use crate::services::visitor_sessions;
use crate::support::AppError;

pub const VISITOR_PENDING_SESSION_KEY: &str = "google_visitor_pending";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VisitorPending {
    workspace_id: Uuid,
    slug: String,
    next: String,
}

pub async fn redirect(Query(query): Query<VisitorAuthQuery>, request: Request) -> laravel::Result<Redirect> {
    let key = format!("google-visitor-start:{}", request.ip());
    enforce_rate_limit(&key, 20).await?;

    let Some(slug) = safe_visitor_slug(query.slug.as_deref()) else {
        return Ok(Redirect::to("/login?visitor_error=invalid_page"));
    };
    let Some(context) = pages::visitor_page_context(slug).await? else {
        return Ok(visitor_page_error(slug, "unavailable"));
    };
    let Some(provider) = google_auth::provider_for_workspace(context.workspace_id).await? else {
        return Ok(visitor_page_error(&context.slug, "google_unavailable"));
    };

    let next = sanitize_visitor_next(query.next.as_deref(), &context.slug);
    request.session()?.put(
        VISITOR_PENDING_SESSION_KEY,
        VisitorPending {
            workspace_id: context.workspace_id,
            slug: context.slug.clone(),
            next,
        },
    );

    let pending = social::provider(Provider::GOOGLE);
    let pending = match provider.credentials {
        Some(credentials) => pending.client(credentials),
        None => pending,
    };
    pending.with([("prompt", "select_account")]).redirect()
}

pub async fn callback(request: Request) -> laravel::Result<Redirect> {
    let key = format!("google-visitor-callback:{}", request.ip());
    enforce_rate_limit(&key, 20).await?;

    let pending: Option<VisitorPending> = request.session()?.pull(VISITOR_PENDING_SESSION_KEY);
    let Some(pending) = pending else {
        return Ok(Redirect::to("/login?visitor_error=invalid_state"));
    };
    let Some(slug) = safe_visitor_slug(Some(&pending.slug)) else {
        return Ok(Redirect::to("/login?visitor_error=invalid_state"));
    };

    let Some(provider) = google_auth::provider_for_workspace(pending.workspace_id).await? else {
        return Ok(visitor_page_error(slug, "google_unavailable"));
    };
    let social_pending = social::provider(Provider::GOOGLE);
    let social_pending = match provider.credentials {
        Some(credentials) => social_pending.client(credentials),
        None => social_pending,
    };
    let profile = match social_pending.user().await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(visitor_page_error(slug, "access_denied")),
        Err(social::Error::InvalidState) => return Ok(visitor_page_error(slug, "invalid_state")),
        Err(social::Error::Provider(error)) => {
            tracing::warn!(%error, "google visitor sign-in provider error");
            return Ok(visitor_page_error(slug, "provider_error"));
        }
        Err(social::Error::UnknownProvider(_) | social::Error::NotConfigured(_)) => {
            return Ok(visitor_page_error(slug, "google_unavailable"));
        }
    };

    let Some(email) = profile.verified_email() else {
        return Ok(visitor_page_error(slug, "domain_rejected"));
    };
    let hosted_domain = profile.raw.get("hd").and_then(|value| value.as_str()).unwrap_or("");

    let Some(context) = pages::visitor_page_context(slug).await? else {
        return Ok(Redirect::to("/login?visitor_error=unavailable"));
    };
    if context.workspace_id != pending.workspace_id {
        return Ok(Redirect::to("/login?visitor_error=unavailable"));
    }
    if !visitor_sessions::validate_visitor_identity(pending.workspace_id, &context.settings, email, hosted_domain)
        .await?
    {
        return Ok(visitor_page_error(&context.slug, "domain_rejected"));
    }

    let name = profile
        .name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| email.split('@').next().unwrap_or(email));
    let (token, _visitor) =
        visitor_sessions::establish_visitor_session(pending.workspace_id, email, hosted_domain, name, &profile.id)
            .await?;

    let next = sanitize_visitor_next(Some(&pending.next), &context.slug);
    let cookie = Cookie::new(visitor_sessions::VISITOR_COOKIE, token)
        .max_age((visitor_sessions::VISITOR_SESSION_MINUTES / 60).hours())
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(request.is_secure());

    Ok(Redirect::to(next).with_cookie(cookie))
}

pub fn sanitize_visitor_next(raw: Option<&str>, slug: &str) -> String {
    let fallback = format!("/p/{slug}");
    let Some(value) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return fallback;
    };
    let valid = value.starts_with('/')
        && !value.starts_with("//")
        && !value.contains('\\')
        && !value.contains("://")
        && !value.contains("..")
        && !value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace());
    if valid { value.to_owned() } else { fallback }
}

fn safe_visitor_slug(raw: Option<&str>) -> Option<&str> {
    let slug = raw?.trim();
    if slug.is_empty()
        || slug.len() > 64
        || !slug
            .chars()
            .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
    {
        return None;
    }
    Some(slug)
}

fn visitor_page_error(slug: &str, code: &str) -> Redirect {
    Redirect::to(format!("/p/{slug}?visitor_error={code}"))
}

async fn enforce_rate_limit(key: &str, max_per_minute: u32) -> Result<(), AppError> {
    match rate_limit::attempt(key, Limit::per_minute(max_per_minute)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(_)) => Err(AppError::RateLimited),
        Err(error) => Err(AppError::from(error)),
    }
}
