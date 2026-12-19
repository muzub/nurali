use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::auth::Principal;
use crate::dto::auth::AuthUserDto;
use crate::dto::google_auth::PublicGoogleAuthDto;
use crate::services::{google_auth, workspace_settings};

const GOOGLE_AUTH_ERROR_CODES: &[&str] = &[
    "invalid_state",
    "access_denied",
    "provider_error",
    "domain_rejected",
    "account_not_linked",
    "google_unavailable",
];

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<Principal> = request.user().await?;
        let auth_user = user.as_ref().map(AuthUserDto::from);
        let google_auth_status = google_auth::public_status().await.unwrap_or(PublicGoogleAuthDto {
            configured: false,
            enabled: false,
            allowed_domain: "ui.ac.id".to_owned(),
        });
        let google_auth_error = extract_google_auth_error(request);
        let features = match user.as_ref() {
            Some(principal) => workspace_settings::feature_flags(principal.workspace_id)
                .await
                .unwrap_or_default(),
            None => Default::default(),
        };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": auth_user }),
            features,
            google_auth => google_auth_status,
            google_auth_error,
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

fn extract_google_auth_error(request: &Request) -> Option<String> {
    let query = request.uri().query()?;
    let mut error = None;
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        if key == "google_auth_error" {
            let code = value.trim();
            if GOOGLE_AUTH_ERROR_CODES.contains(&code) {
                error = Some(code.to_owned());
            }
        }
    }
    error
}
