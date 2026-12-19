mod support;

use std::path::{Path, PathBuf};

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::discussion;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, seed_demo, submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn inertia_page_json(response: &laravel::testing::TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

fn inactive_officer() -> Value {
    json!({
        "id": "officer-off",
        "email": "inactive.officer@example.test",
        "name": "Petugas Nonaktif",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": false
    })
}

fn external_officer() -> Value {
    json!({
        "id": "officer1",
        "email": "external.officer@example.test",
        "name": "Petugas Eksternal",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    })
}

async fn setup_discussion_page(
    app: &Application,
    officers: Value,
    fields: Option<Value>,
    answers: Value,
) -> (String, String, String, Uuid) {
    let mut initial = json!({ "settings": { "officers": officers } });
    if let Some(fields) = fields {
        initial["fields"] = fields;
    }
    let (asset_id, slug) = create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Discussion Links Page",
            "slug": "discussion-links-page",
            "initial_draft": initial
        }),
    )
    .await;
    let receipt = submit_public_page(app, &slug, answers).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");
    (asset_id, submission_id, receipt_number, submission_uuid)
}

async fn issue_link(
    app: &Application,
    asset_id: &str,
    submission_id: &str,
    officer_id: &str,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "page_officer_id": officer_id }))
    .await
}

fn token_from_link(link: &str) -> String {
    link.rsplit('/').next().expect("token segment").to_owned()
}

async fn outbox_count(recipient: &str) -> laravel::Result<i64> {
    db::query!(
        "SELECT count(*) FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'discussion_link'"
    )
    .scalar::<i64>()
    .await
    .map(|count| count.unwrap_or(0))
}

