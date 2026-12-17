mod support;

use app::dto::notifications::EnqueueEmailInput;
use app::jobs::SendOutboxEmailJob;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::notifications;
use app::support::AppError;
use laravel::db;
use laravel::mail::{self, Message};
use laravel::queue;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

#[derive(db::FromRow)]
struct OutboxRow {
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    purpose: String,
    recipient: String,
    subject: String,
    body_html: String,
    body_text: String,
    status: String,
    attempts: i32,
    last_error: Option<String>,
    sent_at: Option<Timestamp>,
}

async fn load_outbox_row(id: Uuid) -> laravel::Result<Option<OutboxRow>> {
    db::query!(
        "SELECT workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
                status, attempts, last_error, sent_at
         FROM email_outbox
         WHERE id = {id}"
    )
    .select_one_as::<OutboxRow>()
    .await
}

async fn insert_outbox_row(
    workspace_id: Uuid,
    sender_user_id: Uuid,
    recipient: &str,
    subject: &str,
    status: &str,
    purpose: &str,
    age_seconds: i64,
) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let body_html = "<p>Isi email</p>";
    let body_text = "Isi email";
    db::query!(
        "INSERT INTO email_outbox
         (id, workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
          status, attempts, created_at, updated_at)
         VALUES ({id}, {workspace_id}, {sender_user_id}, {purpose}, {recipient}, {subject},
                 {body_html}, {body_text}, {status}, 0,
                 clock_timestamp() - ({age_seconds}::int * interval '1 second'), clock_timestamp())"
    )
    .insert()
    .await?;

    Ok(id)
}

fn app_with_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[laravel::test]
fn validate_email_accepts_valid_addresses_and_rejects_injection() {
    for valid in ["admin@nuralink.test", "a.b+tag@sub.example.co.id", "User@Example.COM"] {
        assert!(notifications::validate_email(valid), "{valid} should be valid");
    }

    let too_long = format!("{}@example.com", "a".repeat(310));
    let invalid_addresses = [
        "",
        "   ",
        "plainaddress",
        "@example.com",
        "user@",
        "user@@example.com",
        "user@example.com\r\nBcc: evil@example.com",
        "user\n@example.com",
        "user name@example.com",
        "user@exa mple.com",
        "user@example.com\t",
        too_long.as_str(),
    ];
    for invalid in invalid_addresses {
        assert!(
            !notifications::validate_email(invalid),
            "{invalid:?} should be rejected"
        );
    }
}

#[laravel::test]
async fn mail_settings_expose_non_secret_configuration_defaults(_app: Application) {
    let settings = notifications::mail_settings().await;
    assert_eq!(settings.mailer, "log");
    assert_eq!(settings.from_address, "hello@example.com");
    assert_eq!(settings.from_name, "Nuralink");
    assert_eq!(settings.queue_connection, "database");
}

#[laravel::test]
async fn enqueue_validation_rejects_crlf_and_blank_fields(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await.auth_user();
    let _queue = queue::fake();

    let long_subject = "s".repeat(256);
    let long_purpose = "p".repeat(65);
    let cases = [
        (
            "recipient",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test\r\nBcc: evil@example.com".to_owned(),
                subject: "Halo".to_owned(),
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "recipient",
            EnqueueEmailInput {
                recipient: "bukan-email".to_owned(),
                subject: "Halo".to_owned(),
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "subject",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test".to_owned(),
                subject: "Halo\r\nBcc: evil@example.com".to_owned(),
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "subject",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test".to_owned(),
                subject: "   ".to_owned(),
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "subject",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test".to_owned(),
                subject: long_subject,
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "body_html",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test".to_owned(),
                subject: "Halo".to_owned(),
                body_html: "   ".to_owned(),
                body_text: None,
                purpose: None,
            },
        ),
        (
            "purpose",
            EnqueueEmailInput {
                recipient: "admin@nuralink.test".to_owned(),
                subject: "Halo".to_owned(),
                body_html: "<p>Hi</p>".to_owned(),
                body_text: None,
                purpose: Some(long_purpose),
            },
        ),
    ];

    for (expected_field, input) in cases {
        let error = notifications::enqueue(&admin, input)
            .await
            .expect_err("invalid input must be rejected");
        match error {
            AppError::Validation { field, message } => {
                assert_eq!(field, expected_field);
                assert!(!message.is_empty(), "message for {expected_field} is present");
            }
            other => panic!("unexpected error for {expected_field}: {other:?}"),
        }
    }

    app.assert_database_empty("email_outbox").await;

    Ok(())
}

