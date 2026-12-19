mod support;

use app::models::Project;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use app::services::invitations;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo};

#[derive(db::FromRow)]
struct StoredInvitation {
    workspace_id: Uuid,
    email: String,
    role_id: String,
    project_ids: String,
    token_hash: String,
    status: String,
    invited_by: Option<Uuid>,
    expires_at: Timestamp,
    accepted_at: Option<Timestamp>,
    accepted_user_id: Option<Uuid>,
}

async fn create_invitation_api(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/workspace/invitations").token(token).json(body).await;
    response.assert_created();
    response.json()
}

async fn stored_invitation(invitation_id: Uuid) -> laravel::Result<StoredInvitation> {
    let row: Option<StoredInvitation> = db::query!(
        "SELECT workspace_id, email, role_id, COALESCE(project_ids, '[]'::jsonb)::text AS project_ids,
                token_hash, status, invited_by, expires_at, accepted_at, accepted_user_id
         FROM workspace_invitations WHERE id = {invitation_id}"
    )
    .select_one_as()
    .await?;
    Ok(row.expect("stored invitation"))
}

#[laravel::test]
async fn api_invitations_require_a_bearer_token(app: Application) {
    let invitation_id = laravel::str::uuid7();

    app.get("/api/v1/workspace/invitations")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    app.post("/api/v1/workspace/invitations")
        .json(json!({ "email": "nobody@example.test" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
}

#[laravel::test]
async fn create_invitation_returns_token_once_and_persists_only_the_hash(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);

    let now_seconds = laravel::now().timestamp().as_second();
    let created = app
        .post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "  Staff@Example.TEST  ",
            "role_id": "   ",
            "project_ids": [
                DEMO_PROJECT_PRODI_ID,
                DEMO_PROJECT_ARSIP_ID,
                DEMO_PROJECT_PRODI_ID
            ]
        }))
        .await;
    created
        .assert_created()
        .assert_json_path("invitation.workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("invitation.workspace_name", "PSB FEB UI")
        .assert_json_path("invitation.email", "staff@example.test")
        .assert_json_path("invitation.role_id", invitations::DEFAULT_INVITATION_ROLE)
        .assert_json_path("invitation.role_name", "Content Editor")
        .assert_json_path("invitation.invited_by", DEMO_ADMIN_ID)
        .assert_json_path("invitation.invited_by_name", "Admin Nuralink")
        .assert_json_path(
            "invitation.project_ids",
            json!([DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_ARSIP_ID]),
        )
        .assert_json_path("invitation.accepted_at", json!(null))
        .assert_json_missing_path("invitation.token_hash");

    let body = created.json();
    let token = body["token"].as_str().expect("raw invite token").to_owned();
    let invitation_id = demo_id(body["invitation"]["id"].as_str().expect("invitation id"));
    assert_eq!(token.len(), 64);
    assert!(
        token
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
    );

    let invitation = &body["invitation"];
    let created_at: Timestamp = invitation["created_at"]
        .as_str()
        .expect("created_at")
        .parse()
        .expect("valid created_at");
    let expires_at: Timestamp = invitation["expires_at"]
        .as_str()
        .expect("expires_at")
        .parse()
        .expect("valid expires_at");
    let delta = expires_at.as_second() - created_at.as_second();
    assert!(
        (invitations::INVITATION_LIFETIME_HOURS * 3600 - 10..=invitations::INVITATION_LIFETIME_HOURS * 3600 + 10)
            .contains(&delta),
        "unexpected invitation lifetime delta: {delta}"
    );
    assert!((expires_at.as_second() - now_seconds - 86_400).abs() <= 10);

    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.workspace_id, workspace_id);
    assert_eq!(stored.email, "staff@example.test");
    assert_eq!(stored.role_id, "content_editor");
    assert_eq!(
        serde_json::from_str::<Vec<Uuid>>(&stored.project_ids).expect("project_ids json"),
        vec![demo_id(DEMO_PROJECT_PRODI_ID), demo_id(DEMO_PROJECT_ARSIP_ID)]
    );
    assert_eq!(stored.token_hash, invitations::hash_invitation_token(&token));
    assert_ne!(stored.token_hash, token);
    assert_eq!(stored.status, "pending");
    assert_eq!(stored.invited_by, Some(admin_id));
    assert_eq!(stored.expires_at, expires_at);
    assert_eq!(stored.accepted_at, None);
    assert_eq!(stored.accepted_user_id, None);

    let listed = app.get("/api/v1/workspace/invitations").token(DEMO_API_TOKEN).await;
    listed
        .assert_ok()
        .assert_json_count_at("invitations", 1)
        .assert_json_path("invitations.0.id", invitation_id.to_string())
        .assert_json_path("invitations.0.email", "staff@example.test")
        .assert_json_path("invitations.0.role_name", "Content Editor")
        .assert_json_path("invitations.0.invited_by_name", "Admin Nuralink")
        .assert_json_missing_path("invitations.0.token")
        .assert_json_missing_path("invitations.0.token_hash");
    assert!(!listed.text().contains(&token));

    Ok(())
}