async fn outbox_bodies(recipient: &str) -> laravel::Result<Vec<(String, String)>> {
    #[derive(db::FromRow)]
    struct Row {
        subject: String,
        body_text: String,
    }
    let rows: Vec<Row> = db::query!(
        "SELECT subject, body_text FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'discussion_link'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<Row>()
    .await?;
    Ok(rows.into_iter().map(|row| (row.subject, row.body_text)).collect())
}

fn session_cookie_name(response: &laravel::testing::TestResponse) -> String {
    let set_cookie = response.header("set-cookie").unwrap_or("");
    if set_cookie.starts_with("__Host-tautan_discussion=") {
        "__Host-tautan_discussion".to_owned()
    } else {
        "tautan_discussion".to_owned()
    }
}

async fn exchange(app: &Application, token: &str, ip: [u8; 4]) -> laravel::testing::TestResponse {
    app.post("/api/v1/public/discussion-access/exchange")
        .with_ip(ip)
        .json(json!({ "token": token }))
        .await
}

async fn public_action(
    app: &Application,
    cookie_name: &str,
    cookie: &str,
    csrf: Option<&str>,
    ip: [u8; 4],
    body: Value,
) -> laravel::testing::TestResponse {
    let mut request = app
        .post("/api/v1/public/discussion-access/actions")
        .with_ip(ip)
        .cookie(cookie_name, cookie)
        .json(body);
    if let Some(csrf) = csrf {
        request = request.header("x-csrf-token", csrf);
    }
    request.await
}

#[laravel::test]
async fn discussion_links_issue_reuse_authorization_and_rotation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, submission_id, _, _) = setup_discussion_page(
        &app,
        json!([external_officer(), inactive_officer()]),
        None,
        json!({ "f_name": "Diskusi Respondent" }),
    )
    .await;

    // Missing auth, malformed identifiers, blank officer ID (003), unknown/inactive roster (403).
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
    ))
    .json(json!({ "page_officer_id": "officer1" }))
    .await
    .assert_unauthorized()
    .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/assets/not-a-uuid/submissions/not-a-uuid/discussion/links")
        .token(DEMO_API_TOKEN)
        .json(json!({ "page_officer_id": "officer1" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
    ))
    .token(DEMO_API_TOKEN)
    .header("content-type", "application/json")
    .body("{")
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_BODY");
    issue_link(&app, &asset_id, &submission_id, "   ")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    issue_link(&app, &asset_id, &submission_id, "ghost")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    issue_link(&app, &asset_id, &submission_id, "officer-off")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Issuer with responses + approve outside the project is denied (002).
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "links_issuer",
        "Link Issuer",
        &["responses", "approve"],
    )
    .await?;
    let outsider = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "links.outsider@example.test",
        "Outsider",
        "links_issuer",
        &[],
    )
    .await?;
    create_api_token(outsider.user.id, demo_id(DEMO_WORKSPACE_ID), "links-outsider-token").await?;
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
    ))
    .token("links-outsider-token")
    .json(json!({ "page_officer_id": "officer1" }))
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    // First issuance: fresh token, email outbox entry, 14 day expiry.
    let first = issue_link(&app, &asset_id, &submission_id, " officer1 ").await;
    first
        .assert_ok()
        .assert_json_path("pageOfficerId", "officer1")
        .assert_json_path("officerId", "officer1")
        .assert_json_path("reused", false);
    let first_json = first.json();
    let first_link = first_json["link"].as_str().expect("link").to_owned();
    let first_expires = first_json["expiresAt"].clone();
    assert!(
        first_link.contains("/discussion-access/"),
        "link should target landing route: {first_link}"
    );
    let raw_token = token_from_link(&first_link);
    assert!(
        !raw_token.is_empty() && !raw_token.contains('='),
        "token must be unpadded base64url"
    );
    assert_eq!(outbox_count("external.officer@example.test").await?, 1);
    let bodies = outbox_bodies("external.officer@example.test").await?;
    assert!(bodies[0].0.contains("Discussion Links Page"));
    assert!(bodies[0].1.contains(&first_link));

    // Healthy grant reused without rotating token or sending duplicate mail (001).
    let second = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    second
        .assert_ok()
        .assert_json_path("pageOfficerId", "officer1")
        .assert_json_path("reused", true)
        .assert_json_path("link", first_link.clone())
        .assert_json_path("expiresAt", first_expires.clone());
    assert_eq!(outbox_count("external.officer@example.test").await?, 1);
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    let active_tokens: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_tokens
         WHERE submission_id = {submission_uuid} AND revoked_at IS NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(active_tokens, 1);

    // Expired at exact boundary rotates: old grant revoked, new link and expiry issued.
    app.travel_to(ts("2026-06-15T00:00:00Z"));
    let third = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    third
        .assert_ok()
        .assert_json_path("pageOfficerId", "officer1")
        .assert_json_path("reused", false);
    let third_json = third.json();
    let third_link = third_json["link"].as_str().expect("link").to_owned();
    assert_ne!(third_link, first_link);
    assert_ne!(third_json["expiresAt"], first_expires);
    assert_eq!(outbox_count("external.officer@example.test").await?, 2);
    let rows: i64 =
        db::query!("SELECT count(*) FROM submission_discussion_tokens WHERE submission_id = {submission_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(rows, 2);
    let revoked: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_tokens
         WHERE submission_id = {submission_uuid} AND revoked_at IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(revoked, 1);

    // The previous raw token is no longer exchangeable.
    exchange(&app, &raw_token, [203, 0, 113, 220])
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");

    Ok(())
}

