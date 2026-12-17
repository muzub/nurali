use laravel::auth::Auth;
use laravel::auth::social::{self, Provider};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

use crate::auth::Principal;
use crate::http::handlers::projects;
use crate::services::google_auth::{self, ChoosePrincipal};
use crate::support::AppError;

pub async fn redirect(request: Request) -> laravel::Result<Redirect> {
    let key = format!("google-auth-start:{}", request.ip());
    match rate_limit::attempt(&key, Limit::per_minute(20)).await {
        Ok(Ok(_)) => {}
        Ok(Err(_)) | Err(_) => return Err(AppError::RateLimited.into()),
    }

    let Some(provider) = google_auth::resolve_provider().await? else {
        return Ok(login_error("google_unavailable"));
    };

    let pending = social::provider(Provider::GOOGLE);
    let pending = match provider.credentials {
        Some(credentials) => pending.client(credentials),
        None => pending,
    };

    pending.with([("prompt", "select_account")]).redirect()
}

pub async fn callback(auth: Auth<Principal>) -> laravel::Result<Redirect> {
    let Some(provider) = google_auth::resolve_provider().await? else {
        return Ok(login_error("google_unavailable"));
    };

    let pending = social::provider(Provider::GOOGLE);
    let pending = match provider.credentials {
        Some(credentials) => pending.client(credentials),
        None => pending,
    };

    let profile = match pending.user().await {
        Ok(profile) => profile,
        Err(social::Error::Denied) => return Ok(login_error("access_denied")),
        Err(social::Error::InvalidState) => return Ok(login_error("invalid_state")),
        Err(social::Error::Provider(error)) => {
            tracing::warn!(%error, "google sign-in provider error");
            return Ok(login_error("provider_error"));
        }
        Err(social::Error::UnknownProvider(_) | social::Error::NotConfigured(_)) => {
            return Ok(login_error("google_unavailable"));
        }
    };

    let Some(email) = profile.verified_email() else {
        return Ok(login_error("domain_rejected"));
    };
    let hosted_domain = profile.raw.get("hd").and_then(|value| value.as_str()).unwrap_or("");

    match google_auth::complete_login(provider.workspace_id, email, hosted_domain).await? {
        ChoosePrincipal::Authenticated(principal) => {
            auth.login(principal.as_ref()).await?;
            Ok(Redirect::intended(projects::index, ()))
        }
        ChoosePrincipal::DomainRejected => Ok(login_error("domain_rejected")),
        ChoosePrincipal::AccountNotLinked => Ok(login_error("account_not_linked")),
    }
}

fn login_error(code: &str) -> Redirect {
    Redirect::to(format!("/login?google_auth_error={code}"))
}