#[laravel::test]
async fn enqueue_trims_input_and_dispatches_job_that_sends_mail(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let auth = admin.auth_user();
    let mail = mail::fake();
    let queue = queue::fake();

    let item = notifications::enqueue(
        &auth,
        EnqueueEmailInput {
            recipient: "  admin@nuralink.test  ".to_owned(),
            subject: "  Halo dari outbox  ".to_owned(),
            body_html: "<p>Isi email</p>".to_owned(),
            body_text: None,
            purpose: None,
        },
    )
    .await
    .expect("enqueue succeeds");

    assert_eq!(item.recipient, "admin@nuralink.test");
    assert_eq!(item.subject, "Halo dari outbox");
    assert_eq!(item.purpose, "system");
    assert_eq!(item.status, "pending");
    assert_eq!(item.attempts, 0);
    assert!(item.last_error.is_none());
    assert!(item.sent_at.is_none());

    let outbox_id = item.id;
    queue.assert_pushed_times::<SendOutboxEmailJob>(1);
    queue.assert_pushed_where::<SendOutboxEmailJob>(|job| job.outbox_id == outbox_id);

    let stored = load_outbox_row(outbox_id).await?.expect("outbox row exists");
    assert_eq!(stored.status, "pending");
    assert_eq!(stored.attempts, 0);
    assert_eq!(stored.workspace_id, demo_id(DEMO_WORKSPACE_ID));
    assert_eq!(stored.sender_user_id, Some(demo_id(DEMO_ADMIN_ID)));
    assert_eq!(stored.body_html, "<p>Isi email</p>");
    assert_eq!(stored.body_text, "");
    mail.assert_nothing_sent();

    drop(queue);
    app.job(SendOutboxEmailJob { outbox_id }).await.assert_succeeded();

    let stored = load_outbox_row(outbox_id).await?.expect("outbox row exists");
    assert_eq!(stored.status, "sent");
    assert_eq!(stored.attempts, 1);
    assert!(stored.last_error.is_none());
    assert!(stored.sent_at.is_some());
    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("admin@nuralink.test")
            && sent.subject() == "Halo dari outbox"
            && sent.html() == Some("<p>Isi email</p>")
            && sent.text() == Some("")
    });

    Ok(())
}