#[laravel::test]
async fn discussion_links_public_exchange_context_actions_logout_and_expiry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let fields = json!([
        { "id": "f_name", "type": "short", "label": "Nama", "required": true },
        { "id": "f_secret", "type": "short", "label": "Rahasia", "sensitive": true }
    ]);
    let (asset_id, submission_id, receipt_number, submission_uuid) = setup_discussion_page(
        &app,
        json!([external_officer()]),
        Some(fields),
        json!({ "f_name": "Budi", "f_secret": "Rahasia Sekali" }),
    )
    .await;

    let issued = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    issued.assert_ok();
    let link = issued.json()["link"].as_str().expect("link").to_owned();
    let raw_token = token_from_link(&link);

    // Landing routes render the Inertia page for both token and clean URL.
    let landing = app.get(format!("/discussion-access/{raw_token}")).await;
    landing.assert_ok();
    let landing_json = inertia_page_json(&landing);
    assert_eq!(landing_json["component"], "Discussion/Landing");
    assert_eq!(landing_json["props"]["token"], raw_token.as_str());
    let clean_landing = app.get("/discussion-access").await;
    clean_landing.assert_ok();
    let clean_json = inertia_page_json(&clean_landing);
    assert_eq!(clean_json["component"], "Discussion/Landing");
    assert!(clean_json["props"]["token"].is_null());

    // Invalid invitation token.
    exchange(&app, "not-a-real-token", [203, 0, 113, 201])
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    app.post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 201])
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    // Exchange token -> session cookie + CSRF token.
    let exchanged = exchange(&app, &raw_token, [203, 0, 113, 201]).await;
    exchanged.assert_ok().assert_json_path("success", true);
    let exchange_json = exchanged.json();
    let csrf = exchange_json["csrf_token"].as_str().expect("csrf token").to_owned();
    assert!(!csrf.is_empty());
    assert!(exchange_json["expiresAt"].as_str().is_some());
    let cookie_name = session_cookie_name(&exchanged);
    let set_cookie = exchanged.header("set-cookie").unwrap_or("").to_owned();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    assert!(set_cookie.contains("Path=/"));
    let session_cookie = exchanged.cookie(&cookie_name).expect("session cookie");
    assert!(!session_cookie.is_empty() && session_cookie != raw_token);

    // Context requires session cookie.
    app.get("/api/v1/public/discussion-access/context")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");

    let context = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_cookie)
        .await;
    context
        .assert_ok()
        .assert_json_path("page.title", "Discussion Links Page")
        .assert_json_path("page.receipt", receipt_number.clone())
        .assert_json_path("viewer.name", "Petugas Eksternal")
        .assert_json_path("viewer.role_label", "Petugas Eksternal")
        .assert_json_path("viewer.is_external", true)
        .assert_json_path("capabilities.can_view_answers", true)
        .assert_json_path("capabilities.can_read_thread", true)
        .assert_json_path("capabilities.can_send_message", true)
        .assert_json_path("capabilities.can_change_status", false)
        .assert_json_path("capabilities.can_view_sensitive", false)
        .assert_json_path("response.status", "pending")
        .assert_json_path("messages", json!([]))
        .assert_json_path("next_before", Value::Null)
        .assert_json_path("csrf_token", csrf.clone());
    let context_json = context.json();
    let templates = context_json["reply_templates"].as_array().expect("reply templates");
    assert!(templates.iter().any(|template| template["group"] == "discussion_reply"));
    let answers = context_json["response"]["answers"].as_array().expect("answers");
    assert_eq!(answers.len(), 2);
    let name_answer = answers
        .iter()
        .find(|answer| answer["field_id"] == "f_name")
        .expect("name answer");
    assert_eq!(name_answer["label"], "Nama");
    assert_eq!(name_answer["type"], "short");
    assert_eq!(name_answer["value"], "Budi");
    let secret_answer = answers
        .iter()
        .find(|answer| answer["field_id"] == "f_secret")
        .expect("secret answer");
    assert_eq!(secret_answer["value"], "[REDACTED]");
    assert!(context.header("cache-control").unwrap_or("").contains("no-store"));

    // CSRF is mandatory for actions and logout (006).
    let action_body = json!({ "body": "Halo tim", "client_action_id": "act-1" });
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        None,
        [203, 0, 113, 201],
        action_body.clone(),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "CSRF_ERROR");
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some("wrong-csrf"),
        [203, 0, 113, 201],
        action_body.clone(),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "CSRF_ERROR");
    app.post("/api/v1/public/discussion-access/logout")
        .cookie(&cookie_name, &session_cookie)
        .await
        .assert_forbidden()
        .assert_json_path("code", "CSRF_ERROR");

    // Action validation: blank body, blank action ID, nonblank status, malformed JSON.
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 201],
        json!({ "body": "   ", "client_action_id": "act-x" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 201],
        json!({ "body": "hi", "client_action_id": " " }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 201],
        json!({ "body": "hi", "client_action_id": "act-s", "status": "approved" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    app.post("/api/v1/public/discussion-access/actions")
        .with_ip([203, 0, 113, 201])
        .cookie(&cookie_name, &session_cookie)
        .header("x-csrf-token", &csrf)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    // Valid action creates message and replay is idempotent.
    let sent = public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 201],
        json!({ "body": "  Halo tim  ", "client_action_id": "act-1", "notify_emails": false }),
    )
    .await;
    sent.assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("statusChanged", false)
        .assert_json_path("message.authorName", "Petugas Eksternal")
        .assert_json_path("message.roleLabel", "Petugas Eksternal")
        .assert_json_path("message.body", "Halo tim")
        .assert_json_path("message.submissionId", submission_id.clone());
    let sent_json = sent.json();
    let message_id = sent_json["message"]["id"].as_str().expect("message id").to_owned();
    assert_eq!(sent_json["messages"].as_array().map(Vec::len), Some(1));

    let replay = public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 201],
        json!({ "body": "Halo tim", "client_action_id": "act-1" }),
    )
    .await;
    replay
        .assert_ok()
        .assert_json_path("message.id", message_id.clone())
        .assert_json_path("messages", Value::Array(vec![replay.json()["message"].clone()]));
    let message_rows: i64 =
        db::query!("SELECT count(*) FROM submission_discussion_messages WHERE submission_id = {submission_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(message_rows, 1);

    // Context now exposes the message and oldest cursor.
    let context_after = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_cookie)
        .await;
    context_after
        .assert_ok()
        .assert_json_path("messages.0.body", "Halo tim")
        .assert_json_path("messages.0.id", message_id.clone());
    let next_before = context_after.json()["next_before"]
        .as_str()
        .expect("next_before")
        .to_owned();
    let (cursor_ts, cursor_id) = next_before.split_once('|').expect("cursor separator");
    assert!(!cursor_ts.is_empty());
    assert_eq!(cursor_id, message_id);

    // Logout clears server session and expires cookie (007).
    let logged_out = app
        .post("/api/v1/public/discussion-access/logout")
        .cookie(&cookie_name, &session_cookie)
        .header("x-csrf-token", &csrf)
        .await;
    logged_out
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("cookieExpired", true);
    let clear_cookie = logged_out.header("set-cookie").unwrap_or("").to_lowercase();
    assert!(clear_cookie.contains(&cookie_name.to_lowercase()));
    assert!(
        clear_cookie.contains("max-age=0") || clear_cookie.contains("1970"),
        "cookie should expire: {clear_cookie}"
    );

    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_cookie)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");

    // Invitation remains exchangeable until revoked or expired.
    let re_exchanged = exchange(&app, &raw_token, [203, 0, 113, 201]).await;
    re_exchanged.assert_ok();
    let new_cookie = re_exchanged.cookie(&cookie_name).expect("new session cookie");
    assert_ne!(new_cookie, session_cookie);
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &new_cookie)
        .await
        .assert_ok()
        .assert_json_path("messages.0.body", "Halo tim");

    // Revoked grant invalidates session (005) and exchange.
    db::query!(
        "UPDATE submission_discussion_tokens SET revoked_at = now()
         WHERE submission_id = {submission_uuid}"
    )
    .update()
    .await?;
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &new_cookie)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    exchange(&app, &raw_token, [203, 0, 113, 201])
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");

    // Expired at exact boundary -> 410 LINK_EXPIRED (004).
    let fresh = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    fresh.assert_ok();
    let fresh_token = token_from_link(fresh.json()["link"].as_str().expect("fresh link"));
    app.travel_to(ts("2026-06-15T00:00:00Z"));
    exchange(&app, &fresh_token, [203, 0, 113, 201])
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");

    // Session expiry at exact boundary -> 410 LINK_EXPIRED.
    let second_fresh = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    second_fresh.assert_ok();
    let second_token = token_from_link(second_fresh.json()["link"].as_str().expect("second link"));
    let session_exchange = exchange(&app, &second_token, [203, 0, 113, 201]).await;
    session_exchange.assert_ok();
    let session_value = session_exchange.cookie(&cookie_name).expect("session cookie");
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_value)
        .await
        .assert_ok();
    app.travel_to(ts("2026-06-15T12:00:00Z"));
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_value)
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");

    Ok(())
}

