mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use app::services::invitations;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{create_member, create_role, create_workspace, demo_id, principal, seed_demo};

#[derive(db::FromRow)]
struct StoredInvitation {
    token_hash: String,
    status: String,
    role_id: String,
    project_ids: String,
    expires_at: Timestamp,
    created_at: Timestamp,
}

async fn create_invitation_api(app: &Application, body: serde_json::Value) -> (Uuid, String) {
    let response = app
        .post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(body)
        .await;
    response.assert_created();
    let json = response.json();
    (
        demo_id(json["invitation"]["id"].as_str().expect("invitation id")),
        json["token"].as_str().expect("invitation token").to_owned(),
    )
}

async fn stored_invitation(invitation_id: Uuid) -> laravel::Result<StoredInvitation> {
    let row: Option<StoredInvitation> = db::query!(
        "SELECT token_hash, status, role_id, COALESCE(project_ids, '[]'::jsonb)::text AS project_ids,
                expires_at, created_at
         FROM workspace_invitations WHERE id = {invitation_id}"
    )
    .select_one_as()
    .await?;
    Ok(row.expect("stored invitation"))
}

fn inertia_page_json(response: &TestResponse) -> serde_json::Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

fn invite_url_from_page(response: &TestResponse) -> String {
    let page = inertia_page_json(response);
    page["flash"]["invite_url"]
        .as_str()
        .expect("flash invite_url")
        .to_owned()
}

fn token_from_invite_url(invite_url: &str) -> &str {
    invite_url
        .strip_prefix("/activate/")
        .unwrap_or_else(|| panic!("unexpected invite_url: {invite_url}"))
}

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_invitations_management_but_activation_page_is_public(
    app: Application,
) {
    app.get("/people/invitations").await.assert_redirect_to("/login");

    app.get("/activate/some-token")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Invitations/Activate")
        .equals("token", "some-token");

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(
        root.join("resources/js/pages/People/Invitations.tsx").exists(),
        "People/Invitations page component exists"
    );
    assert!(
        root.join("resources/js/pages/Invitations/Activate.tsx").exists(),
        "Invitations/Activate page component exists"
    );
}

#[laravel::test]
async fn web_admin_invitations_page_renders_props_and_custom_users_can_view_it(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_invitation_api(
        &app,
        json!({
            "email": "listed@example.test",
            "role_id": "content_editor",
            "project_ids": [DEMO_PROJECT_PRODI_ID]
        }),
    )
    .await;

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.get("/people/invitations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 1)
        .equals("invitations.0.email", "listed@example.test")
        .equals("invitations.0.workspace_id", DEMO_WORKSPACE_ID)
        .equals("invitations.0.workspace_name", "PSB FEB UI")
        .equals("invitations.0.role_id", "content_editor")
        .equals("invitations.0.role_name", "Content Editor")
        .equals("invitations.0.project_ids", json!([DEMO_PROJECT_PRODI_ID]))
        .equals("invitations.0.invited_by", DEMO_ADMIN_ID)
        .equals("invitations.0.invited_by_name", "Admin Nuralink")
        .missing("invitations.0.token")
        .has_count("roles", 5)
        .equals("roles.0.id", "super_admin")
        .equals("roles.2.id", "content_editor")
        .has_count("projects", 3)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("projects.2.id", DEMO_PROJECT_ARSIP_ID)
        .equals("projects.2.is_archived", true)
        .equals("abilities.create", true);

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    app.get("/people/invitations")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    create_role(workspace_id, "invite_manager", "Invite Manager", &["users"]).await?;
    let manager = create_member(
        workspace_id,
        "invite.manager@nuralink.test",
        "Invite Manager",
        "invite_manager",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    app.get("/people/invitations")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 1)
        .equals("invitations.0.email", "listed@example.test")
        .has_count("roles", 6)
        .equals("roles.5.id", "invite_manager")
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true);

    Ok(())
}

