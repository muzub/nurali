use laravel::auth::Authenticated;
use laravel::axum::body::Bytes;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::auth::Principal;
use crate::dto::invitations::CreateInvitationRequest;
use crate::dto::projects::ListProjectsInput;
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

fn decode_create_request(body: &[u8]) -> Result<CreateInvitationRequest, AppError> {
    serde_json::from_slice(body).map_err(|error| AppError::InvalidRequest(format!("invalid request body: {error}")))
}