#[laravel::test]
async fn api_admin_sends_test_email_through_outbox_and_mail_fake(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();

    let response = app
        .post("/api/v1/workspace/email-outbox/test")
        .token(DEMO_API_TOKEN)
        .await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["recipient"], "admin@nuralink.test");
    assert_eq!(body["purpose"], "system_test");
    assert_eq!(body["subject"], "Tes email Nuralink");
    assert_eq!(body["status"], "sent");
    assert_eq!(body["attempts"], 1);
    assert!(body["last_error"].is_null());
    assert!(body["sent_at"].is_string());
    assert!(body["created_at"].is_string());
    let id = Uuid::parse_str(body["id"].as_str().expect("id is a string")).expect("id is a UUID");

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_to::<Message>("admin@nuralink.test");
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("admin@nuralink.test")
            && sent.subject() == "Tes email Nuralink"
            && sent
                .html()
                .is_some_and(|html| html.contains("PSB FEB UI") && html.contains("Admin Nuralink"))
            && sent
                .text()
                .is_some_and(|text| text.contains("PSB FEB UI") && text.contains("Admin Nuralink"))
    });

    let stored = load_outbox_row(id).await?.expect("outbox row exists");
    assert_eq!(stored.workspace_id, demo_id(DEMO_WORKSPACE_ID));
    assert_eq!(stored.sender_user_id, Some(demo_id(DEMO_ADMIN_ID)));
    assert_eq!(stored.purpose, "system_test");
    assert_eq!(stored.recipient, "admin@nuralink.test");
    assert_eq!(stored.subject, "Tes email Nuralink");
    assert_eq!(stored.status, "sent");
    assert_eq!(stored.attempts, 1);
    assert!(stored.last_error.is_none());
    assert!(stored.sent_at.is_some());
    assert!(stored.body_html.contains("<p>Halo Admin Nuralink,</p>"));
    assert!(stored.body_html.contains("PSB FEB UI"));
    assert!(stored.body_text.contains("workspace PSB FEB UI"));
    assert!(stored.body_text.contains("UTC"));

    let list = app.get("/api/v1/workspace/email-outbox").token(DEMO_API_TOKEN).await;
    list.assert_ok();
    let list_body = list.json();
    assert_eq!(list_body["total"].as_i64(), Some(1));
    let items = list_body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 1);
    let first = items[0].as_object().expect("item object");
    assert_eq!(first["id"], id.to_string());
    assert_eq!(first["purpose"], "system_test");
    assert_eq!(first["recipient"], "admin@nuralink.test");
    assert_eq!(first["subject"], "Tes email Nuralink");
    assert_eq!(first["status"], "sent");
    assert_eq!(first["attempts"], 1);
    assert_eq!(first["last_error"], serde_json::Value::Null);
    assert!(first["created_at"].is_string());
    assert!(first["sent_at"].is_string());
    let keys: Vec<&str> = first.keys().map(String::as_str).collect();
    assert_eq!(keys.len(), 9, "outbox items expose only the public fields");
    assert!(!keys.contains(&"body_html"));
    assert!(!keys.contains(&"body_text"));
    assert!(!list.text().contains("Halo Admin Nuralink"));

    app.get("/api/v1/workspace/email-outbox?limit=0")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("items", 1);
    app.get("/api/v1/workspace/email-outbox?limit=abc")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("items", 1);

    let other_workspace = create_workspace("Other Workspace", "other-email-outbox").await?;
    create_role(other_workspace, "other_settings", "Other Settings", &["settings"]).await?;
    let other_admin = create_member(
        other_workspace,
        "other.admin@nuralink.test",
        "Other Admin",
        "other_settings",
        &[],
    )
    .await?;
    let other_token = "other-workspace-email-token";
    create_api_token(other_admin.user.id, other_workspace, other_token).await?;
    app.get("/api/v1/workspace/email-outbox")
        .token(other_token)
        .await
        .assert_ok()
        .assert_json(json!({ "items": [], "total": 0 }));

    Ok(())
}

#[laravel::test]
async fn api_outbox_lists_newest_first_with_total_workspace_scope_and_clamped_limit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let sender_id = demo_id(DEMO_ADMIN_ID);
    let other_workspace = create_workspace("Other Workspace", "other-outbox-order").await?;

    insert_outbox_row(
        workspace_id,
        sender_id,
        "first@nuralink.test",
        "Pertama",
        "sent",
        "notification",
        180,
    )
    .await?;
    insert_outbox_row(
        workspace_id,
        sender_id,
        "second@nuralink.test",
        "Kedua",
        "failed",
        "notification",
        120,
    )
    .await?;
    let third = insert_outbox_row(
        workspace_id,
        sender_id,
        "third@nuralink.test",
        "Ketiga",
        "pending",
        "notification",
        60,
    )
    .await?;
    insert_outbox_row(
        other_workspace,
        sender_id,
        "other@nuralink.test",
        "Lain",
        "pending",
        "notification",
        30,
    )
    .await?;

    let limited = app
        .get("/api/v1/workspace/email-outbox?limit=2")
        .token(DEMO_API_TOKEN)
        .await;
    limited.assert_ok();
    let body = limited.json();
    assert_eq!(body["total"].as_i64(), Some(3));
    assert_eq!(body["items"][0]["id"], third.to_string());
    assert_eq!(body["items"][0]["subject"], "Ketiga");
    assert_eq!(body["items"][0]["status"], "pending");
    assert!(body["items"][0]["sent_at"].is_null());
    assert_eq!(body["items"][1]["subject"], "Kedua");
    assert_eq!(body["items"][1]["status"], "failed");

    app.get("/api/v1/workspace/email-outbox?limit=0")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("items", 1);
    app.get("/api/v1/workspace/email-outbox?limit=999")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("items", 3);
    app.get("/api/v1/workspace/email-outbox?limit=abc")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("items", 3)
        .assert_json_path("total", 3);

    Ok(())
}