#[laravel::test]
async fn web_create_invitation_redirects_flashes_invite_url_and_persists_invitation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let created = app
        .post("/people/invitations")
        .acting_as(&admin)
        .json(json!({
            "email": " Web.Invitee@Example.TEST ",
            "role_id": "data_analyst",
            "project_ids": [DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_ARSIP_ID]
        }))
        .await;
    created.assert_redirect_to("/people/invitations");

    let page = app
        .get("/people/invitations")
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 1)
        .equals("invitations.0.email", "web.invitee@example.test")
        .equals("invitations.0.role_id", "data_analyst")
        .equals("invitations.0.role_name", "Data Analyst")
        .equals(
            "invitations.0.project_ids",
            json!([DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_ARSIP_ID]),
        )
        .equals("invitations.0.invited_by", DEMO_ADMIN_ID)
        .flash("toast", "Invitation created.")
        .has_flash("invite_url");
    let invite_url = invite_url_from_page(&page);
    let token = token_from_invite_url(&invite_url).to_owned();
    assert_eq!(token.len(), 64);
    assert!(
        token
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
    );

    let invitation_id: Option<Uuid> =
        db::query!("SELECT id FROM workspace_invitations WHERE email = 'web.invitee@example.test'")
            .select_one_as()
            .await?;
    let invitation_id = invitation_id.expect("web-created invitation");
    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.token_hash, invitations::hash_invitation_token(&token));
    assert_eq!(stored.status, "pending");
    assert_eq!(stored.role_id, "data_analyst");
    assert_eq!(
        serde_json::from_str::<Vec<Uuid>>(&stored.project_ids).expect("project_ids json"),
        vec![demo_id(DEMO_PROJECT_PRODI_ID), demo_id(DEMO_PROJECT_ARSIP_ID)]
    );
    let lifetime = stored.expires_at.as_second() - stored.created_at.as_second();
    assert!((86_390..=86_410).contains(&lifetime), "unexpected lifetime: {lifetime}");

    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_ok()
        .assert_json_path("email", "web.invitee@example.test")
        .assert_json_path("role_name", "Data Analyst");
    app.get(format!("/activate/{token}"))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Invitations/Activate")
        .equals("token", token.as_str());

    Ok(())
}

