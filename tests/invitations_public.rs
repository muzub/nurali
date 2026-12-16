mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use support::{create_member, create_workspace, demo_id, load_principal, seed_demo};

#[derive(db::FromRow)]
struct StoredUser {
    email: String,
    name: String,
    color: String,
    phone: String,
    is_active: bool,
}

#[derive(db::FromRow)]
struct StoredMembership {
    role_id: String,
    is_active: bool,
}

#[derive(db::FromRow)]
struct StoredInvitationState {
    status: String,
    accepted_at: Option<Timestamp>,
    accepted_user_id: Option<Uuid>,
}

async fn create_invitation_api(app: &Application, token: &str, body: serde_json::Value) -> (Uuid, String, String) {
    let response = app.post("/api/v1/workspace/invitations").token(token).json(body).await;
    response.assert_created();
    let json = response.json();
    let id = demo_id(json["invitation"]["id"].as_str().expect("invitation id"));
    let raw_token = json["token"].as_str().expect("invitation token").to_owned();
    let expires_at = json["invitation"]["expires_at"]
        .as_str()
        .expect("invitation expiry")
        .to_owned();
    (id, raw_token, expires_at)
}

async fn invitation_state(invitation_id: Uuid) -> laravel::Result<StoredInvitationState> {
    let state: Option<StoredInvitationState> = db::query!(
        "SELECT status, accepted_at, accepted_user_id FROM workspace_invitations WHERE id = {invitation_id}"
    )
    .select_one_as()
    .await?;
    Ok(state.expect("invitation exists"))
}