#[laravel::test]
async fn notifications_endpoints_require_authentication(app: Application) {
    app.get("/api/v1/workspace/email-outbox")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/workspace/email-outbox/test")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/settings/email").await.assert_redirect_to("/login");
    app.post("/settings/email/test").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn permissions_follow_settings_permission_and_admin_roles(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let editor_token = "editor-email-outbox-token";
    create_api_token(editor.user.id, workspace_id, editor_token).await?;

    app.get("/api/v1/workspace/email-outbox")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/workspace/email-outbox/test")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/settings/email").acting_as(&editor).await.assert_forbidden();
    app.post("/settings/email/test")
        .acting_as(&editor)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(
        workspace_id,
        "email_settings_only",
        "Email Settings Only",
        &["settings"],
    )
    .await?;
    let settings_member = create_member(
        workspace_id,
        "email.settings@nuralink.test",
        "Email Settings",
        "email_settings_only",
        &[],
    )
    .await?;
    let settings_token = "email-settings-only-token";
    create_api_token(settings_member.user.id, workspace_id, settings_token).await?;

    app.get("/api/v1/workspace/email-outbox")
        .token(settings_token)
        .await
        .assert_ok()
        .assert_json(json!({ "items": [], "total": 0 }));
    app.post("/api/v1/workspace/email-outbox/test")
        .token(settings_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/settings/email")
        .acting_as(&settings_member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .has("email_settings")
        .has_count("email_outbox", 0);
    app.post("/settings/email/test")
        .acting_as(&settings_member)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "email_users_only", "Email Users Only", &["users"]).await?;
    let users_member = create_member(
        workspace_id,
        "email.users@nuralink.test",
        "Email Users",
        "email_users_only",
        &[],
    )
    .await?;
    app.get("/settings/email")
        .acting_as(&users_member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .has("email_settings")
        .has_count("email_outbox", 0);

    let super_admin = create_member(
        workspace_id,
        "email.super@nuralink.test",
        "Email Super",
        "super_admin",
        &[],
    )
    .await?;
    let super_token = "email-super-admin-token";
    create_api_token(super_admin.user.id, workspace_id, super_token).await?;
    app.post("/api/v1/workspace/email-outbox/test")
        .token(super_token)
        .await
        .assert_ok()
        .assert_json_path("recipient", "email.super@nuralink.test")
        .assert_json_path("purpose", "system_test")
        .assert_json_path("status", "sent");
    mail.assert_sent_times::<Message>(1);

    Ok(())
}

#[laravel::test]
async fn web_admin_sends_test_email_with_redirect_toast_and_outbox_props(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let mail = mail::fake();

    let response = app.post("/settings/email/test").acting_as(&admin).await;
    response.assert_redirect_to("/settings/email");

    let page = app
        .get("/settings/email")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .has("email_settings")
        .equals("email_settings.mailer", "log")
        .equals("email_settings.from_address", "hello@example.com")
        .equals("email_settings.from_name", "Nuralink")
        .equals("email_settings.queue_connection", "database")
        .has_count("email_outbox", 1)
        .equals("email_outbox.0.recipient", "admin@nuralink.test")
        .equals("email_outbox.0.subject", "Tes email Nuralink")
        .equals("email_outbox.0.purpose", "system_test")
        .equals("email_outbox.0.status", "sent")
        .equals("email_outbox.0.attempts", 1)
        .has("email_outbox.0.sent_at")
        .equals("email_outbox.0.last_error", serde_json::Value::Null)
        .flash("toast", "Email tes telah diantrekan.");

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_to::<Message>("admin@nuralink.test");

    app.get("/settings/audit")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "audit")
        .has("email_settings")
        .has_count("email_outbox", 1);

    Ok(())
}

