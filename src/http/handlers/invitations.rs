use laravel::auth::{Auth, Authenticated};
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::auth::{NuralinkUsers, Principal};
use crate::dto::invitations::{AcceptInvitationRequest, CreateInvitationRequest};
use crate::dto::projects::ListProjectsInput;
use crate::http::handlers::projects;
use crate::services::{invitations as invitation_service, projects as project_service, roles as role_service};
use crate::support::errors::web_validation;
use crate::support::{AppError, parse_uuid};

pub async fn index(Authenticated(principal): Authenticated<Principal>) -> laravel::Result<Page> {
    let auth = principal.auth_user();
    let list = invitation_service::list_invitations(&auth).await?;
    let roles = role_service::list(&auth).await?.roles;
    let projects = project_service::list(&auth, ListProjectsInput { include_archived: true })
        .await?
        .projects;
    let abilities = invitation_service::abilities(&auth);

    Ok(inertia::render(
        "People/Invitations",
        props! {
            invitations => list.invitations,
            roles,
            projects,
            abilities,
        },
    ))
}

pub async fn store(Authenticated(principal): Authenticated<Principal>, body: Bytes) -> laravel::Result<Redirect> {
    let auth = principal.auth_user();
    let request: CreateInvitationRequest = decode_create_request(body.as_ref()).map_err(web_validation)?;
    let response = invitation_service::create_invitation(&auth, request)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Invitation created.")?;
    inertia::flash("invite_url", format!("/activate/{}", response.token))?;

    Ok(Redirect::to("/people/invitations"))
}

pub async fn resend(
    Authenticated(principal): Authenticated<Principal>,
    Params(invitation): Params<String>,
) -> laravel::Result<Redirect> {
    let invitation_id = parse_uuid(&invitation).map_err(web_validation)?;
    let auth = principal.auth_user();
    let response = invitation_service::resend_invitation(&auth, invitation_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Invitation resent.")?;
    inertia::flash("invite_url", format!("/activate/{}", response.token))?;

    Ok(Redirect::to("/people/invitations"))
}

pub async fn destroy(
    Authenticated(principal): Authenticated<Principal>,
    Params(invitation): Params<String>,
) -> laravel::Result<Redirect> {
    let invitation_id = parse_uuid(&invitation).map_err(web_validation)?;
    let auth = principal.auth_user();
    invitation_service::revoke_invitation(&auth, invitation_id)
        .await
        .map_err(web_validation)?;

    inertia::flash("toast", "Invitation revoked.")?;

    Ok(Redirect::to("/people/invitations"))
}

pub async fn activate(Params(token): Params<String>) -> Page {
    inertia::render("Invitations/Activate", props! { token })
}

/// Accepts an invitation through the web session and signs the accepted member in immediately.
pub async fn accept(auth: Auth<Principal>, Params(token): Params<String>, body: Bytes) -> laravel::Result<Redirect> {
    let request: AcceptInvitationRequest = if body.is_empty() {
        AcceptInvitationRequest::default()
    } else {
        serde_json::from_slice(body.as_ref())
            .map_err(|_| web_validation(AppError::InvalidRequest("invalid request body".to_owned())))?
    };
    let response = invitation_service::accept_invitation(&token, request)
        .await
        .map_err(invitation_web_error)?;
    let Some(principal) = NuralinkUsers
        .find_in_workspace(response.user_id, response.workspace_id)
        .await?
    else {
        inertia::flash("toast", "Undangan diterima. Silakan masuk.")?;
        return Ok(Redirect::to("/login"));
    };
    match auth.login(&principal).await {
        Ok(()) => {
            inertia::flash("toast", "Undangan diterima. Selamat datang di Nuralink.")?;
            Ok(Redirect::intended(projects::index, ()))
        }
        Err(error) => {
            tracing::warn!(%error, "invitation accepted but automatic sign-in failed");
            inertia::flash("toast", "Undangan diterima. Silakan masuk.")?;
            Ok(Redirect::to("/login"))
        }
    }
}

fn invitation_web_error(error: AppError) -> laravel::Error {
    match error {
        AppError::InvitationAuthRequired => InvalidInput::new()
            .with("password", "Kata sandi akun yang ada tidak sesuai.")
            .into(),
        AppError::InvitationNotFound => InvalidInput::new()
            .with("general", "Undangan tidak ditemukan atau sudah kedaluwarsa.")
            .into(),
        other => web_validation(other),
    }
}

fn decode_create_request(body: &[u8]) -> Result<CreateInvitationRequest, AppError> {
    serde_json::from_slice(body).map_err(|error| AppError::InvalidRequest(format!("invalid request body: {error}")))
}