#[laravel::test]
async fn web_create_invitation_validates_input_maps_errors_and_enforces_delegation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "not-an-email" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "a valid email address is required");

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "missing.role@example.test", "role_id": "missing_role" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "role not found");

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({
            "email": "missing.project@example.test",
            "role_id": "field_staff",
            "project_ids": [laravel::str::uuid7()]
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "project not found");

    app.post("/people/invitations")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| {
            message.contains("invalid request body")
        });

    app.post("/people/invitations")
        .acting_as(&admin)
        .from("/people/invitations")
        .form([("email", "not-an-email")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "super.invitee@example.test", "role_id": "super_admin" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "ADMIN@NURALINK.TEST", "role_id": "content_editor" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "email is already a member of this workspace");

    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "pending.web@example.test", "role_id": "content_editor" }))
        .await
        .assert_redirect_to("/people/invitations");
    app.post("/people/invitations")
        .acting_as(&admin)
        .json(json!({ "email": "PENDING.WEB@example.test", "role_id": "data_analyst" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "an invitation for this email is already pending",
        );

    app.assert_database_count("workspace_invitations", 1).await;
    Ok(())
}

#[laravel::test]
async fn web_editor_is_forbidden_from_invitations_page_and_mutations(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (invitation_id, token_before) =
        create_invitation_api(&app, json!({ "email": "pending.editor@example.test" })).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/people/invitations")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.post("/people/invitations")
        .acting_as(&editor)
        .json(json!({ "email": "blocked.web@example.test", "role_id": "content_editor" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post(format!("/people/invitations/{invitation_id}/resend"))
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.delete(format!("/people/invitations/{invitation_id}"))
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.assert_database_count("workspace_invitations", 1).await;
    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.status, "pending");
    assert_eq!(stored.token_hash, invitations::hash_invitation_token(&token_before));
    Ok(())
}

#[laravel::test]
async fn web_resend_invitation_rotates_token_and_returns_new_invite_url_flash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (invitation_id, old_token) = create_invitation_api(&app, json!({ "email": "resend.web@example.test" })).await;

    let resent = app
        .post(format!("/people/invitations/{invitation_id}/resend"))
        .acting_as(&admin)
        .await;
    resent.assert_redirect_to("/people/invitations");

    let page = app
        .get("/people/invitations")
        .acting_as(&admin)
        .with_cookies_from(&resent)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 1)
        .equals("invitations.0.email", "resend.web@example.test")
        .flash("toast", "Invitation resent.")
        .has_flash("invite_url");
    let invite_url = invite_url_from_page(&page);
    let new_token = token_from_invite_url(&invite_url).to_owned();
    assert_eq!(new_token.len(), 64);
    assert_ne!(new_token, old_token);

    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.token_hash, invitations::hash_invitation_token(&new_token));
    app.assert_database_count("workspace_invitations", 1).await;
    app.get(format!("/api/v1/public/invitations/{old_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    app.get(format!("/api/v1/public/invitations/{new_token}"))
        .await
        .assert_ok()
        .assert_json_path("email", "resend.web@example.test");

    app.post("/people/invitations/not-a-uuid/resend")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Invalid identifier.");

    app.post("/people/invitations/not-a-uuid/resend")
        .acting_as(&admin)
        .from("/people/invitations")
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let missing_id = laravel::str::uuid7();
    app.post(format!("/people/invitations/{missing_id}/resend"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let revoked = app
        .delete(format!("/people/invitations/{invitation_id}"))
        .acting_as(&admin)
        .await;
    revoked.assert_redirect_to("/people/invitations");
    app.post(format!("/people/invitations/{invitation_id}/resend"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "This invitation is no longer pending. Refresh to see the current invitations.",
        );

    Ok(())
}

#[laravel::test]
async fn web_delete_invitation_revokes_and_returns_toast_flash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let (invitation_id, token) = create_invitation_api(&app, json!({ "email": "revoke.web@example.test" })).await;

    let deleted = app
        .delete(format!("/people/invitations/{invitation_id}"))
        .acting_as(&admin)
        .await;
    deleted.assert_redirect_to("/people/invitations");

    let page = app
        .get("/people/invitations")
        .acting_as(&admin)
        .with_cookies_from(&deleted)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 0)
        .flash("toast", "Invitation revoked.");

    assert_eq!(stored_invitation(invitation_id).await?.status, "revoked");
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    app.delete(format!("/people/invitations/{invitation_id}"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "This invitation is no longer pending. Refresh to see the current invitations.",
        );

    app.delete("/people/invitations/not-a-uuid")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Invalid identifier.");

    app.delete("/people/invitations/not-a-uuid")
        .acting_as(&admin)
        .from("/people/invitations")
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let missing_id = laravel::str::uuid7();
    app.delete(format!("/people/invitations/{missing_id}"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn web_invitations_ignore_foreign_workspace_rows(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-web-invitations").await?;
    let other_admin = create_member(other_workspace, "other.web@example.test", "Other Admin", "admin", &[]).await?;
    let other_id = laravel::str::uuid7();
    let hash = "a".repeat(64);
    let invited_by = other_admin.user.id;
    db::query!(
        "INSERT INTO workspace_invitations
         (id, workspace_id, email, role_id, project_ids, token_hash, status, invited_by, expires_at, created_at, updated_at)
         VALUES ({other_id}, {other_workspace}, 'foreign.web@example.test', 'content_editor', '[]'::jsonb,
                 {hash}, 'pending', {invited_by}, now() + interval '24 hours', now(), now())"
    )
    .insert()
    .await?;

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.get("/people/invitations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("People/Invitations")
        .has_count("invitations", 0);

    app.delete(format!("/people/invitations/{other_id}"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    assert_eq!(stored_invitation(other_id).await?.status, "pending");

    Ok(())
}

#[laravel::test]
async fn web_invitation_accept_signs_in_new_member_and_rejects_invalid_submissions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to("2026-06-01T00:00:00Z".parse::<Timestamp>().expect("timestamp"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let (invitation_id, token) = create_invitation_api(
        &app,
        json!({ "email": "auto.login@example.test", "role_id": "content_editor" }),
    )
    .await;

    // Missing name and too-short password surface as form validation errors.
    app.post(format!("/activate/{token}"))
        .json(json!({ "password": "secret12345" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "name is required");
    app.post(format!("/activate/{token}"))
        .json(json!({ "name": "Auto Login", "password": "short" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "password must be at least 8 characters long");

    // Successful activation signs the new member in and redirects to the app.
    let accepted = app
        .post(format!("/activate/{token}"))
        .json(json!({ "name": "Auto Login", "password": "secret12345" }))
        .await;
    accepted.assert_redirect_to("/projects");
    app.get("/projects")
        .with_cookies_from(&accepted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Projects/Index")
        .flash("toast", "Undangan diterima. Selamat datang di Nuralink.");

    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.status, "accepted");
    let member_count: Option<i64> = db::query!(
        "SELECT count(*)::bigint AS count FROM memberships m
         JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = {workspace_id} AND lower(u.email) = 'auto.login@example.test'"
    )
    .select_one_as()
    .await?;
    assert_eq!(member_count.unwrap_or(0), 1);

    // Replaying the activation link fails with the accepted state message.
    app.post(format!("/activate/{token}"))
        .json(json!({ "name": "Auto Login", "password": "secret12345" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "invitation has already been accepted");

    Ok(())
}