#[laravel::test]
async fn test_email_is_rate_limited_to_two_requests_per_minute(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();

    app.post("/api/v1/workspace/email-outbox/test")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post("/api/v1/workspace/email-outbox/test")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post("/api/v1/workspace/email-outbox/test")
        .token(DEMO_API_TOKEN)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.post("/settings/email/test")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_member(
        workspace_id,
        "rate.super@nuralink.test",
        "Rate Super",
        "super_admin",
        &[],
    )
    .await?;
    let super_token = "rate-limit-super-token";
    create_api_token(super_admin.user.id, workspace_id, super_token).await?;
    app.post("/api/v1/workspace/email-outbox/test")
        .token(super_token)
        .await
        .assert_ok()
        .assert_json_path("recipient", "rate.super@nuralink.test");

    mail.assert_sent_times::<Message>(3);

    Ok(())
}

#[laravel::test]
async fn send_outbox_item_marks_invalid_delivery_failed_without_retrying(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let sender_id = demo_id(DEMO_ADMIN_ID);
    let outbox_id = insert_outbox_row(
        workspace_id,
        sender_id,
        "not-an-email",
        "Tes gagal",
        "pending",
        "notification",
        0,
    )
    .await?;

    notifications::send_outbox_item(outbox_id)
        .await
        .expect("delivery failure is recorded on the row");

    let row = load_outbox_row(outbox_id).await?.expect("outbox row exists");
    assert_eq!(row.status, "failed");
    assert_eq!(row.attempts, 1);
    assert!(row.sent_at.is_none());
    assert!(
        row.last_error
            .as_deref()
            .is_some_and(|message| !message.is_empty() && message.chars().count() <= 500),
        "last_error is populated and bounded: {:?}",
        row.last_error
    );
    mail.assert_nothing_sent();

    notifications::send_outbox_item(outbox_id)
        .await
        .expect("already-failed item is skipped");
    let row = load_outbox_row(outbox_id).await?.expect("outbox row exists");
    assert_eq!(row.status, "failed");
    assert_eq!(row.attempts, 1);

    let missing_id = laravel::str::uuid7();
    notifications::send_outbox_item(missing_id)
        .await
        .expect("missing row is skipped idempotently");

    Ok(())
}

#[laravel::test(app = app_with_database_queue)]
async fn test_email_stays_pending_in_outbox_when_queue_connection_is_database(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let mail = mail::fake();

    let item = notifications::send_test_email(&admin.auth_user())
        .await
        .expect("enqueue succeeds");
    assert_eq!(item.status, "pending");
    assert_eq!(item.attempts, 0);
    assert!(item.sent_at.is_none());

    let job_count: Option<i64> = db::query!("SELECT count(*) AS count FROM jobs").scalar::<i64>().await?;
    assert_eq!(job_count, Some(1));
    let payload: Option<String> = db::query!("SELECT payload FROM jobs LIMIT 1").select_one_as().await?;
    let payload = payload.expect("queued job payload exists");
    assert!(
        payload.contains("SendOutboxEmailJob"),
        "queued payload names the job: {payload}"
    );
    assert!(
        payload.contains(&item.id.to_string()),
        "queued payload carries the outbox id: {payload}"
    );

    let row = load_outbox_row(item.id).await?.expect("outbox row exists");
    assert_eq!(row.status, "pending");
    assert_eq!(row.attempts, 0);
    assert!(row.sent_at.is_none());
    mail.assert_nothing_sent();

    Ok(())
}
