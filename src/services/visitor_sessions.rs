use laravel::db;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use sha2::{Digest, Sha256};

use crate::dto::visitor_sessions::VisitorSessionDto;
use crate::services::google_auth;
use crate::services::job_center;
use crate::services::pages::StoredPageSettings;
use crate::support::AppError;

pub const VISITOR_COOKIE: &str = "nuralink_visitor";
pub const VISITOR_SESSION_MINUTES: i64 = 720;

#[derive(Debug, Clone, db::FromRow)]
pub struct VisitorSessionRow {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub email: String,
    pub name: String,
    pub hosted_domain: String,
    pub expires_at: Timestamp,
}

impl VisitorSessionRow {
    pub fn to_dto(&self) -> VisitorSessionDto {
        VisitorSessionDto {
            email: self.email.clone(),
            name: self.name.clone(),
            workspace_id: self.workspace_id,
            expires_at: self.expires_at,
        }
    }
}

fn generate_visitor_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| AppError::Internal(format!("random source unavailable: {error}")))?;
    Ok(job_center::base64_url_encode(&bytes))
}

pub fn hash_visitor_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn normalize_visitor_email(raw: &str) -> Result<String, AppError> {
    let email = raw.trim().to_lowercase();
    let valid = !email.is_empty()
        && email.len() <= 320
        && !email.chars().any(char::is_whitespace)
        && email
            .split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty() && !domain.contains('@'));
    if !valid {
        return Err(AppError::Validation {
            field: "email",
            message: "Email is invalid.".to_owned(),
        });
    }
    Ok(email)
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

pub async fn establish_visitor_session(
    workspace_id: Uuid,
    email: &str,
    hosted_domain: &str,
    name: &str,
    google_sub: &str,
) -> Result<(String, VisitorSessionDto), AppError> {
    let email = normalize_visitor_email(email)?;
    let name = truncate_chars(name.trim(), 255);
    let hosted_domain = truncate_chars(&hosted_domain.trim().to_lowercase(), 255);
    let google_sub = truncate_chars(google_sub.trim(), 255);

    let token = generate_visitor_token()?;
    let token_hash = hash_visitor_token(&token);
    let id = laravel::str::uuid7();
    let now = laravel::now();
    let created_at = now.timestamp();
    let expires_at = now.plus(VISITOR_SESSION_MINUTES.minutes()).timestamp();

    db::query!(
        "INSERT INTO visitor_sessions
         (id, workspace_id, token_hash, google_sub, email, name, hosted_domain, expires_at, created_at, last_seen_at)
         VALUES ({id}, {workspace_id}, {token_hash}, {google_sub}, {email}, {name}, {hosted_domain}, {expires_at},
                 {created_at}, {created_at})"
    )
    .insert()
    .await?;

    Ok((
        token,
        VisitorSessionDto {
            email,
            name,
            workspace_id,
            expires_at,
        },
    ))
}

pub async fn find_visitor_session(token: &str) -> Result<Option<VisitorSessionRow>, AppError> {
    let token = token.trim();
    if token.is_empty() {
        return Ok(None);
    }
    let token_hash = hash_visitor_token(token);
    let now = laravel::now().timestamp();
    let row = db::query!(
        "SELECT id, workspace_id, email, name, hosted_domain, expires_at
         FROM visitor_sessions
         WHERE token_hash = {token_hash} AND expires_at > {now}
         LIMIT 1"
    )
    .select_one_as::<VisitorSessionRow>()
    .await?;
    Ok(row)
}

pub async fn visitor_for_page(workspace_id: Uuid, token: Option<&str>) -> Result<Option<VisitorSessionDto>, AppError> {
    let Some(token) = token else {
        return Ok(None);
    };
    let Some(row) = find_visitor_session(token).await? else {
        return Ok(None);
    };
    if row.workspace_id != workspace_id {
        return Ok(None);
    }
    Ok(Some(row.to_dto()))
}

pub async fn resolve_visitor_allowed(
    page_settings: &StoredPageSettings,
    workspace_id: Uuid,
    token: Option<&str>,
) -> Result<Option<VisitorSessionDto>, AppError> {
    let Some(token) = token else {
        return Ok(None);
    };
    let Some(row) = find_visitor_session(token).await? else {
        return Ok(None);
    };
    if row.workspace_id != workspace_id {
        return Ok(None);
    }
    let workspace_allowed = google_auth::allowed_domain_for_workspace(workspace_id).await?;
    if !google_auth::visitor_email_allowed(
        &row.email,
        &row.hosted_domain,
        page_settings.google_allowed_domains.as_deref(),
        &workspace_allowed,
    ) {
        return Ok(None);
    }
    Ok(Some(row.to_dto()))
}

pub async fn visitor_sign_in_available(workspace_id: Uuid) -> bool {
    match google_auth::provider_for_workspace(workspace_id).await {
        Ok(provider) => provider.is_some(),
        Err(error) => {
            tracing::warn!(%error, workspace_id = %workspace_id, "visitor sign-in availability check failed");
            false
        }
    }
}

pub async fn validate_visitor_identity(
    workspace_id: Uuid,
    settings: &StoredPageSettings,
    email: &str,
    hosted_domain: &str,
) -> Result<bool, AppError> {
    let workspace_allowed = google_auth::allowed_domain_for_workspace(workspace_id).await?;
    Ok(google_auth::visitor_email_allowed(
        email,
        hosted_domain,
        settings.google_allowed_domains.as_deref(),
        &workspace_allowed,
    ))
}

pub async fn revoke_visitor_session(token: &str) -> Result<(), AppError> {
    let token = token.trim();
    if token.is_empty() {
        return Ok(());
    }
    let token_hash = hash_visitor_token(token);
    db::query!("DELETE FROM visitor_sessions WHERE token_hash = {token_hash}")
        .delete()
        .await?;
    Ok(())
}

pub fn extract_visitor_token_from_cookie_header(cookie_header: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        if name.trim() == VISITOR_COOKIE {
            let value = value.trim().trim_matches('"');
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

pub fn visitor_cookie_header(token: &str, secure: bool) -> String {
    format!(
        "{}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        VISITOR_COOKIE,
        VISITOR_SESSION_MINUTES * 60,
        if secure { "; Secure" } else { "" }
    )
}