#[laravel::test]
async fn create_invitation_validates_email_json_role_and_projects(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let other_workspace = create_workspace("Other", "other-invitation-projects").await?;
    let foreign_project = Project::factory().for_workspace(other_workspace).create().await?;

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_REQUEST")
        .assert_json_path_where("message", |message: String| message.contains("invalid request body"));

    for body in [
        json!({}),
        json!({ "email": "invalid" }),
        json!({ "email": "missing domain@example" }),
        json!({ "email": "two@@example.test" }),
    ] {
        app.post("/api/v1/workspace/invitations")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INVITATION")
            .assert_json_path("message", "a valid email address is required");
    }

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "new.person@example.test", "role_id": "missing_role" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INVITATION")
        .assert_json_path("message", "role not found");

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "new.person@example.test",
            "role_id": "field_staff",
            "project_ids": [laravel::str::uuid7()]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INVITATION")
        .assert_json_path("message", "project not found");

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "new.person@example.test",
            "role_id": "field_staff",
            "project_ids": [foreign_project.id]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INVITATION")
        .assert_json_path("message", "project not found");

    app.assert_database_count("workspace_invitations", 0).await;

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "analyst@example.test",
            "role_id": "data_analyst"
        }))
        .await
        .assert_created()
        .assert_json_path("invitation.email", "analyst@example.test")
        .assert_json_path("invitation.role_id", "data_analyst")
        .assert_json_path("invitation.role_name", "Data Analyst")
        .assert_json_path("invitation.project_ids", json!([]));

    Ok(())
}

#[laravel::test]
async fn create_invitation_rejects_members_and_unexpired_duplicates_but_allows_expired_ones(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "ADMIN@NURALINK.TEST" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INVITATION")
        .assert_json_path("message", "email is already a member of this workspace");

    let first = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "staff@example.test", "role_id": "content_editor" }),
    )
    .await;
    let first_id = demo_id(first["invitation"]["id"].as_str().expect("first invitation id"));

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "STAFF@Example.test", "role_id": "data_analyst" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INVITATION")
        .assert_json_path("message", "an invitation for this email is already pending");

    app.assert_database_count("workspace_invitations", 1).await;

    db::query!("UPDATE workspace_invitations SET expires_at = now() - interval '1 hour' WHERE id = {first_id}")
        .update()
        .await?;

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "staff@example.test", "role_id": "data_analyst" }))
        .await
        .assert_created()
        .assert_json_path("invitation.email", "staff@example.test")
        .assert_json_path("invitation.role_id", "data_analyst");

    app.assert_database_count("workspace_invitations", 2).await;
    app.get("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("invitations", 1)
        .assert_json_path("invitations.0.role_id", "data_analyst");

    Ok(())
}