#[laravel::test]
async fn public_invitation_lookup_returns_activation_details_and_rejects_inactive_tokens(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_invitation_id, token, expires_at) = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "email": "Invitee@Example.TEST",
            "role_id": "data_analyst",
            "project_ids": [DEMO_PROJECT_PRODI_ID]
        }),
    )
    .await;

    let lookup = app.get(format!("/api/v1/public/invitations/{token}")).await;
    lookup
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("existing_account", false)
        .assert_json_path("valid", true)
        .assert_json_path("email", "invitee@example.test")
        .assert_json_path("workspace_name", "PSB FEB UI")
        .assert_json_path("role_name", "Data Analyst")
        .assert_json_path("expires_at", expires_at.as_str())
        .assert_json_missing_path("token")
        .assert_json_missing_path("role_id")
        .assert_json_missing_path("project_ids")
        .assert_json_missing_path("invited_by");

    app.get(format!("/api/v1/public/invitations/%20{token}%20"))
        .await
        .assert_ok()
        .assert_json_path("email", "invitee@example.test");
    app.get("/api/v1/public/invitations/%20%20")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TOKEN")
        .assert_json_path("message", "Invitation token is required");

    let missing_token = "f".repeat(64);
    app.get(format!("/api/v1/public/invitations/{missing_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND")
        .assert_json_path("message", "invitation not found");

    let (revoked_id, revoked_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "revoked.lookup@example.test" })).await;
    app.delete(format!("/api/v1/workspace/invitations/{revoked_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get(format!("/api/v1/public/invitations/{revoked_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let (replaced_id, old_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "replaced.lookup@example.test" })).await;
    let resent = app
        .post(format!("/api/v1/workspace/invitations/{replaced_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    resent.assert_created();
    let new_token = resent.json()["token"].as_str().expect("replacement token").to_owned();
    app.get(format!("/api/v1/public/invitations/{old_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    app.get(format!("/api/v1/public/invitations/{new_token}"))
        .await
        .assert_ok()
        .assert_json_path("email", "replaced.lookup@example.test");

    let (accepted_id, accepted_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "accepted.lookup@example.test" })).await;
    db::query!("UPDATE workspace_invitations SET status = 'accepted', accepted_at = now() WHERE id = {accepted_id}")
        .update()
        .await?;
    app.get(format!("/api/v1/public/invitations/{accepted_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let (expired_id, expired_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "expired.lookup@example.test" })).await;
    db::query!("UPDATE workspace_invitations SET expires_at = now() WHERE id = {expired_id}")
        .update()
        .await?;
    app.get(format!("/api/v1/public/invitations/{expired_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let (long_expired_id, long_expired_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "old.expired@example.test" })).await;
    db::query!("UPDATE workspace_invitations SET expires_at = now() - interval '1 hour' WHERE id = {long_expired_id}")
        .update()
        .await?;
    app.get(format!("/api/v1/public/invitations/{long_expired_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn public_invitation_marks_existing_accounts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-existing-invitation").await?;
    create_member(
        other_workspace,
        "existing@example.test",
        "Existing Name",
        "field_staff",
        &[],
    )
    .await?;

    let (_, token, _) = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "Existing@Example.TEST", "role_id": "data_analyst" }),
    )
    .await;

    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_ok()
        .assert_json_path("existing_account", true)
        .assert_json_path("valid", true)
        .assert_json_path("email", "existing@example.test")
        .assert_json_path("workspace_name", "PSB FEB UI")
        .assert_json_path("role_name", "Data Analyst");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_creates_new_user_membership_projects_and_allows_login(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let (invitation_id, token, _) = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "email": "new.staff@example.test",
            "role_id": "content_editor",
            "project_ids": [DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_ARSIP_ID]
        }),
    )
    .await;

    let accepted = app
        .post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 110])
        .json(json!({ "name": "  New Staff  ", "password": "secret-pass-123" }))
        .await;
    accepted
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("accepted", true)
        .assert_json_path("workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("email", "new.staff@example.test")
        .assert_json_path("name", "New Staff")
        .assert_json_path("role_id", "content_editor")
        .assert_json_path("workspace_name", "PSB FEB UI");
    let body = accepted.json();
    let user_id = demo_id(body["user_id"].as_str().expect("accepted user id"));
    assert_ne!(user_id, admin_id);

    app.post("/login")
        .form([("email", "new.staff@example.test"), ("password", "wrong-password")])
        .await
        .assert_guest();
    app.get("/projects")
        .with_cookies_from(&accepted)
        .await
        .assert_redirect_to("/login");

    let stored_user: Option<StoredUser> =
        db::query!("SELECT email, name, color, phone, is_active FROM users WHERE id = {user_id}")
            .select_one_as()
            .await?;
    let stored_user = stored_user.expect("created user");
    assert_eq!(stored_user.email, "new.staff@example.test");
    assert_eq!(stored_user.name, "New Staff");
    assert_eq!(stored_user.color, "#10b981");
    assert_eq!(stored_user.phone, "");
    assert!(stored_user.is_active);

    let password_hash: Option<String> =
        db::query!("SELECT password_hash FROM password_credentials WHERE user_id = {user_id}")
            .select_one_as()
            .await?;
    let password_hash = password_hash.expect("password credential");
    assert_ne!(password_hash, "secret-pass-123");
    assert!(password_hash.starts_with("$2"));
    assert!(laravel::hash::check("secret-pass-123", password_hash.as_str()).await);
    assert!(!laravel::hash::check("wrong-password", password_hash.as_str()).await);

    let membership: Option<StoredMembership> = db::query!(
        "SELECT role_id, is_active FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}"
    )
    .select_one_as()
    .await?;
    let membership = membership.expect("workspace membership");
    assert_eq!(membership.role_id, "content_editor");
    assert!(membership.is_active);

    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {user_id}
         ORDER BY project_id"
    )
    .select_as::<Uuid>()
    .await?;
    let mut expected_projects = vec![demo_id(DEMO_PROJECT_PRODI_ID), demo_id(DEMO_PROJECT_ARSIP_ID)];
    expected_projects.sort();
    assert_eq!(project_ids, expected_projects);

    let state = invitation_state(invitation_id).await?;
    assert_eq!(state.status, "accepted");
    assert!(state.accepted_at.is_some());
    assert_eq!(state.accepted_user_id, Some(user_id));

    app.assert_database_count("users", 3).await;
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let new_principal = load_principal(user_id, workspace_id).await;
    app.post("/login")
        .form([("email", "new.staff@example.test"), ("password", "secret-pass-123")])
        .await
        .assert_redirect_to("/projects")
        .assert_authenticated_as(&new_principal);

    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 111])
        .json(json!({ "name": "Again", "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "invitation has already been accepted");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_validates_new_account_input(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (invitation_id, token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "validate@example.test" })).await;
    let path = format!("/api/v1/public/invitations/{token}/accept");

    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST");

    for body in [
        json!({ "name": "Example" }),
        json!({ "name": "Example", "password": "" }),
    ] {
        app.post(&path)
            .with_ip([203, 0, 113, 112])
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "ACCEPT_FAILED")
            .assert_json_path("message", "password is required");
    }

    let long_name = "n".repeat(256);
    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .json(json!({ "name": long_name, "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "name may not be greater than 255 characters");

    for body in [
        json!({ "password": "secret-pass-123" }),
        json!({ "name": "   ", "password": "secret-pass-123" }),
    ] {
        app.post(&path)
            .with_ip([203, 0, 113, 112])
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "ACCEPT_FAILED")
            .assert_json_path("message", "name is required");
    }

    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .json(json!({ "name": "Example", "password": "1234567" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "password must be at least 8 characters long");

    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .json(json!({ "name": "Example", "password": "éééa" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "password must be at least 8 characters long");

    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .json(json!({ "name": "Example", "password": "a".repeat(73) }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "password may not be greater than 72 bytes");

    app.post(&path)
        .with_ip([203, 0, 113, 112])
        .json(json!({ "name": "Example", "password": "é".repeat(37) }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "password may not be greater than 72 bytes");

    app.assert_database_count("users", 2).await;
    app.assert_database_count("memberships", 2).await;
    let state = invitation_state(invitation_id).await?;
    assert_eq!(state.status, "pending");
    assert_eq!(state.accepted_at, None);
    assert_eq!(state.accepted_user_id, None);

    let (max_password_id, max_password_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "max.password@example.test" })).await;
    app.post(format!("/api/v1/public/invitations/{max_password_token}/accept"))
        .with_ip([203, 0, 113, 113])
        .json(json!({ "name": "Max Password", "password": "a".repeat(72) }))
        .await
        .assert_ok()
        .assert_json_path("accepted", true)
        .assert_json_path("email", "max.password@example.test");
    assert_eq!(invitation_state(max_password_id).await?.status, "accepted");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_rejects_unknown_revoked_and_expired_tokens(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let unknown_token = "e".repeat(64);
    app.post(format!("/api/v1/public/invitations/{unknown_token}/accept"))
        .with_ip([203, 0, 113, 114])
        .json(json!({ "name": "Nobody", "password": "secret-pass-123" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    app.post("/api/v1/public/invitations/%20%20/accept")
        .with_ip([203, 0, 113, 114])
        .json(json!({ "name": "Nobody", "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_TOKEN");

    let (revoked_id, revoked_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "revoked.accept@example.test" })).await;
    app.delete(format!("/api/v1/workspace/invitations/{revoked_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post(format!("/api/v1/public/invitations/{revoked_token}/accept"))
        .with_ip([203, 0, 113, 114])
        .json(json!({ "name": "Revoked", "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "invitation has been revoked");
    assert_eq!(invitation_state(revoked_id).await?.status, "revoked");

    let (expired_id, expired_token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "expired.accept@example.test" })).await;
    db::query!("UPDATE workspace_invitations SET expires_at = now() WHERE id = {expired_id}")
        .update()
        .await?;
    app.post(format!("/api/v1/public/invitations/{expired_token}/accept"))
        .with_ip([203, 0, 113, 114])
        .json(json!({ "name": "Expired", "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "invitation has expired");
    let state = invitation_state(expired_id).await?;
    assert_eq!(state.status, "pending");
    assert_eq!(state.accepted_at, None);

    app.assert_database_count("users", 2).await;
    Ok(())
}

#[laravel::test]
async fn accept_invitation_for_existing_account_requires_current_password_and_adds_membership(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let other_workspace = create_workspace("Other", "other-existing-accept").await?;
    let existing = create_member(
        other_workspace,
        "existing@example.test",
        "Existing Name",
        "field_staff",
        &[],
    )
    .await?;
    let existing_id = existing.user.id;
    let existing_id_text = existing_id.to_string();
    app.assert_database_count("users", 3).await;

    let (invitation_id, token, _) = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "email": "Existing@Example.TEST",
            "role_id": "data_analyst",
            "project_ids": [DEMO_PROJECT_KEMAHASISWAAN_ID]
        }),
    )
    .await;
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_ok()
        .assert_json_path("existing_account", true)
        .assert_json_path("email", "existing@example.test")
        .assert_json_path("role_name", "Data Analyst");

    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 115])
        .json(json!({ "name": "Should Be Ignored", "password": "wrong-password" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVITATION_AUTH_REQUIRED")
        .assert_json_path("message", "invitation auth required");
    assert_eq!(invitation_state(invitation_id).await?.status, "pending");

    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 115])
        .json(json!({ "name": "Should Be Ignored", "password": "password" }))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("accepted", true)
        .assert_json_path("user_id", existing_id_text.as_str())
        .assert_json_path("workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("email", "existing@example.test")
        .assert_json_path("name", "Existing Name")
        .assert_json_path("role_id", "data_analyst")
        .assert_json_path("workspace_name", "PSB FEB UI");

    app.assert_database_count("users", 3).await;
    let stored_name: Option<String> = db::query!("SELECT name FROM users WHERE id = {existing_id}")
        .select_one_as()
        .await?;
    assert_eq!(stored_name.as_deref(), Some("Existing Name"));

    let role_id: Option<String> =
        db::query!("SELECT role_id FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {existing_id}")
            .select_one_as()
            .await?;
    assert_eq!(role_id.as_deref(), Some("data_analyst"));
    let active: Option<bool> =
        db::query!("SELECT is_active FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {existing_id}")
            .select_one_as()
            .await?;
    assert_eq!(active, Some(true));
    let old_membership: Option<String> = db::query!(
        "SELECT role_id FROM memberships WHERE workspace_id = {other_workspace} AND user_id = {existing_id}"
    )
    .select_one_as()
    .await?;
    assert_eq!(old_membership.as_deref(), Some("field_staff"));

    let project_ids: Vec<Uuid> = db::query!(
        "SELECT project_id FROM project_memberships
         WHERE workspace_id = {workspace_id} AND user_id = {existing_id}"
    )
    .select_as::<Uuid>()
    .await?;
    assert_eq!(project_ids, vec![demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID)]);

    let state = invitation_state(invitation_id).await?;
    assert_eq!(state.status, "accepted");
    assert!(state.accepted_at.is_some());
    assert_eq!(state.accepted_user_id, Some(existing_id));

    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 115])
        .json(json!({ "password": "password" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "invitation has already been accepted");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_existing_account_without_password_requires_credentials(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let user_id = laravel::str::uuid7();
    let email = "nopass.global@example.test";
    db::query!(
        "INSERT INTO users (id, email, name, color, is_active, phone, created_at, updated_at)
         VALUES ({user_id}, {email}, 'No Password', '#10b981', true, '', now(), now())"
    )
    .insert()
    .await?;

    let (invitation_id, token, _) = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": email })).await;
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_ok()
        .assert_json_path("existing_account", true);
    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 116])
        .json(json!({ "password": "secret-pass-123" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVITATION_AUTH_REQUIRED");

    app.assert_database_count("users", 3).await;
    let membership_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {user_id}"
    )
    .select_one_as()
    .await?;
    assert_eq!(membership_count, Some(0));
    assert_eq!(invitation_state(invitation_id).await?.status, "pending");
    Ok(())
}

#[laravel::test]
async fn expired_invitations_follow_the_application_clock_for_list_lookup_accept_and_reinvite(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (_, token, _) =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "clock.expiry@example.test" })).await;

    app.travel(25.hours());

    app.get("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("invitations", 0);
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    app.post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 122])
        .json(json!({ "name": "Late", "password": "secret-pass-123" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "ACCEPT_FAILED")
        .assert_json_path("message", "invitation has expired");

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "clock.expiry@example.test" }))
        .await
        .assert_created()
        .assert_json_path("invitation.email", "clock.expiry@example.test");

    Ok(())
}

#[laravel::test]
async fn accept_invitation_is_rate_limited_per_ip_before_payload_decoding(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let unknown_token = "d".repeat(64);
    let path = format!("/api/v1/public/invitations/{unknown_token}/accept");

    for _ in 0..10 {
        app.post(&path)
            .with_ip([203, 0, 113, 120])
            .json(json!({ "name": "Nobody", "password": "secret-pass-123" }))
            .await
            .assert_not_found()
            .assert_json_path("code", "INVITATION_NOT_FOUND");
    }

    app.post(&path)
        .with_ip([203, 0, 113, 120])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post(&path)
        .with_ip([203, 0, 113, 121])
        .json(json!({ "name": "Nobody", "password": "secret-pass-123" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    for _ in 0..12 {
        app.get(format!("/api/v1/public/invitations/{unknown_token}"))
            .with_ip([203, 0, 113, 120])
            .await
            .assert_not_found()
            .assert_json_path("code", "INVITATION_NOT_FOUND");
    }

    Ok(())
}