#[laravel::test]
async fn discussion_links_linked_officer_policy_sensitive_and_membership(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "links_officer",
        "Link Officer",
        &["responses"],
    )
    .await?;
    let officer = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "officer.linked@example.test",
        "Petugas Tertaut",
        "links_officer",
        &[],
    )
    .await?;
    let officers = json!([
        {
            "id": "officer-linked",
            "user_id": officer.user.id.to_string(),
            "email": "officer.linked@example.test",
            "name": "Petugas Tertaut",
            "start_time": "",
            "end_time": "",
            "days": [],
            "active": true
        },
        external_officer()
    ]);
    let fields = json!([
        { "id": "f_name", "type": "short", "label": "Nama", "required": true },
        { "id": "f_secret", "type": "short", "label": "Rahasia", "sensitive": true }
    ]);
    let (asset_id, submission_id, _, _) = setup_discussion_page(
        &app,
        officers,
        Some(fields),
        json!({ "f_name": "Siti", "f_secret": "Top Secret" }),
    )
    .await;

    let issued = issue_link(&app, &asset_id, &submission_id, "officer-linked").await;
    issued.assert_ok();
    let raw_token = token_from_link(issued.json()["link"].as_str().expect("link"));
    let exchanged = exchange(&app, &raw_token, [203, 0, 113, 202]).await;
    exchanged.assert_ok();
    let csrf = exchanged.json()["csrf_token"].as_str().expect("csrf").to_owned();
    let cookie_name = session_cookie_name(&exchanged);
    let cookie = exchanged.cookie(&cookie_name).expect("cookie");

    // Active linked officer with responses can read/send without project access; no status/sensitive.
    let context = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &cookie)
        .await;
    context
        .assert_ok()
        .assert_json_path("viewer.name", "Petugas Tertaut")
        .assert_json_path("viewer.role_label", "Petugas")
        .assert_json_path("viewer.is_external", false)
        .assert_json_path("capabilities.can_view_answers", true)
        .assert_json_path("capabilities.can_read_thread", true)
        .assert_json_path("capabilities.can_send_message", true)
        .assert_json_path("capabilities.can_change_status", false)
        .assert_json_path("capabilities.can_view_sensitive", false);
    let answers = context.json()["response"]["answers"].clone();
    let secret = answers
        .as_array()
        .expect("answers")
        .iter()
        .find(|answer| answer["field_id"] == "f_secret")
        .expect("secret answer")
        .clone();
    assert_eq!(secret["value"], "[REDACTED]");

    // Grant sensitive permission -> value is visible.
    db::query!("INSERT INTO role_permissions (role_id, permission) VALUES ('links_officer', 'sensitive')")
        .insert()
        .await?;
    let context_sensitive = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &cookie)
        .await;
    context_sensitive
        .assert_ok()
        .assert_json_path("capabilities.can_view_sensitive", true);
    let visible_secret = context_sensitive.json()["response"]["answers"]
        .as_array()
        .expect("answers")
        .iter()
        .find(|answer| answer["field_id"] == "f_secret")
        .expect("secret answer")
        .clone();
    assert_eq!(visible_secret["value"], "Top Secret");

    // Linked officer can send messages.
    let sent = public_action(
        &app,
        &cookie_name,
        &cookie,
        Some(&csrf),
        [203, 0, 113, 202],
        json!({ "body": "Pesan petugas tertaut", "client_action_id": "linked-1" }),
    )
    .await;
    sent.assert_ok()
        .assert_json_path("message.authorName", "Petugas Tertaut")
        .assert_json_path("message.roleLabel", "Petugas");

    // Deactivated membership immediately loses access.
    let officer_id = officer.user.id;
    db::query!("UPDATE memberships SET is_active = false WHERE user_id = {officer_id}")
        .update()
        .await?;
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &cookie)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    public_action(
        &app,
        &cookie_name,
        &cookie,
        Some(&csrf),
        [203, 0, 113, 202],
        json!({ "body": "Ditolak", "client_action_id": "linked-2" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn discussion_links_exchange_and_action_rate_limits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, submission_id, _, _) = setup_discussion_page(
        &app,
        json!([external_officer()]),
        None,
        json!({ "f_name": "Rate Limit" }),
    )
    .await;
    let issued = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    issued.assert_ok();
    let raw_token = token_from_link(issued.json()["link"].as_str().expect("link"));

    let ip = [203, 0, 113, 240];
    for attempt in 0..30 {
        if attempt == 0 {
            exchange(&app, &raw_token, ip).await.assert_ok();
        } else {
            exchange(&app, "invalid-token", ip)
                .await
                .assert_unauthorized()
                .assert_json_path("code", "LINK_INVALID");
        }
    }
    exchange(&app, "invalid-token", ip)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    // Action rate limit: 30 per minute, 31st is 429.
    let exchanged = exchange(&app, &raw_token, [203, 0, 113, 241]).await;
    exchanged.assert_ok();
    let csrf = exchanged.json()["csrf_token"].as_str().expect("csrf").to_owned();
    let cookie_name = session_cookie_name(&exchanged);
    let cookie = exchanged.cookie(&cookie_name).expect("cookie");
    let action_ip = [203, 0, 113, 242];
    for attempt in 0..30 {
        public_action(
            &app,
            &cookie_name,
            &cookie,
            Some(&csrf),
            action_ip,
            json!({ "body": "   ", "client_action_id": format!("limit-{attempt}") }),
        )
        .await
        .assert_unprocessable();
    }
    public_action(
        &app,
        &cookie_name,
        &cookie,
        Some(&csrf),
        action_ip,
        json!({ "body": "   ", "client_action_id": "limit-31" }),
    )
    .await
    .assert_too_many_requests()
    .assert_json_path("code", "RATE_LIMITED");

    Ok(())
}

#[laravel::test]
async fn public_discussion_context_exposes_attachments_and_downloads_with_session(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, submission_id, _, _) = setup_discussion_page(
        &app,
        json!([external_officer()]),
        None,
        json!({ "f_name": "Lampiran Publik" }),
    )
    .await;
    let png: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
    ];
    let upload = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/attachments"
        ))
        .token(DEMO_API_TOKEN)
        .attach(
            "file",
            Attachment::from_data(png.to_vec(), "publik.png").mime("image/png"),
        )
        .await;
    upload.assert_created();
    let file_id = upload.json()["id"].as_str().expect("file id").to_owned();
    let sent = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "body": "Lampiran untuk petugas eksternal",
            "client_action_id": "public-att-1",
            "notify_emails": false,
            "attachment_ids": [&file_id]
        }))
        .await;
    sent.assert_ok();

    let issued = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    issued.assert_ok();
    let raw_token = token_from_link(issued.json()["link"].as_str().expect("link"));
    let exchanged = exchange(&app, &raw_token, [203, 0, 113, 240]).await;
    exchanged.assert_ok();
    let csrf = exchanged.json()["csrf_token"].as_str().expect("csrf").to_owned();
    let cookie_name = session_cookie_name(&exchanged);
    let session_cookie = exchanged.cookie(&cookie_name).expect("session cookie");

    // Public context exposes attachment metadata and public action cannot attach staged files.
    let context = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name, &session_cookie)
        .await;
    context
        .assert_ok()
        .assert_json_path("messages.0.attachments.0.id", file_id.as_str())
        .assert_json_path("messages.0.attachments.0.name", "publik.png")
        .assert_json_path("messages.0.attachments.0.mimeType", "image/png")
        .assert_json_path("messages.0.attachments.0.size", png.len() as i64);
    public_action(
        &app,
        &cookie_name,
        &session_cookie,
        Some(&csrf),
        [203, 0, 113, 240],
        json!({
            "body": "Tidak boleh melampirkan",
            "client_action_id": "public-att-2",
            "attachment_ids": [&file_id]
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");

    // Public download requires the session cookie and streams the attachment.
    app.get(format!("/api/v1/public/discussion-access/files/{file_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    let download = app
        .get(format!("/api/v1/public/discussion-access/files/{file_id}"))
        .cookie(&cookie_name, &session_cookie)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert_eq!(download.bytes().as_ref(), png);
    app.get(format!(
        "/api/v1/public/discussion-access/files/{}",
        laravel::str::uuid7()
    ))
    .cookie(&cookie_name, &session_cookie)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn public_officer_attachment_upload_attach_scope_and_orphan_cleanup(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let second_officer = json!({
        "id": "officer2",
        "email": "external.officer2@example.test",
        "name": "Petugas Eksternal Dua",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    });
    let (asset_id, submission_id, _, submission_uuid) = setup_discussion_page(
        &app,
        json!([external_officer(), second_officer]),
        None,
        json!({ "f_name": "Lampiran Petugas" }),
    )
    .await;
    let png: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00,
        0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
    ];

    let issued_one = issue_link(&app, &asset_id, &submission_id, "officer1").await;
    issued_one.assert_ok();
    let token_one = token_from_link(issued_one.json()["link"].as_str().expect("link one"));
    let exchanged_one = exchange(&app, &token_one, [203, 0, 113, 245]).await;
    exchanged_one.assert_ok();
    let csrf_one = exchanged_one.json()["csrf_token"]
        .as_str()
        .expect("csrf one")
        .to_owned();
    let cookie_name_one = session_cookie_name(&exchanged_one);
    let cookie_one = exchanged_one.cookie(&cookie_name_one).expect("cookie one");

    let issued_two = issue_link(&app, &asset_id, &submission_id, "officer2").await;
    issued_two.assert_ok();
    let token_two = token_from_link(issued_two.json()["link"].as_str().expect("link two"));
    let exchanged_two = exchange(&app, &token_two, [203, 0, 113, 246]).await;
    exchanged_two.assert_ok();
    let csrf_two = exchanged_two.json()["csrf_token"]
        .as_str()
        .expect("csrf two")
        .to_owned();
    let cookie_name_two = session_cookie_name(&exchanged_two);
    let cookie_two = exchanged_two.cookie(&cookie_name_two).expect("cookie two");

    let upload_url = "/api/v1/public/discussion-access/attachments";

    // Session and CSRF are enforced before reading the multipart payload.
    app.post(upload_url)
        .attach(
            "file",
            Attachment::from_data(png.to_vec(), "tanpa-sesi.png").mime("image/png"),
        )
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    app.post(upload_url)
        .cookie(&cookie_name_one, &cookie_one)
        .attach(
            "file",
            Attachment::from_data(png.to_vec(), "tanpa-csrf.png").mime("image/png"),
        )
        .await
        .assert_forbidden()
        .assert_json_path("code", "CSRF_ERROR");

    app.post(upload_url)
        .cookie(&cookie_name_one, &cookie_one)
        .header("x-csrf-token", &csrf_one)
        .form([("other", "value")])
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FILE");
    app.post(upload_url)
        .cookie(&cookie_name_one, &cookie_one)
        .header("x-csrf-token", &csrf_one)
        .attach(
            "file",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "x.html").mime("text/html"),
        )
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSUPPORTED_MEDIA");

    // External officer uploads a staged attachment bound to their link session.
    let uploaded = app
        .post(upload_url)
        .cookie(&cookie_name_one, &cookie_one)
        .header("x-csrf-token", &csrf_one)
        .attach(
            "file",
            Attachment::from_data(png.to_vec(), "balasan.png").mime("image/png"),
        )
        .await;
    uploaded
        .assert_created()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("name", "balasan.png")
        .assert_json_path("mimeType", "image/png")
        .assert_json_path("size", png.len() as i64);
    let file_id = uploaded.json()["id"].as_str().expect("file id").to_owned();
    let file_uuid = Uuid::parse_str(&file_id).expect("file uuid");
    let token_scope: Option<Option<Uuid>> =
        db::query!("SELECT uploaded_by_token_id FROM submission_discussion_files WHERE id = {file_uuid}")
            .select_one_as()
            .await?;
    assert!(
        token_scope.flatten().is_some(),
        "staged file must be bound to link token"
    );

    // Another officer's session cannot attach the staged file.
    public_action(
        &app,
        &cookie_name_two,
        &cookie_two,
        Some(&csrf_two),
        [203, 0, 113, 246],
        json!({
            "body": "Coba ambil lampiran orang lain",
            "client_action_id": "public-up-other",
            "attachment_ids": [&file_id]
        }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");
    let other_messages: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_messages
         WHERE submission_id = {submission_uuid} AND author_name = 'Petugas Eksternal Dua'"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(other_messages, 0);

    // The owner session attaches it to a message, visible in the thread and downloadable.
    let sent = public_action(
        &app,
        &cookie_name_one,
        &cookie_one,
        Some(&csrf_one),
        [203, 0, 113, 245],
        json!({
            "body": "Ini bukti dari petugas.",
            "client_action_id": "public-up-1",
            "notify_emails": false,
            "attachment_ids": [&file_id]
        }),
    )
    .await;
    sent.assert_ok()
        .assert_json_path("message.attachments.0.id", file_id.as_str())
        .assert_json_path("message.attachments.0.name", "balasan.png")
        .assert_json_path("message.attachments.0.mimeType", "image/png")
        .assert_json_path("message.attachments.0.size", png.len() as i64)
        .assert_json_path("messages.0.attachments.0.id", file_id.as_str());
    let message_id = sent.json()["message"]["id"].as_str().expect("message id").to_owned();
    let replay = public_action(
        &app,
        &cookie_name_one,
        &cookie_one,
        Some(&csrf_one),
        [203, 0, 113, 245],
        json!({
            "body": "Ini bukti dari petugas.",
            "client_action_id": "public-up-1",
            "notify_emails": false,
            "attachment_ids": [&file_id]
        }),
    )
    .await;
    replay
        .assert_ok()
        .assert_json_path("message.id", message_id.as_str())
        .assert_json_path("message.attachments.0.id", file_id.as_str());

    let context = app
        .get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name_one, &cookie_one)
        .await;
    context
        .assert_ok()
        .assert_json_path("messages.0.attachments.0.id", file_id.as_str());
    let download = app
        .get(format!("/api/v1/public/discussion-access/files/{file_id}"))
        .cookie(&cookie_name_one, &cookie_one)
        .await;
    download.assert_ok().assert_header("content-type", "image/png");
    assert_eq!(download.bytes().as_ref(), png);

    // Staff cannot attach a staged file created by an external officer session.
    let staff_attempt = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "body": "Staf mencoba pakai file eksternal",
            "client_action_id": "staff-other-file",
            "notify_emails": false,
            "attachment_ids": [&file_id]
        }))
        .await;
    staff_attempt
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_ATTACHMENTS");

    // Orphan staged uploads older than 24h are purged along with their blobs.
    let orphan = app
        .post(upload_url)
        .cookie(&cookie_name_one, &cookie_one)
        .header("x-csrf-token", &csrf_one)
        .attach(
            "file",
            Attachment::from_data(png.to_vec(), "orphan.png").mime("image/png"),
        )
        .await;
    orphan.assert_created();
    let orphan_id = Uuid::parse_str(orphan.json()["id"].as_str().expect("orphan id")).expect("orphan uuid");
    let orphan_path: Option<String> =
        db::query!("SELECT storage_path FROM submission_discussion_files WHERE id = {orphan_id}")
            .select_one_as::<String>()
            .await?;
    let orphan_blob: PathBuf = Path::new("uploads").join(orphan_path.expect("orphan path"));
    assert!(orphan_blob.exists(), "orphan blob should exist before cleanup");
    let old_created_at = ts("2026-05-30T00:00:00Z");
    db::query!("UPDATE submission_discussion_files SET created_at = {old_created_at} WHERE id = {orphan_id}")
        .update()
        .await?;
    let removed = discussion::cleanup_orphan_attachments().await?;
    assert!(removed >= 1, "orphan attachment must be removed");
    let orphan_rows: i64 = db::query!("SELECT count(*) FROM submission_discussion_files WHERE id = {orphan_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    assert_eq!(orphan_rows, 0);
    assert!(!orphan_blob.exists(), "orphan blob must be removed");
    let attached_rows: i64 = db::query!(
        "SELECT count(*) FROM submission_discussion_files WHERE id = {file_uuid} AND message_id IS NOT NULL"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    assert_eq!(attached_rows, 1);
    let still_downloadable = app
        .get(format!("/api/v1/public/discussion-access/files/{file_id}"))
        .cookie(&cookie_name_one, &cookie_one)
        .await;
    still_downloadable.assert_ok();

    Ok(())
}
