use laravel::config::social::Credentials;
use laravel::crypt;
use laravel::db;
use laravel::str::Uuid;

use crate::auth::{NuralinkUsers, Principal};
use crate::dto::google_auth::PublicGoogleAuthDto;
use crate::support::AppError;

pub const DEFAULT_ALLOWED_DOMAIN: &str = "ui.ac.id";

#[derive(Debug, Clone)]
pub struct GoogleProvider {
    pub workspace_id: Option<Uuid>,
    pub credentials: Option<Credentials>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoogleLoginError {
    DomainRejected,
    AccountNotLinked,
}

pub enum ChoosePrincipal {
    Authenticated(Box<Principal>),
    DomainRejected,
    AccountNotLinked,
}

#[derive(db::FromRow)]
struct GoogleProviderRow {
    id: Uuid,
    google_auth_allowed_domain: String,
    google_oauth_client_id: String,
    google_oauth_client_secret_enc: String,
    google_oauth_redirect_uri: String,
}

struct ResolvedGoogleProvider {
    workspace_id: Option<Uuid>,
    allowed_domain: String,
    credentials: Option<Credentials>,
}

#[derive(db::FromRow)]
struct LoginCandidateRow {
    workspace_id: Uuid,
    google_auth_allowed_domain: String,
}

pub async fn public_status() -> Result<PublicGoogleAuthDto, AppError> {
    Ok(match resolve_google_provider().await? {
        Some(provider) => PublicGoogleAuthDto {
            configured: true,
            enabled: true,
            allowed_domain: provider.allowed_domain,
        },
        None => PublicGoogleAuthDto {
            configured: false,
            enabled: false,
            allowed_domain: DEFAULT_ALLOWED_DOMAIN.to_owned(),
        },
    })
}

pub async fn resolve_provider() -> Result<Option<GoogleProvider>, AppError> {
    Ok(resolve_google_provider().await?.map(|resolved| GoogleProvider {
        workspace_id: resolved.workspace_id,
        credentials: resolved.credentials,
    }))
}

async fn resolve_google_provider() -> Result<Option<ResolvedGoogleProvider>, AppError> {
    let rows = db::query!(
        "SELECT w.id, w.google_auth_allowed_domain, w.google_oauth_client_id,
                w.google_oauth_client_secret_enc, w.google_oauth_redirect_uri
         FROM workspaces w
         JOIN workspace_features f ON f.workspace_id = w.id
         WHERE f.feature_key = 'googleSignIn'
           AND f.is_enabled = true
           AND trim(w.google_oauth_client_id) <> ''
           AND trim(w.google_oauth_client_secret_enc) <> ''
           AND trim(w.google_oauth_redirect_uri) <> ''
         ORDER BY w.updated_at DESC, w.id DESC"
    )
    .select_as::<GoogleProviderRow>()
    .await?;

    for row in rows {
        let secret = match crypt::decrypt_string(&row.google_oauth_client_secret_enc) {
            Ok(secret) if !secret.trim().is_empty() => secret,
            Ok(_) => {
                tracing::warn!(workspace_id = %row.id, "google oauth client secret is empty; skipping workspace");
                continue;
            }
            Err(error) => {
                tracing::warn!(
                    workspace_id = %row.id,
                    %error,
                    "google oauth client secret could not be decrypted; skipping workspace"
                );
                continue;
            }
        };
        let allowed_domain = if row.google_auth_allowed_domain.trim().is_empty() {
            DEFAULT_ALLOWED_DOMAIN.to_owned()
        } else {
            row.google_auth_allowed_domain.trim().to_owned()
        };

        return Ok(Some(ResolvedGoogleProvider {
            workspace_id: Some(row.id),
            allowed_domain,
            credentials: Some(Credentials {
                client_id: row.google_oauth_client_id.trim().to_owned(),
                client_secret: secret,
                redirect: Some(row.google_oauth_redirect_uri.trim().to_owned()),
            }),
        }));
    }

    if laravel::config().social.client("google").is_some() {
        return Ok(Some(ResolvedGoogleProvider {
            workspace_id: None,
            allowed_domain: DEFAULT_ALLOWED_DOMAIN.to_owned(),
            credentials: None,
        }));
    }

    Ok(None)
}

pub fn google_email_allowed(email: &str, hosted_domain: &str, allowed_domain: &str) -> bool {
    let email = email.trim().to_lowercase();
    if email.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, email_domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty() || email_domain.is_empty() || email_domain.contains('@') {
        return false;
    }

    let allowed_raw = allowed_domain.trim();
    let allowed_raw = if allowed_raw.is_empty() {
        DEFAULT_ALLOWED_DOMAIN
    } else {
        allowed_raw
    };
    let mut entries: Vec<String> = allowed_raw
        .split(',')
        .map(|entry| entry.trim().to_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect();
    if entries.is_empty() {
        entries.push(DEFAULT_ALLOWED_DOMAIN.to_owned());
    }
    if entries.iter().any(|entry| entry == "*") {
        return true;
    }

    let hosted = hosted_domain.trim().to_lowercase();
    entries.iter().any(|entry| {
        if entry.as_str() != email_domain {
            return false;
        }
        if entry == "gmail.com" {
            return true;
        }
        !hosted.is_empty() && (hosted.as_str() == email_domain || hosted.as_str() == entry.as_str())
    })
}

pub async fn complete_login(
    provider_workspace: Option<Uuid>,
    verified_email: &str,
    hosted_domain: &str,
) -> Result<ChoosePrincipal, AppError> {
    Ok(
        match authenticate_member(provider_workspace, verified_email, hosted_domain).await? {
            Ok(principal) => ChoosePrincipal::Authenticated(Box::new(principal)),
            Err(GoogleLoginError::DomainRejected) => ChoosePrincipal::DomainRejected,
            Err(GoogleLoginError::AccountNotLinked) => ChoosePrincipal::AccountNotLinked,
        },
    )
}

async fn authenticate_member(
    provider_workspace: Option<Uuid>,
    verified_email: &str,
    hosted_domain: &str,
) -> Result<Result<Principal, GoogleLoginError>, AppError> {
    let email = verified_email.trim().to_lowercase();
    let user_id: Option<Uuid> = db::query!("SELECT id FROM users WHERE is_active = true AND lower(email) = {email}")
        .select_one_as()
        .await?;
    let Some(user_id) = user_id else {
        return Ok(Err(GoogleLoginError::AccountNotLinked));
    };

    let mut candidates = db::query!(
        "SELECT m.workspace_id, w.google_auth_allowed_domain
         FROM memberships m
         JOIN workspaces w ON w.id = m.workspace_id
         JOIN workspace_features f ON f.workspace_id = m.workspace_id
         WHERE m.user_id = {user_id}
           AND m.is_active = true
           AND f.feature_key = 'googleSignIn'
           AND f.is_enabled = true
         ORDER BY m.joined_at ASC, m.workspace_id ASC"
    )
    .select_as::<LoginCandidateRow>()
    .await?;

    if let Some(workspace_id) = provider_workspace {
        candidates.retain(|candidate| candidate.workspace_id == workspace_id);
        if candidates.is_empty() {
            return Ok(Err(GoogleLoginError::AccountNotLinked));
        }
    }

    let mut domain_rejected = false;
    for candidate in candidates {
        let allowed_domain = if candidate.google_auth_allowed_domain.trim().is_empty() {
            DEFAULT_ALLOWED_DOMAIN
        } else {
            candidate.google_auth_allowed_domain.trim()
        };
        if !google_email_allowed(&email, hosted_domain, allowed_domain) {
            domain_rejected = true;
            continue;
        }
        if let Some(principal) = NuralinkUsers.find_in_workspace(user_id, candidate.workspace_id).await? {
            return Ok(Ok(principal));
        }
    }

    if domain_rejected {
        Ok(Err(GoogleLoginError::DomainRejected))
    } else {
        Ok(Err(GoogleLoginError::AccountNotLinked))
    }
}