#[laravel::test]
async fn create_invitation_enforces_role_delegation_rules(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "super.invitee@example.test", "role_id": "super_admin" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "admin.invitee@example.test", "role_id": "admin" }))
        .await
        .assert_created()
        .assert_json_path("invitation.role_id", "admin")
        .assert_json_path("invitation.role_name", "Admin");

    create_role(workspace_id, "manager", "Manager", &["users", "create"]).await?;
    create_role(workspace_id, "assistant", "Assistant", &["create"]).await?;
    create_role(workspace_id, "edit_role", "Edit Role", &["edit"]).await?;
    let manager = create_member(workspace_id, "manager@nuralink.test", "Manager", "manager", &[]).await?;
    create_api_token(manager.user.id, workspace_id, "manager-invite-token").await?;

    for role_id in ["super_admin", "admin", "edit_role"] {
        app.post("/api/v1/workspace/invitations")
            .token("manager-invite-token")
            .json(json!({
                "email": format!("blocked.{role_id}@example.test"),
                "role_id": role_id
            }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    app.post("/api/v1/workspace/invitations")
        .token("manager-invite-token")
        .json(json!({ "email": "assistant@example.test", "role_id": "assistant" }))
        .await
        .assert_created()
        .assert_json_path("invitation.role_id", "assistant")
        .assert_json_path("invitation.role_name", "Assistant");

    let blocked_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM workspace_invitations
         WHERE email LIKE 'blocked.%' OR email = 'super.invitee@example.test'"
    )
    .select_one_as()
    .await?;
    assert_eq!(blocked_count, Some(0));

    let super_admin = create_member(workspace_id, "super@nuralink.test", "Super Admin", "super_admin", &[]).await?;
    create_api_token(super_admin.user.id, workspace_id, "super-invite-token").await?;
    app.post("/api/v1/workspace/invitations")
        .token("super-invite-token")
        .json(json!({ "email": "super.ok@example.test", "role_id": "super_admin" }))
        .await
        .assert_created()
        .assert_json_path("invitation.role_id", "super_admin")
        .assert_json_path("invitation.role_name", "Super Admin");

    Ok(())
}

#[laravel::test]
async fn invitations_endpoints_require_users_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    create_api_token(editor_id, workspace_id, "editor-invite-token").await?;
    let invitation = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "pending@example.test", "role_id": "content_editor" }),
    )
    .await;
    let invitation_id = invitation["invitation"]["id"].as_str().expect("invitation id");
    let old_hash = stored_invitation(demo_id(invitation_id)).await?.token_hash;

    app.get("/api/v1/workspace/invitations")
        .token("editor-invite-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/workspace/invitations")
        .token("editor-invite-token")
        .json(json!({ "email": "blocked@example.test", "role_id": "content_editor" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token("editor-invite-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .token("editor-invite-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.assert_database_count("workspace_invitations", 1).await;
    let stored = stored_invitation(demo_id(invitation_id)).await?;
    assert_eq!(stored.token_hash, old_hash);
    assert_eq!(stored.status, "pending");

    Ok(())
}

#[laravel::test]
async fn list_invitations_returns_only_pending_unexpired_workspace_rows_newest_first(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let first = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "first@example.test" })).await;
    let second = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "second@example.test" })).await;
    let revoked = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "revoked@example.test" })).await;
    let accepted = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "accepted@example.test" })).await;
    let expired = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "expired@example.test" })).await;

    let first_id = demo_id(first["invitation"]["id"].as_str().expect("first id"));
    let second_id = demo_id(second["invitation"]["id"].as_str().expect("second id"));
    let revoked_id = demo_id(revoked["invitation"]["id"].as_str().expect("revoked id"));
    let accepted_id = demo_id(accepted["invitation"]["id"].as_str().expect("accepted id"));
    let expired_id = demo_id(expired["invitation"]["id"].as_str().expect("expired id"));

    db::query!(
        "UPDATE workspace_invitations SET created_at = clock_timestamp() - interval '2 hours' WHERE id = {first_id}"
    )
    .update()
    .await?;
    db::query!(
        "UPDATE workspace_invitations SET created_at = clock_timestamp() - interval '1 hour' WHERE id = {second_id}"
    )
    .update()
    .await?;
    app.delete(format!("/api/v1/workspace/invitations/{revoked_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    let admin_id = demo_id(DEMO_ADMIN_ID);
    db::query!(
        "UPDATE workspace_invitations
         SET status = 'accepted', accepted_at = now(), accepted_user_id = {admin_id}
         WHERE id = {accepted_id}"
    )
    .update()
    .await?;
    db::query!("UPDATE workspace_invitations SET expires_at = now() - interval '1 second' WHERE id = {expired_id}")
        .update()
        .await?;

    let other_workspace = create_workspace("Other", "other-invitations-list").await?;
    let other_admin = create_member(other_workspace, "other.admin@example.test", "Other Admin", "admin", &[]).await?;
    create_api_token(other_admin.user.id, other_workspace, "other-invitations-token").await?;
    let foreign = create_invitation_api(
        &app,
        "other-invitations-token",
        json!({ "email": "foreign@example.test" }),
    )
    .await;
    let foreign_id = foreign["invitation"]["id"].as_str().expect("foreign id").to_owned();

    let listed = app.get("/api/v1/workspace/invitations").token(DEMO_API_TOKEN).await;
    listed
        .assert_ok()
        .assert_json_count_at("invitations", 2)
        .assert_json_path("invitations.0.id", second_id.to_string())
        .assert_json_path("invitations.0.email", "second@example.test")
        .assert_json_path("invitations.0.workspace_id", DEMO_WORKSPACE_ID)
        .assert_json_path("invitations.0.workspace_name", "PSB FEB UI")
        .assert_json_path("invitations.0.invited_by", DEMO_ADMIN_ID)
        .assert_json_path("invitations.0.invited_by_name", "Admin Nuralink")
        .assert_json_path("invitations.0.project_ids", json!([]))
        .assert_json_path("invitations.1.id", first_id.to_string())
        .assert_json_path("invitations.1.email", "first@example.test");
    assert!(!listed.text().contains("revoked@example.test"));
    assert!(!listed.text().contains("accepted@example.test"));
    assert!(!listed.text().contains("expired@example.test"));
    assert!(!listed.text().contains(&foreign_id));

    app.get("/api/v1/workspace/invitations")
        .token("other-invitations-token")
        .await
        .assert_ok()
        .assert_json_count_at("invitations", 1)
        .assert_json_path("invitations.0.id", foreign_id)
        .assert_json_path("invitations.0.email", "foreign@example.test");

    Ok(())
}

#[laravel::test]
async fn list_invitations_orders_newest_first_without_manual_timestamps(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "order.first@example.test" })).await;
    create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "order.second@example.test" })).await;
    create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "order.third@example.test" })).await;

    app.get("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("invitations", 3)
        .assert_json_path("invitations.0.email", "order.third@example.test")
        .assert_json_path("invitations.1.email", "order.second@example.test")
        .assert_json_path("invitations.2.email", "order.first@example.test");

    Ok(())
}

