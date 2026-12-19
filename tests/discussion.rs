mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::discussion::{normalize_whatsapp_phone, parse_limit, sanitize_mentions};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R', 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89,
];
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, principal, seed_demo,
    submit_public_page,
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

async fn discussion_page(app: &Application, officers: Value) -> (String, String, String) {
    let (asset_id, slug) = create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Discussion Page",
            "slug": "discussion-page",
            "initial_draft": { "settings": { "officers": officers } }
        }),
    )
    .await;
    let receipt = submit_public_page(app, &slug, json!({ "f_name": "Diskusi Respondent" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    (asset_id, slug, submission_id)
}

async fn send_action(
    app: &Application,
    token: &str,
    asset_id: &str,
    submission_id: &str,
    body: Value,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
    ))
    .token(token)
    .json(body)
    .await
}

async fn outbox_rows(recipient: &str) -> laravel::Result<Vec<(String, String, String)>> {
    #[derive(db::FromRow)]
    struct Row {
        purpose: String,
        subject: String,
        body_text: String,
    }
    let rows: Vec<Row> = db::query!(
        "SELECT purpose, subject, body_text FROM email_outbox
         WHERE recipient = {recipient} AND purpose = 'discussion_message'
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<Row>()
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.purpose, row.subject, row.body_text))
        .collect())
}