#[laravel::test]
async fn resend_invitation_rotates_token_extends_expiry_and_rejects_bad_states(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let created = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "resend@example.test", "role_id": "content_editor" }),
    )
    .await;
    let invitation_id = demo_id(created["invitation"]["id"].as_str().expect("invitation id"));
    let old_token = created["token"].as_str().expect("old token").to_owned();
    let old_hash = invitations::hash_invitation_token(&old_token);

    db::query!(
        "UPDATE workspace_invitations
         SET expires_at = now() + interval '1 hour', created_at = clock_timestamp() - interval '2 hours'
         WHERE id = {invitation_id}"
    )
    .update()
    .await?;
    let shortened_expiry: Timestamp =
        db::query!("SELECT expires_at FROM workspace_invitations WHERE id = {invitation_id}")
            .select_one_as()
            .await?
            .expect("shortened expiry");

    let now_seconds = laravel::now().timestamp().as_second();
    let resent = app
        .post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    resent
        .assert_created()
        .assert_json_path("invitation.id", invitation_id.to_string())
        .assert_json_path("invitation.email", "resend@example.test")
        .assert_json_path("invitation.workspace_name", "PSB FEB UI")
        .assert_json_path("invitation.invited_by", DEMO_ADMIN_ID);
    let body = resent.json();
    let new_token = body["token"].as_str().expect("new token").to_owned();
    assert_eq!(new_token.len(), 64);
    assert_ne!(new_token, old_token);
    assert_ne!(invitations::hash_invitation_token(&new_token), old_hash);

    let new_expiry: Timestamp = body["invitation"]["expires_at"]
        .as_str()
        .expect("new expiry")
        .parse()
        .expect("valid new expiry");
    assert!(new_expiry > shortened_expiry);
    assert!((new_expiry.as_second() - now_seconds - 86_400).abs() <= 10);

    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.token_hash, invitations::hash_invitation_token(&new_token));
    assert_eq!(stored.expires_at, new_expiry);
    app.assert_database_count("workspace_invitations", 1).await;

    app.get(format!("/api/v1/public/invitations/{old_token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    app.get(format!("/api/v1/public/invitations/{new_token}"))
        .await
        .assert_ok()
        .assert_json_path("email", "resend@example.test");

    db::query!("UPDATE workspace_invitations SET expires_at = now() - interval '1 hour' WHERE id = {invitation_id}")
        .update()
        .await?;
    let expired_resend = app
        .post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    expired_resend
        .assert_created()
        .assert_json_path("invitation.id", invitation_id.to_string());
    let third_token = expired_resend.json()["token"].as_str().expect("third token").to_owned();
    assert_ne!(third_token, new_token);
    app.get(format!("/api/v1/public/invitations/{third_token}"))
        .await
        .assert_ok();

    app.post("/api/v1/workspace/invitations/not-a-uuid/resend")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");

    app.post(format!(
        "/api/v1/workspace/invitations/{}/resend",
        laravel::str::uuid7()
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "INVITATION_NOT_FOUND");

    let other_workspace = create_workspace("Other", "other-invitations-resend").await?;
    let other_admin = create_member(
        other_workspace,
        "other.resend@example.test",
        "Other Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-resend-token").await?;
    let foreign = create_invitation_api(&app, "other-resend-token", json!({ "email": "foreign@example.test" })).await;
    let foreign_id = foreign["invitation"]["id"].as_str().expect("foreign id");
    let foreign_token = foreign["token"].as_str().expect("foreign token");
    app.post(format!("/api/v1/workspace/invitations/{foreign_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    app.get(format!("/api/v1/public/invitations/{foreign_token}"))
        .await
        .assert_ok();

    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "INVITATION_NOT_PENDING")
        .assert_json_path(
            "message",
            "This invitation is no longer pending. Refresh to see the current invitations.",
        );

    let accepted =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "accepted.resend@example.test" })).await;
    let accepted_id = demo_id(accepted["invitation"]["id"].as_str().expect("accepted id"));
    db::query!("UPDATE workspace_invitations SET status = 'accepted', accepted_at = now() WHERE id = {accepted_id}")
        .update()
        .await?;
    app.post(format!("/api/v1/workspace/invitations/{accepted_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "INVITATION_NOT_PENDING");

    Ok(())
}

#[laravel::test]
async fn revoke_invitation_marks_revoked_and_rejects_missing_foreign_or_non_pending(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let created = create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "revoke@example.test" })).await;
    let invitation_id = demo_id(created["invitation"]["id"].as_str().expect("invitation id"));
    let token = created["token"].as_str().expect("token");

    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok" }));

    let stored = stored_invitation(invitation_id).await?;
    assert_eq!(stored.status, "revoked");
    assert_eq!(stored.accepted_at, None);
    app.get("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("invitations", 0);
    app.get(format!("/api/v1/public/invitations/{token}"))
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "INVITATION_NOT_PENDING");

    app.delete("/api/v1/workspace/invitations/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    app.delete(format!("/api/v1/workspace/invitations/{}", laravel::str::uuid7()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");

    let other_workspace = create_workspace("Other", "other-invitations-revoke").await?;
    let other_admin = create_member(
        other_workspace,
        "other.revoke@example.test",
        "Other Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-revoke-token").await?;
    let foreign = create_invitation_api(&app, "other-revoke-token", json!({ "email": "foreign@example.test" })).await;
    let foreign_id = foreign["invitation"]["id"].as_str().expect("foreign id");
    app.delete(format!("/api/v1/workspace/invitations/{foreign_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "INVITATION_NOT_FOUND");
    assert_eq!(stored_invitation(demo_id(foreign_id)).await?.status, "pending");

    let accepted =
        create_invitation_api(&app, DEMO_API_TOKEN, json!({ "email": "accepted.revoke@example.test" })).await;
    let accepted_id = demo_id(accepted["invitation"]["id"].as_str().expect("accepted id"));
    db::query!("UPDATE workspace_invitations SET status = 'accepted', accepted_at = now() WHERE id = {accepted_id}")
        .update()
        .await?;
    app.delete(format!("/api/v1/workspace/invitations/{accepted_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(409)
        .assert_json_path("code", "INVITATION_NOT_PENDING");

    Ok(())
}

#[laravel::test]
async fn invitation_tokens_are_64_lowercase_hex_and_hash_trimmed() {
    let first = invitations::generate_invitation_token();
    let second = invitations::generate_invitation_token();

    for token in [&first, &second] {
        assert_eq!(token.len(), 64);
        assert!(
            token
                .chars()
                .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
        );
    }
    assert_ne!(first, second);

    use sha2::{Digest, Sha256};
    let expected = hex::encode(Sha256::digest(first.as_bytes()));
    assert_eq!(invitations::hash_invitation_token(&first), expected);
    assert_eq!(invitations::hash_invitation_token(&format!("  {first}\n")), expected);
    assert_eq!(invitations::DEFAULT_INVITATION_ROLE, "content_editor");
    assert_eq!(invitations::INVITATION_LIFETIME_HOURS, 24);
}

#[laravel::test]
async fn invitation_abilities_follow_the_users_permission() {
    use app::auth::{AuthUser, PERM_USERS};

    let viewer = AuthUser {
        id: laravel::str::uuid7(),
        workspace_id: laravel::str::uuid7(),
        role_id: "content_editor".to_owned(),
        permissions: vec!["create".to_owned()],
        assigned_project_ids: vec![],
    };
    assert!(!invitations::abilities(&viewer).create);

    let manager = AuthUser {
        id: laravel::str::uuid7(),
        workspace_id: laravel::str::uuid7(),
        role_id: "manager".to_owned(),
        permissions: vec![PERM_USERS.to_owned()],
        assigned_project_ids: vec![],
    };
    assert!(invitations::abilities(&manager).create);

    let super_admin = AuthUser {
        id: laravel::str::uuid7(),
        workspace_id: laravel::str::uuid7(),
        role_id: "super_admin".to_owned(),
        permissions: vec![],
        assigned_project_ids: vec![],
    };
    assert!(invitations::abilities(&super_admin).create);
}

#[laravel::test]
async fn api_invitations_keep_default_role_and_archived_project_rules(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    for (email, role_id) in [
        ("missing.role@example.test", json!(null)),
        ("empty.role@example.test", json!("")),
    ] {
        let created = app
            .post("/api/v1/workspace/invitations")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "email": email,
                "role_id": role_id,
                "project_ids": [DEMO_PROJECT_ARSIP_ID]
            }))
            .await;
        created
            .assert_created()
            .assert_json_path("invitation.role_id", "content_editor")
            .assert_json_path("invitation.project_ids", json!([DEMO_PROJECT_ARSIP_ID]));
    }

    app.assert_database_count("workspace_invitations", 2).await;
    Ok(())
}

#[derive(db::FromRow)]
struct InvitationOutboxRow {
    recipient: String,
    subject: String,
    body_text: String,
    purpose: String,
}

async fn invitation_outbox_rows(workspace_id: Uuid) -> laravel::Result<Vec<InvitationOutboxRow>> {
    db::query!(
        "SELECT recipient, subject, body_text, purpose FROM email_outbox
         WHERE workspace_id = {workspace_id} AND purpose = 'invitation'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<InvitationOutboxRow>()
    .await
}

#[laravel::test]
async fn invitation_create_and_resend_enqueue_activation_emails(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to("2026-06-01T00:00:00Z".parse::<Timestamp>().expect("timestamp"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let created = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "Invitee@Example.test", "role_id": "content_editor" }),
    )
    .await;
    let token = created["token"].as_str().expect("token").to_owned();
    let invitation_id = created["invitation"]["id"].as_str().expect("id").to_owned();

    let rows = invitation_outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 1, "invitation creation should enqueue one email");
    assert_eq!(rows[0].purpose, "invitation");
    assert_eq!(rows[0].recipient, "invitee@example.test");
    assert!(rows[0].subject.contains("Undangan"), "subject={}", rows[0].subject);
    assert!(rows[0].subject.contains("PSB FEB UI"), "subject={}", rows[0].subject);
    assert!(
        rows[0].body_text.contains("Admin Nuralink"),
        "body={}",
        rows[0].body_text
    );
    assert!(
        rows[0].body_text.contains("Content Editor"),
        "body={}",
        rows[0].body_text
    );
    assert!(
        rows[0].body_text.contains(&format!("/activate/{token}")),
        "body={}",
        rows[0].body_text
    );
    assert!(
        rows[0].body_text.contains("2026-06-02 00:00:00 UTC"),
        "body={}",
        rows[0].body_text
    );

    let resent = app
        .post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    resent.assert_created();
    let new_token = resent.json()["token"].as_str().expect("new token").to_owned();
    let rows = invitation_outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 2, "resend should enqueue a replacement email");
    assert!(
        rows[1].subject.contains("Pengingat undangan"),
        "subject={}",
        rows[1].subject
    );
    assert!(
        rows[1].body_text.contains(&format!("/activate/{new_token}")),
        "body={}",
        rows[1].body_text
    );
    assert!(
        !rows[1].body_text.contains(&format!("/activate/{token}")),
        "body={}",
        rows[1].body_text
    );

    // Revoking a pending invitation does not enqueue another email.
    app.delete(format!("/api/v1/workspace/invitations/{invitation_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    assert_eq!(invitation_outbox_rows(workspace_id).await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn invitation_email_uses_custom_workspace_invitation_template(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to("2026-06-01T00:00:00Z".parse::<Timestamp>().expect("timestamp"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let current = app
        .get("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .await;
    current.assert_ok();
    let body = current.json();
    let revision = body["revision"].as_i64().expect("revision");
    let mut templates = body["templates"].as_array().expect("templates").clone();
    let invitation = templates
        .iter_mut()
        .find(|template| template["group"] == "invitation")
        .expect("stock invitation template");
    assert_eq!(invitation["id"], "invitation");
    invitation["subject"] = json!("Undangan khusus {{workspace_name}}");
    invitation["body"] = json!(
        "Halo {{inviter_name}}, gabung {{workspace_name}} sebagai {{role_name}} lewat {{invite_url}} sebelum {{expires_at}}."
    );
    let saved = app
        .put("/api/v1/workspace/message-templates")
        .token(DEMO_API_TOKEN)
        .json(json!({ "revision": revision, "templates": templates }))
        .await;
    saved.assert_ok().assert_json_path("revision", revision + 1);

    let created = create_invitation_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "email": "template-invitee@example.test", "role_id": "content_editor" }),
    )
    .await;
    let token = created["token"].as_str().expect("token").to_owned();
    let invitation_id = created["invitation"]["id"].as_str().expect("id").to_owned();
    let rows = invitation_outbox_rows(workspace_id).await?;
    let first = rows.last().expect("invitation email");
    assert_eq!(first.subject, "Undangan khusus PSB FEB UI");
    assert!(first.body_text.contains("Admin Nuralink"), "body={}", first.body_text);
    assert!(first.body_text.contains("Content Editor"), "body={}", first.body_text);
    assert!(first.body_text.contains("PSB FEB UI"), "body={}", first.body_text);
    assert!(
        first.body_text.contains(&format!("/activate/{token}")),
        "body={}",
        first.body_text
    );
    assert!(
        first.body_text.contains("2026-06-02 00:00:00 UTC"),
        "body={}",
        first.body_text
    );
    assert!(
        first.body_text.contains("Jangan bagikan tautan pribadi ini"),
        "body={}",
        first.body_text
    );

    let resent = app
        .post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    resent.assert_created();
    let new_token = resent.json()["token"].as_str().expect("token").to_owned();
    let rows = invitation_outbox_rows(workspace_id).await?;
    let second = rows.last().expect("reminder email");
    assert!(
        second.subject.starts_with("Pengingat undangan khusus PSB FEB UI"),
        "subject={}",
        second.subject
    );
    assert!(
        second.body_text.contains(&format!("/activate/{new_token}")),
        "body={}",
        second.body_text
    );
    assert!(
        !second.body_text.contains(&format!("/activate/{token}")),
        "body={}",
        second.body_text
    );

    Ok(())
}