#[laravel::test]
async fn discussion_thread_policy_validation_and_mentions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, _, submission_id) = discussion_page(&app, json!([])).await;

    // Thread baseline capabilities, templates, and empty history.
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("status", "pending")
    .assert_json_path("pageTitle", "Discussion Page")
    .assert_json_path("capabilities.canReadThread", true)
    .assert_json_path("capabilities.canSendMessage", true)
    .assert_json_path("capabilities.canChangeStatus", true)
    .assert_json_path("unreadCount", 0)
    .assert_json_path("nextBefore", Value::Null)
    .assert_json_path("messages", json!([]));
    let templates = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
        ))
        .token(DEMO_API_TOKEN)
        .await
        .json()["messageTemplates"]
        .clone();
    let groups: Vec<&str> = templates
        .as_array()
        .expect("templates")
        .iter()
        .filter_map(|template| template["group"].as_str())
        .collect();
    assert!(groups.contains(&"discussion_reply"));
    assert!(groups.contains(&"officer_whatsapp"));
    assert!(groups.contains(&"respondent_whatsapp"));

    // Page size capped (TICKETS-DISCUSSION-001) and invalid cursor (002).
    assert_eq!(parse_limit(Some("101")), 100);
    assert_eq!(parse_limit(Some("0")), 50);
    assert_eq!(parse_limit(Some("invalid")), 50);
    assert_eq!(parse_limit(None), 50);
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion?before=invalid"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_CURSOR");
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion?before={}",
        Uuid::nil()
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_CURSOR");

    // Validation failures: status change rejected (003), blank body / action id, malformed JSON.
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "status": "approved", "body": "done", "client_action_id": "A" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "   ", "client_action_id": "A" }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "hello", "client_action_id": " " }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
    ))
    .token(DEMO_API_TOKEN)
    .header("content-type", "application/json")
    .body("{")
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_BODY");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/actions"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "body": "hello", "client_action_id": "A" }))
    .await
    .assert_ok()
    .assert_json_path("statusChanged", false)
    .assert_json_path("notifiedCount", 0)
    .assert_json_path("messages.0.body", "hello");
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("messages.0.body", "hello")
    .assert_json_path("unreadCount", 0);

    // Missing principal, malformed identifiers, and denied access.
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .await
    .assert_unauthorized()
    .assert_json_path("code", "UNAUTHORIZED");
    app.get("/api/v1/assets/not-a-uuid/submissions/not-a-uuid/discussion")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let no_access = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "discussion.noaccess@example.test",
        "No Access",
        "field_staff",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(no_access.user.id, demo_id(DEMO_WORKSPACE_ID), "noaccess-token").await?;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token("noaccess-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");
    send_action(
        &app,
        "noaccess-token",
        &asset_id,
        &submission_id,
        json!({ "body": "hello", "client_action_id": "B" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    // Reader without approve grant is denied even with project access.
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "discussion_reader",
        "Reader",
        &["responses"],
    )
    .await?;
    let reader = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "discussion.reader@example.test",
        "Reader Only",
        "discussion_reader",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(reader.user.id, demo_id(DEMO_WORKSPACE_ID), "reader-token").await?;
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token("reader-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    // Duplicate mention target suppressed by pair (005).
    let sanitized = sanitize_mentions(&[
        json!({ "name": "Alpha", "user_id": "A" })
            .as_object()
            .map(|_| app::dto::discussion::DiscussionMentionDto {
                user_id: Some("A".to_owned()),
                officer_id: None,
                name: "Alpha".to_owned(),
            })
            .expect("mention"),
        app::dto::discussion::DiscussionMentionDto {
            user_id: Some("A".to_owned()),
            officer_id: None,
            name: "Beta".to_owned(),
        },
    ]);
    assert_eq!(sanitized.len(), 1);
    assert_eq!(sanitized[0].name, "Alpha");

    Ok(())
}

#[laravel::test]
async fn discussion_officer_access_pagination_read_watermark_and_replay(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    create_role(
        demo_id(DEMO_WORKSPACE_ID),
        "discussion_officer",
        "Officer",
        &["responses"],
    )
    .await?;
    let officer = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "discussion.officer@example.test",
        "Officer Diskusi",
        "discussion_officer",
        &[],
    )
    .await?;
    create_api_token(officer.user.id, demo_id(DEMO_WORKSPACE_ID), "officer-token").await?;
    let officers = json!([{
        "id": "off-disc",
        "user_id": officer.user.id.to_string(),
        "email": "discussion.officer@example.test",
        "name": "Officer Diskusi",
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": true
    }]);
    let (asset_id, _, submission_id) = discussion_page(&app, officers).await;

    // Roster-linked officer without project access can read and send, but cannot change status.
    let thread = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
        ))
        .token("officer-token")
        .await;
    thread
        .assert_ok()
        .assert_json_path("capabilities.canReadThread", true)
        .assert_json_path("capabilities.canSendMessage", true)
        .assert_json_path("capabilities.canChangeStatus", false);
    send_action(
        &app,
        "officer-token",
        &asset_id,
        &submission_id,
        json!({ "body": "  Halo dari officer  ", "client_action_id": "off-1" }),
    )
    .await
    .assert_ok()
    .assert_json_path("message.body", "Halo dari officer")
    .assert_json_path("message.authorName", "Officer Diskusi")
    .assert_json_path("statusChanged", false);

    // Admin sees unread from another user, marks read, then unread clears.
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("unreadCount", 1);
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/read"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("ok", true);
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("unreadCount", 0);

    // Read watermark never decreases (006): future watermark survives an earlier read call.
    let future = ts("2026-06-01T06:00:00Z");
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let submission_uuid = Uuid::parse_str(&submission_id).expect("uuid");
    db::query!(
        "UPDATE submission_discussion_reads SET last_read_at = {future}
         WHERE submission_id = {submission_uuid} AND user_id = {admin_id}"
    )
    .update()
    .await?;
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/read"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok();
    let stored: Option<Timestamp> = db::query!(
        "SELECT last_read_at FROM submission_discussion_reads
         WHERE submission_id = {submission_uuid} AND user_id = {admin_id}"
    )
    .select_one_as::<Timestamp>()
    .await?;
    assert_eq!(stored.map(|value| value.as_second()), Some(future.as_second()));

    // Pagination newest first internally, reversed for display, cursor for older rows.
    app.travel_to(ts("2026-06-01T01:00:00Z"));
    send_action(
        &app,
        "officer-token",
        &asset_id,
        &submission_id,
        json!({ "body": "Pesan satu", "client_action_id": "p-1" }),
    )
    .await
    .assert_ok();
    app.travel_to(ts("2026-06-01T01:01:00Z"));
    send_action(
        &app,
        "officer-token",
        &asset_id,
        &submission_id,
        json!({ "body": "Pesan dua", "client_action_id": "p-2" }),
    )
    .await
    .assert_ok();
    app.travel_to(ts("2026-06-01T01:02:00Z"));
    let replay = send_action(
        &app,
        "officer-token",
        &asset_id,
        &submission_id,
        json!({ "body": "Pesan dua", "client_action_id": "p-2" }),
    )
    .await;
    replay.assert_ok();
    let replay_message_id = replay.json()["message"]["id"].as_str().expect("message id").to_owned();

    let page_one = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion?limit=2"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    page_one.assert_ok();
    let page_one_json = page_one.json();
    let messages = page_one_json["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0]["body"], "Pesan satu");
    assert_eq!(messages[1]["body"], "Pesan dua");
    assert_eq!(messages[1]["id"], replay_message_id.as_str());
    let cursor = page_one_json["nextBefore"].as_str().expect("nextBefore").to_owned();
    let encoded_cursor = cursor.replace('|', "%7C").replace('+', "%2B").replace(':', "%3A");
    let page_two = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion?limit=2&before={encoded_cursor}"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    page_two.assert_ok();
    let page_two_json = page_two.json();
    let older = page_two_json["messages"].as_array().expect("older messages");
    assert_eq!(older.len(), 1);
    assert_eq!(older[0]["body"], "Halo dari officer");
    assert!(page_two_json["nextBefore"].is_string());
    let oldest_cursor = page_two_json["nextBefore"].as_str().expect("oldest cursor").to_owned();
    let encoded_oldest = oldest_cursor
        .replace('|', "%7C")
        .replace('+', "%2B")
        .replace(':', "%3A");
    let page_three = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion?before={encoded_oldest}"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    page_three
        .assert_ok()
        .assert_json_path("messages", json!([]))
        .assert_json_path("nextBefore", Value::Null);

    // Replaying an action id returns the existing message and does not create a duplicate row.
    let total: i64 =
        db::query!("SELECT count(*) FROM submission_discussion_messages WHERE submission_id = {submission_uuid}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(total, 3);

    Ok(())
}

#[laravel::test]
async fn discussion_mentions_notifications_whatsapp_and_web_routes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, _, submission_id) = discussion_page(&app, json!([])).await;
    let editor_id = demo_id(DEMO_EDITOR_ID);

    // WhatsApp phone normalization (007) and link builder.
    assert_eq!(normalize_whatsapp_phone("0812-000-0000")?, "628120000000");
    assert!(normalize_whatsapp_phone("123").is_err());
    assert!(normalize_whatsapp_phone("0812-abc").is_err());
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/whatsapp-intent"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "phone": "0812-000-0000", "target_name": "Budi", "message": "Mohon lengkapi berkas" }))
    .await
    .assert_ok()
    .assert_json_path("ok", true)
    .assert_json_path("phone", "628120000000");
    let wa = app
        .post(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/whatsapp-intent"
        ))
        .token(DEMO_API_TOKEN)
        .json(json!({ "phone": "0812-000-0000", "message": "Mohon lengkapi berkas & KTP" }))
        .await;
    wa.assert_ok();
    let link = wa.json()["link"].as_str().expect("wa link").to_owned();
    assert!(link.starts_with("https://wa.me/628120000000?text="));
    assert!(link.contains("Mohon"));
    assert!(wa.json()["phone"] == "628120000000");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/whatsapp-intent"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "phone": "123" }))
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/whatsapp-intent"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "phone": "081200000000", "message": "x".repeat(5001) }))
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/whatsapp-intent"
    ))
    .token(DEMO_API_TOKEN)
    .header("content-type", "application/json")
    .body("{")
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_BODY");
    let thread = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    thread
        .assert_ok()
        .assert_json_path("messages.1.kind", "whatsapp_intent")
        .assert_json_path_where("messages.1.metadata.link", |value: String| {
            value.starts_with("https://wa.me/628120000000")
        });

    // Mentions with notifications disabled yield zero sends (008).
    let before = outbox_rows("editor@nuralink.test").await?.len();
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "body": "Ready",
            "client_action_id": "no-notify",
            "notify_emails": false,
            "mentions": [{ "name": "Editor Nuralink", "user_id": editor_id.to_string() }]
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("statusChanged", false)
    .assert_json_path("notifiedCount", 0)
    .assert_json_path("message.mentions.0.name", "Editor Nuralink");
    assert_eq!(outbox_rows("editor@nuralink.test").await?.len(), before);

    // Duplicate mention targets are suppressed in the stored message.
    let notified = send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "body": "Mohon cek data ini",
            "client_action_id": "notify-1",
            "notify_emails": true,
            "mentions": [
                { "name": "Editor Nuralink", "user_id": editor_id.to_string() },
                { "name": "Duplikat", "user_id": editor_id.to_string() },
                { "name": "Tanpa ID" },
                { "name": "Admin Diri Sendiri", "user_id": DEMO_ADMIN_ID }
            ]
        }),
    )
    .await;
    notified
        .assert_ok()
        .assert_json_path(
            "message.mentions",
            json!([
                { "user_id": editor_id.to_string(), "name": "Editor Nuralink" },
                { "user_id": DEMO_ADMIN_ID, "name": "Admin Diri Sendiri" }
            ]),
        )
        .assert_json_path("notifiedCount", 1)
        .assert_json_path("statusChanged", false);
    let rows = outbox_rows("editor@nuralink.test").await?;
    assert_eq!(rows.len(), before + 1);
    assert_eq!(rows.last().expect("outbox row").0, "discussion_message");
    assert!(rows.last().expect("outbox row").2.contains("Admin Nuralink"));
    assert!(
        rows.last()
            .expect("outbox row")
            .2
            .contains(&format!("/responses?page={asset_id}&submission={submission_id}"))
    );

    // Web routes: responses page exposes discussion props, send/read/whatsapp-intent redirect with flash.
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let sent = app
        .post(format!("/responses/{asset_id}/{submission_id}/discussion/actions"))
        .acting_as(&admin)
        .json(json!({ "body": "Pesan via web", "client_action_id": "web-1", "notify_emails": false }))
        .await;
    sent.assert_redirect_to(format!("/responses?page={asset_id}&submission={submission_id}"));
    let page = app
        .get(format!("/responses?page={asset_id}&submission={submission_id}"))
        .acting_as(&admin)
        .with_cookies_from(&sent)
        .await;
    page.assert_ok();
    let page_json = inertia_page_json(&page);
    assert_eq!(page_json["component"], "Responses/Index");
    assert_eq!(page_json["props"]["discussion"]["capabilities"]["canSendMessage"], true);
    assert_eq!(
        page_json["props"]["discussion"]["messages"]
            .as_array()
            .map(|items| items.len()),
        Some(5)
    );
    assert_eq!(page_json["props"]["discussion"]["messages"][4]["body"], "Pesan via web");
    let candidates = page_json["props"]["discussion_mentions"]
        .as_array()
        .expect("mention candidates");
    assert!(
        candidates
            .iter()
            .any(|candidate| candidate["name"] == "Editor Nuralink")
    );
    app.post(format!("/responses/{asset_id}/{submission_id}/discussion/read"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/responses?page={asset_id}&submission={submission_id}"));
    let wa_web = app
        .post(format!("/responses/{asset_id}/{submission_id}/whatsapp-intent"))
        .acting_as(&admin)
        .json(json!({ "phone": "0812 3456 789", "message": "Halo dari web" }))
        .await;
    wa_web.assert_redirect_to(format!("/responses?page={asset_id}&submission={submission_id}"));
    let wa_page = app
        .get(format!("/responses?page={asset_id}&submission={submission_id}"))
        .acting_as(&admin)
        .with_cookies_from(&wa_web)
        .await;
    let wa_json = inertia_page_json(&wa_page);
    let flash_link = wa_json["flash"]["discussion_whatsapp_link"]
        .as_str()
        .expect("whatsapp flash link");
    assert!(flash_link.starts_with("https://wa.me/628123456789"));

    Ok(())
}

#[laravel::test]
async fn discussion_attachments_upload_attach_download_and_web_routes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let (asset_id, _, submission_id) = discussion_page(&app, json!([])).await;
    let upload_url = format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/attachments");

    // Missing file and unsupported media are rejected.
    app.post(&upload_url)
        .token(DEMO_API_TOKEN)
        .form([("other", "value")])
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FILE");
    app.post(&upload_url)
        .token(DEMO_API_TOKEN)
        .attach(
            "file",
            Attachment::from_data(b"<html><script>alert(1)</script></html>".to_vec(), "x.html").mime("text/html"),
        )
        .await
        .assert_unprocessable()
        .assert_json_path("code", "UNSUPPORTED_MEDIA");

    // Staff API upload stages an unattached file.
    let uploaded = app
        .post(&upload_url)
        .token(DEMO_API_TOKEN)
        .attach(
            "file",
            Attachment::from_data(PNG_BYTES.to_vec(), "bukti.png").mime("image/png"),
        )
        .await;
    uploaded
        .assert_created()
        .assert_json_path("name", "bukti.png")
        .assert_json_path("mimeType", "image/png")
        .assert_json_path("size", PNG_BYTES.len() as i64);
    let file_id = uploaded.json()["id"].as_str().expect("file id").to_owned();

    // Action links the attachment and exposes it on the message and thread.
    let sent = send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "body": "Dengan lampiran",
            "client_action_id": "att-1",
            "notify_emails": false,
            "attachment_ids": [&file_id]
        }),
    )
    .await;
    sent.assert_ok()
        .assert_json_path("message.attachments.0.id", file_id.as_str())
        .assert_json_path("message.attachments.0.name", "bukti.png")
        .assert_json_path("message.attachments.0.mimeType", "image/png")
        .assert_json_path("message.attachments.0.size", PNG_BYTES.len() as i64);
    let thread = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    thread
        .assert_ok()
        .assert_json_path("messages.0.attachments.0.id", file_id.as_str());

    // A linked attachment cannot be attached again, duplicated, or exceed five per message.
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "Pakai lagi", "client_action_id": "att-2", "notify_emails": false, "attachment_ids": [&file_id] }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");
    let too_many: Vec<String> = (0..6).map(|_| laravel::str::uuid7().to_string()).collect();
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "Terlalu banyak", "client_action_id": "att-3", "notify_emails": false, "attachment_ids": too_many }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");
    let unknown = laravel::str::uuid7().to_string();
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "Asing", "client_action_id": "att-4", "notify_emails": false, "attachment_ids": [unknown] }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");
    let second_upload = app
        .post(&upload_url)
        .token(DEMO_API_TOKEN)
        .attach(
            "file",
            Attachment::from_data(b"Catatan diskusi".to_vec(), "catatan.txt").mime("text/plain"),
        )
        .await;
    second_upload.assert_created();
    let second_id = second_upload.json()["id"].as_str().expect("second id").to_owned();
    send_action(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "body": "Duplikat", "client_action_id": "att-5", "notify_emails": false, "attachment_ids": [&second_id, &second_id] }),
    )
    .await
    .assert_unprocessable()
    .assert_json_path("code", "INVALID_ATTACHMENTS");

    // Staff API download streams the stored bytes with safe headers.
    let download = app
        .get(format!(
            "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/attachments/{file_id}"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");
    assert!(
        download
            .header("content-disposition")
            .is_some_and(|value| value.contains("attachment") && value.contains("bukti.png")),
        "attachment disposition expected"
    );
    assert_eq!(download.bytes().as_ref(), PNG_BYTES);
    app.get(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/attachments/{}",
        laravel::str::uuid7()
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    // Web upload, action and download routes share the same service.
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let web_upload = app
        .post(format!("/responses/{asset_id}/{submission_id}/discussion/attachments"))
        .acting_as(&admin)
        .attach(
            "file",
            Attachment::from_data(b"Lampiran web".to_vec(), "web.txt").mime("text/plain"),
        )
        .await;
    web_upload
        .assert_created()
        .assert_json_path("name", "web.txt")
        .assert_json_path("mimeType", "text/plain");
    let web_file_id = web_upload.json()["id"].as_str().expect("web file id").to_owned();
    let web_sent = app
        .post(format!("/responses/{asset_id}/{submission_id}/discussion/actions"))
        .acting_as(&admin)
        .json(json!({
            "body": "Pesan web berlampiran",
            "client_action_id": "web-att-1",
            "notify_emails": false,
            "attachment_ids": [&web_file_id]
        }))
        .await;
    web_sent.assert_redirect_to(format!("/responses?page={asset_id}&submission={submission_id}"));
    let web_download = app
        .get(format!(
            "/responses/{asset_id}/{submission_id}/discussion/attachments/{web_file_id}"
        ))
        .acting_as(&admin)
        .await;
    web_download
        .assert_ok()
        .assert_header("content-type", "text/plain")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(web_download.bytes().as_ref(), b"Lampiran web");

    Ok(())
}
