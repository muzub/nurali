mod support;

use app::dto::message_templates::SaveMessageTemplatesRequest;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::message_templates;
use laravel::db;
use laravel::mail::{self, Message};
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use support::{
    create_api_token, create_member, create_published_page, create_role, create_workspace, demo_id, principal,
    seed_demo, submit_public_page,
};

#[derive(db::FromRow)]
struct OutboxRow {
    sender_user_id: Option<Uuid>,
    purpose: String,
    recipient: String,
    subject: String,
    body_html: String,
    body_text: String,
    status: String,
    attempts: i32,
    sent_at: Option<Timestamp>,
}

#[derive(db::FromRow)]
struct AuditMetadataRow {
    metadata: String,
}

#[derive(db::FromRow)]
struct UpdatedByRow {
    updated_by: Option<Uuid>,
}

async fn outbox_rows(workspace_id: Uuid) -> laravel::Result<Vec<OutboxRow>> {
    db::query!(
        "SELECT sender_user_id, purpose, recipient, subject, body_html, body_text,
                status, attempts, sent_at
         FROM email_outbox
         WHERE workspace_id = {workspace_id}
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<OutboxRow>()
    .await
}

async fn save_notification_settings(
    app: &Application,
    token: &str,
    officer: bool,
    respondent: bool,
    review: bool,
    recipients: &str,
) -> serde_json::Value {
    let response = app
        .put("/api/v1/workspace/notification-settings")
        .token(token)
        .json(json!({
            "officer_notifications_enabled": officer,
            "respondent_receipt_enabled": respondent,
            "review_notifications_enabled": review,
            "officer_recipients": recipients,
        }))
        .await;
    response.assert_ok();
    response.json()
}

fn notification_page_body(title: &str, slug: &str) -> serde_json::Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "nama", "type": "short", "label": "Nama Lengkap", "required": true },
                { "id": "email", "type": "email", "label": "Email Responden" },
                { "id": "rahasia", "type": "short", "label": "NIK Rahasia", "sensitive": true },
                { "id": "pin", "type": "pin", "label": "PIN Verifikasi" },
                { "id": "catatan", "type": "heading", "label": "Catatan" },
                {
                    "id": "pilihan",
                    "type": "checkboxes",
                    "label": "Pilihan",
                    "options": [
                        { "id": "a", "label": "Alpha" },
                        { "id": "b", "label": "Beta" }
                    ]
                }
            ]
        }
    })
}

fn full_answers(email: &str) -> serde_json::Value {
    json!({
        "nama": "Budi Santoso",
        "email": email,
        "rahasia": "3201010101010001",
        "pin": "1234",
        "catatan": "should be ignored",
        "pilihan": ["a", "b"]
    })
}

const RAW_SENSITIVE_VALUE: &str = "3201010101010001";

#[laravel::test]
async fn notification_settings_api_enforces_permissions_validates_and_normalizes(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.get("/api/v1/workspace/notification-settings")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.put("/api/v1/workspace/notification-settings")
        .json(json!({}))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/settings/email").await.assert_redirect_to("/login");
    app.post("/settings/email/notifications")
        .await
        .assert_redirect_to("/login");

    let defaults = json!({
        "officer_notifications_enabled": false,
        "respondent_receipt_enabled": false,
        "review_notifications_enabled": false,
        "officer_recipients": "",
        "telegram_enabled": false,
        "telegram_chat_id": "",
        "telegram_message_thread_id": null,
        "telegram_bot_token_set": false,
        "whatsapp_enabled": false,
        "whatsapp_gateway_url": "",
        "whatsapp_target": "",
        "whatsapp_api_key_set": false
    });
    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(defaults.clone());

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let editor_token = "editor-notification-settings-token";
    create_api_token(editor.user.id, workspace_id, editor_token).await?;
    app.get("/api/v1/workspace/notification-settings")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put("/api/v1/workspace/notification-settings")
        .token(editor_token)
        .json(json!({ "officer_notifications_enabled": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/settings/email/notifications")
        .acting_as(&editor)
        .json(json!({ "officer_notifications_enabled": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    let too_many = (0..51)
        .map(|index| format!("officer{index}@example.test"))
        .collect::<Vec<_>>()
        .join(",");
    let too_long = format!("{}@example.test", "a".repeat(4000));
    for recipients in [
        "not-an-email",
        "ok@example.test, bad address@example.test",
        too_many.as_str(),
        too_long.as_str(),
    ] {
        app.put("/api/v1/workspace/notification-settings")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "officer_notifications_enabled": true,
                "respondent_receipt_enabled": false,
                "review_notifications_enabled": false,
                "officer_recipients": recipients,
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path_where("field_errors.officer_recipients", |message: String| !message.is_empty());
    }
    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(defaults.clone());

    let normalized = save_notification_settings(
        &app,
        DEMO_API_TOKEN,
        true,
        false,
        true,
        " Officer1@Example.Test , officer2@example.test,officer1@example.test, , officer3@example.test ",
    )
    .await;
    assert_eq!(
        normalized,
        json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": false,
            "review_notifications_enabled": true,
            "officer_recipients": "officer1@example.test,officer2@example.test,officer3@example.test",
            "telegram_enabled": false,
            "telegram_chat_id": "",
            "telegram_message_thread_id": null,
            "telegram_bot_token_set": false,
            "whatsapp_enabled": false,
            "whatsapp_gateway_url": "",
            "whatsapp_target": "",
            "whatsapp_api_key_set": false
        })
    );
    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(normalized.clone());

    let stored_updated_by = db::query!(
        "SELECT updated_by
         FROM workspace_notification_settings
         WHERE workspace_id = {workspace_id}"
    )
    .select_one_as::<UpdatedByRow>()
    .await?
    .and_then(|row| row.updated_by);
    assert_eq!(stored_updated_by, Some(demo_id(DEMO_ADMIN_ID)));

    create_role(
        workspace_id,
        "notification_settings_only",
        "Notification Settings Only",
        &["settings"],
    )
    .await?;
    let settings_member = create_member(
        workspace_id,
        "notif.settings@nuralink.test",
        "Notif Settings",
        "notification_settings_only",
        &[],
    )
    .await?;
    let settings_token = "notification-settings-only-token";
    create_api_token(settings_member.user.id, workspace_id, settings_token).await?;
    let updated = save_notification_settings(
        &app,
        settings_token,
        true,
        true,
        true,
        "Lead@Example.Test, lead@example.test",
    )
    .await;
    assert_eq!(
        updated,
        json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": true,
            "review_notifications_enabled": true,
            "officer_recipients": "lead@example.test",
            "telegram_enabled": false,
            "telegram_chat_id": "",
            "telegram_message_thread_id": null,
            "telegram_bot_token_set": false,
            "whatsapp_enabled": false,
            "whatsapp_gateway_url": "",
            "whatsapp_target": "",
            "whatsapp_api_key_set": false
        })
    );
    app.get("/api/v1/workspace/notification-settings")
        .token(settings_token)
        .await
        .assert_ok()
        .assert_json(updated);

    let audit_row = db::query!(
        "SELECT metadata::text AS metadata
         FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'notification_settings_updated'
         ORDER BY created_at DESC, id DESC
         LIMIT 1"
    )
    .select_one_as::<AuditMetadataRow>()
    .await?
    .expect("audit event recorded");
    let metadata: serde_json::Value = serde_json::from_str(&audit_row.metadata).expect("audit metadata is JSON");
    assert_eq!(metadata["officer_notifications_enabled"], json!(true));
    assert_eq!(metadata["respondent_receipt_enabled"], json!(true));
    assert_eq!(metadata["review_notifications_enabled"], json!(true));
    assert_eq!(metadata["recipient_count"], json!(1));
    assert!(
        !audit_row.metadata.contains("lead@example.test"),
        "audit metadata must not store raw recipient emails"
    );

    let other_workspace = create_workspace("Other Workspace", "other-notification-settings").await?;
    create_role(
        other_workspace,
        "other_notif_settings",
        "Other Notif Settings",
        &["settings"],
    )
    .await?;
    let other_member = create_member(
        other_workspace,
        "other.notif@example.test",
        "Other Notif",
        "other_notif_settings",
        &[],
    )
    .await?;
    let other_token = "other-notification-settings-token";
    create_api_token(other_member.user.id, other_workspace, other_token).await?;

    app.get("/api/v1/workspace/notification-settings")
        .token(other_token)
        .await
        .assert_ok()
        .assert_json(defaults);
    let other_saved =
        save_notification_settings(&app, other_token, false, true, false, "Other.Officer@Example.Test").await;
    assert_eq!(
        other_saved,
        json!({
            "officer_notifications_enabled": false,
            "respondent_receipt_enabled": true,
            "review_notifications_enabled": false,
            "officer_recipients": "other.officer@example.test",
            "telegram_enabled": false,
            "telegram_chat_id": "",
            "telegram_message_thread_id": null,
            "telegram_bot_token_set": false,
            "whatsapp_enabled": false,
            "whatsapp_gateway_url": "",
            "whatsapp_target": "",
            "whatsapp_api_key_set": false
        })
    );
    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("officer_recipients", "lead@example.test")
        .assert_json_path("respondent_receipt_enabled", true)
        .assert_json_path("officer_notifications_enabled", true);
    app.get("/api/v1/workspace/notification-settings")
        .token(other_token)
        .await
        .assert_ok()
        .assert_json_path("officer_recipients", "other.officer@example.test")
        .assert_json_path("officer_notifications_enabled", false);

    Ok(())
}

#[laravel::test]
async fn web_notification_settings_update_flashes_props_across_tabs_and_hides_values_from_non_settings_roles(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/email").acting_as(&editor).await.assert_forbidden();
    app.post("/settings/email/notifications")
        .acting_as(&editor)
        .json(json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": false,
            "review_notifications_enabled": false,
            "officer_recipients": ""
        }))
        .await
        .assert_forbidden();

    app.post("/settings/email/notifications")
        .acting_as(&admin)
        .json(json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": true,
            "review_notifications_enabled": false,
            "officer_recipients": "Ops@Example.Test, bad email"
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.officer_recipients", |message: String| !message.is_empty());

    let saved = app
        .post("/settings/email/notifications")
        .acting_as(&admin)
        .json(json!({
            "officer_notifications_enabled": true,
            "respondent_receipt_enabled": true,
            "review_notifications_enabled": false,
            "officer_recipients": "Ops@Example.Test, lead@example.test, ops@example.test"
        }))
        .await;
    saved.assert_redirect_to("/settings/email");

    app.get("/settings/email")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .has("notification_settings")
        .equals("notification_settings.officer_notifications_enabled", true)
        .equals("notification_settings.respondent_receipt_enabled", true)
        .equals("notification_settings.review_notifications_enabled", false)
        .equals(
            "notification_settings.officer_recipients",
            "ops@example.test,lead@example.test",
        )
        .flash("toast", "Pengaturan notifikasi disimpan.");

    for tab in ["", "/audit", "/templates"] {
        let path = if tab.is_empty() {
            "/settings".to_owned()
        } else {
            format!("/settings{tab}")
        };
        app.get(&path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .has("notification_settings")
            .equals(
                "notification_settings.officer_recipients",
                "ops@example.test,lead@example.test",
            );
    }

    create_role(
        workspace_id,
        "notification_read_users",
        "Notification Read Users",
        &["users"],
    )
    .await?;
    let users_member = create_member(
        workspace_id,
        "notif.users@nuralink.test",
        "Notif Users",
        "notification_read_users",
        &[],
    )
    .await?;
    app.get("/settings/email")
        .acting_as(&users_member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .has("notification_settings")
        .equals("notification_settings.officer_notifications_enabled", false)
        .equals("notification_settings.respondent_receipt_enabled", false)
        .equals("notification_settings.review_notifications_enabled", false)
        .equals("notification_settings.officer_recipients", "");
    app.post("/settings/email/notifications")
        .acting_as(&users_member)
        .json(json!({
            "officer_notifications_enabled": false,
            "respondent_receipt_enabled": false,
            "review_notifications_enabled": false,
            "officer_recipients": ""
        }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn submission_trigger_enqueues_officer_and_respondent_emails_with_redaction(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();
    save_notification_settings(
        &app,
        DEMO_API_TOKEN,
        true,
        true,
        false,
        "officer1@example.test, Officer2@Example.Test",
    )
    .await;

    let (asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Beasiswa", "notif-beasiswa")).await;
    let receipt = submit_public_page(&app, &slug, full_answers("Budi@Example.test")).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id");
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");

    mail.assert_sent_times::<Message>(3);

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 3);
    let officers: Vec<&OutboxRow> = rows
        .iter()
        .filter(|row| row.purpose == "officer_notification")
        .collect();
    let receipts: Vec<&OutboxRow> = rows.iter().filter(|row| row.purpose == "respondent_receipt").collect();
    assert_eq!(officers.len(), 2);
    assert_eq!(receipts.len(), 1);

    let officer_recipients: Vec<&str> = officers.iter().map(|row| row.recipient.as_str()).collect();
    assert!(officer_recipients.contains(&"officer1@example.test"));
    assert!(officer_recipients.contains(&"officer2@example.test"));

    let expected_subject = format!("Notifikasi pengajuan baru: Formulir Beasiswa (#{receipt_number})");
    let expected_response_path = format!("/responses?asset={asset_id}&submission={submission_id}");
    let expected_response_html = expected_response_path.replace('&', "&amp;");
    let expected_verify_path = format!("/p/{slug}?receipt={receipt_number}");
    for row in &officers {
        assert_eq!(row.status, "sent");
        assert_eq!(row.attempts, 1);
        assert!(row.sender_user_id.is_none());
        assert!(row.sent_at.is_some());
        assert_eq!(row.subject, expected_subject);
        assert!(row.body_text.contains("Formulir Beasiswa"));
        assert!(row.body_text.contains(receipt_number));
        assert!(row.body_text.contains("Pending"));
        assert!(row.body_text.contains("Nama Lengkap: Budi Santoso"));
        assert!(row.body_text.contains("Email Responden: Budi@Example.test"));
        assert!(row.body_text.contains("NIK Rahasia: [REDACTED]"));
        assert!(row.body_text.contains("PIN Verifikasi: ••••••"));
        assert!(row.body_text.contains("Pilihan: a, b"));
        assert!(row.body_text.contains(&expected_response_path));
        assert!(row.body_text.contains("UTC"));
        assert!(!row.body_text.contains(RAW_SENSITIVE_VALUE));
        assert!(!row.body_text.contains("should be ignored"));
        assert!(row.body_html.starts_with("<div style=\"white-space:pre-wrap\">"));
        assert!(row.body_html.contains("NIK Rahasia: [REDACTED]"));
        assert!(row.body_html.contains(&expected_response_html));
        assert!(!row.body_html.contains(RAW_SENSITIVE_VALUE));
    }

    let respondent = receipts[0];
    assert_eq!(respondent.recipient, "Budi@Example.test");
    assert_eq!(respondent.status, "sent");
    assert_eq!(respondent.attempts, 1);
    assert!(respondent.sender_user_id.is_none());
    assert_eq!(
        respondent.subject,
        format!("Tanda terima pengajuan: Formulir Beasiswa (#{receipt_number})")
    );
    assert!(
        respondent
            .body_text
            .contains("Terima kasih telah mengirimkan Formulir Beasiswa")
    );
    assert!(
        respondent
            .body_text
            .contains(&format!("Nomor tanda terima: {receipt_number}"))
    );
    assert!(respondent.body_text.contains("Nama Lengkap: Budi Santoso"));
    assert!(respondent.body_text.contains("NIK Rahasia: [REDACTED]"));
    assert!(respondent.body_text.contains("PIN Verifikasi: ••••••"));
    assert!(respondent.body_text.contains("Email Responden: Budi@Example.test"));
    assert!(respondent.body_text.contains(&expected_verify_path));
    assert!(respondent.body_text.contains("UTC"));
    assert!(!respondent.body_text.contains(RAW_SENSITIVE_VALUE));
    assert!(respondent.body_html.contains(&expected_verify_path));
    assert!(!respondent.body_html.contains(RAW_SENSITIVE_VALUE));

    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("officer1@example.test") && sent.subject() == expected_subject.as_str()
    });
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("officer2@example.test") && sent.subject() == expected_subject.as_str()
    });
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("Budi@Example.test")
            && sent.subject() == format!("Tanda terima pengajuan: Formulir Beasiswa (#{receipt_number})")
    });

    Ok(())
}

#[laravel::test]
async fn submission_triggers_stay_silent_when_disabled_and_do_not_repeat_on_idempotent_replay(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();

    let (_asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Senyap", "notif-senyap")).await;
    let first_receipt = submit_public_page(&app, &slug, full_answers("budi@example.test")).await;
    assert!(outbox_rows(workspace_id).await?.is_empty());
    mail.assert_nothing_sent();

    save_notification_settings(&app, DEMO_API_TOKEN, true, false, false, "officer@example.test").await;
    let body = json!({ "answers": full_answers("budi@example.test") });

    let created = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "notification-replay-1")
        .json(body.clone())
        .await;
    created.assert_created();
    let created_receipt = created.json()["receipt"].clone();
    assert_ne!(created_receipt["submission_id"], first_receipt["submission_id"]);

    let replay = app
        .post(format!("/api/v1/public/pages/{slug}/submit"))
        .header("Idempotency-Key", "notification-replay-1")
        .json(body)
        .await;
    replay.assert_created();
    let replay_receipt = replay.json()["receipt"].clone();
    assert_eq!(created_receipt["submission_id"], replay_receipt["submission_id"]);
    assert_eq!(created_receipt["receipt_number"], replay_receipt["receipt_number"]);

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 1, "only the successful insert sends a notification");
    assert_eq!(rows[0].purpose, "officer_notification");
    assert_eq!(rows[0].recipient, "officer@example.test");
    assert_eq!(rows[0].status, "sent");
    mail.assert_sent_times::<Message>(1);

    Ok(())
}

#[laravel::test]
async fn officer_fallback_uses_active_admins_and_respondent_receipt_requires_email_answer(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();
    save_notification_settings(&app, DEMO_API_TOKEN, true, true, false, "").await;

    create_member(workspace_id, "zz.super@nuralink.test", "Zed Super", "super_admin", &[]).await?;
    let inactive_admin = create_member(
        workspace_id,
        "inactive.admin@nuralink.test",
        "Inactive Admin",
        "admin",
        &[],
    )
    .await?;
    let inactive_user_id = inactive_admin.user.id;
    db::query!(
        "UPDATE memberships
         SET is_active = false
         WHERE workspace_id = {workspace_id} AND user_id = {inactive_user_id}"
    )
    .update()
    .await?;

    let (asset_id, slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Formulir Tanpa Email",
            "slug": "notif-tanpa-email",
            "initial_draft": {
                "fields": [
                    { "id": "nama", "type": "short", "label": "Nama" },
                    { "id": "kontak", "type": "short", "label": "Nomor Kontak" }
                ]
            }
        }),
    )
    .await;
    let _ = asset_id;
    submit_public_page(&app, &slug, json!({ "nama": "Siti" })).await;

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.purpose == "officer_notification"));
    let recipients: Vec<&str> = rows.iter().map(|row| row.recipient.as_str()).collect();
    assert!(recipients.contains(&"admin@nuralink.test"));
    assert!(recipients.contains(&"zz.super@nuralink.test"));
    assert!(!recipients.contains(&"editor@nuralink.test"));
    assert!(!recipients.contains(&"inactive.admin@nuralink.test"));
    let admin_row = rows
        .iter()
        .find(|row| row.recipient == "admin@nuralink.test")
        .expect("demo admin receives fallback officer email");
    assert!(admin_row.body_text.contains("Nomor Kontak: -"));
    assert!(admin_row.body_text.contains("Nama: Siti"));
    mail.assert_sent_times::<Message>(2);

    let (_label_asset_id, label_slug) = create_published_page(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Formulir Label Email",
            "slug": "notif-label-email",
            "initial_draft": {
                "fields": [
                    { "id": "nama", "type": "short", "label": "Nama" },
                    { "id": "kontak_email", "type": "short", "label": "Alamat Email" }
                ]
            }
        }),
    )
    .await;
    submit_public_page(
        &app,
        &label_slug,
        json!({ "nama": "Siti", "kontak_email": "fallback@example.test" }),
    )
    .await;

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 5);
    let respondent_rows: Vec<&OutboxRow> = rows.iter().filter(|row| row.purpose == "respondent_receipt").collect();
    assert_eq!(respondent_rows.len(), 1);
    assert_eq!(respondent_rows[0].recipient, "fallback@example.test");
    assert_eq!(respondent_rows[0].status, "sent");
    let officer_rows = rows.iter().filter(|row| row.purpose == "officer_notification").count();
    assert_eq!(officer_rows, 4);
    mail.assert_sent_times::<Message>(5);

    Ok(())
}

#[laravel::test]
async fn review_decisions_enqueue_decision_emails_only_for_approve_and_reject(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();
    save_notification_settings(&app, DEMO_API_TOKEN, false, true, true, "").await;

    let (asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Keputusan", "notif-keputusan")).await;

    let receipt1 = submit_public_page(&app, &slug, full_answers("alice@example.test")).await;
    let receipt1_number = receipt1["receipt_number"].as_str().expect("receipt number").to_owned();
    let list = app
        .get(format!("/api/v1/assets/{asset_id}/submissions"))
        .token(DEMO_API_TOKEN)
        .await;
    list.assert_ok();
    let list_body = list.json();
    let listed = list_body["submissions"].as_array().expect("submissions array");
    assert_eq!(listed.len(), 1);
    let submission1_id = listed[0]["id"].as_str().expect("submission id").to_owned();
    assert_eq!(submission1_id, receipt1["submission_id"].as_str().expect("receipt id"));

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].purpose, "respondent_receipt");
    assert_eq!(rows[0].recipient, "alice@example.test");

    let status_url = format!("/api/v1/assets/{asset_id}/submissions/{submission1_id}/status");
    app.patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    assert_eq!(
        outbox_rows(workspace_id).await?.len(),
        1,
        "starting review sends no decision email"
    );

    app.patch(&status_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok();
    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 2);
    let approved = rows
        .iter()
        .find(|row| row.purpose == "review_decision")
        .expect("approve decision email enqueued");
    assert_eq!(approved.recipient, "alice@example.test");
    assert_eq!(approved.status, "sent");
    assert_eq!(approved.attempts, 1);
    assert!(approved.sender_user_id.is_none());
    assert_eq!(
        approved.subject,
        format!("Update pengajuan: Formulir Keputusan (#{receipt1_number})")
    );
    assert!(approved.body_text.contains("Status: Disetujui"));
    assert!(!approved.body_text.contains("Alasan:"));
    assert!(
        approved
            .body_text
            .contains(&format!("/p/{slug}?receipt={receipt1_number}"))
    );
    assert!(!approved.body_text.contains(RAW_SENSITIVE_VALUE));
    assert!(!approved.body_text.contains("admin@nura"));
    assert_eq!(
        approved.body_html,
        format!(
            "<div style=\"white-space:pre-wrap\">{}</div>",
            message_templates::html_escape(&approved.body_text)
        )
    );

    let receipt2 = submit_public_page(&app, &slug, full_answers("bob@example.test")).await;
    let receipt2_number = receipt2["receipt_number"].as_str().expect("receipt number").to_owned();
    let submission2_id = receipt2["submission_id"].as_str().expect("submission id");
    assert_eq!(outbox_rows(workspace_id).await?.len(), 3);

    let status_url2 = format!("/api/v1/assets/{asset_id}/submissions/{submission2_id}/status");
    app.patch(&status_url2)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    assert_eq!(outbox_rows(workspace_id).await?.len(), 3);

    let rejection_reason = "Berkas <b>tidak</b> lengkap & \"jelas\"";
    app.patch(&status_url2)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "action": "reject",
            "expected_revision": 2,
            "reason": rejection_reason,
        }))
        .await
        .assert_ok();
    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 4);
    let rejected = rows
        .iter()
        .filter(|row| row.purpose == "review_decision")
        .find(|row| row.recipient == "bob@example.test")
        .expect("reject decision email enqueued");
    assert_eq!(rejected.status, "sent");
    assert_eq!(
        rejected.subject,
        format!("Update pengajuan: Formulir Keputusan (#{receipt2_number})")
    );
    assert!(rejected.body_text.contains("Status: Ditolak"));
    assert!(rejected.body_text.contains(&format!("Alasan: {rejection_reason}")));
    assert!(
        rejected
            .body_text
            .contains(&format!("/p/{slug}?receipt={receipt2_number}"))
    );
    assert!(!rejected.body_text.contains(RAW_SENSITIVE_VALUE));
    assert!(
        rejected
            .body_html
            .contains("Berkas &lt;b&gt;tidak&lt;/b&gt; lengkap &amp; &quot;jelas&quot;")
    );
    assert!(!rejected.body_html.contains("<b>tidak</b>"));

    // Review enabled but the submission has no email answer: no decision email.
    let receipt3 = submit_public_page(&app, &slug, json!({ "nama": "Tanpa Email" })).await;
    let submission3_id = receipt3["submission_id"].as_str().expect("submission id");
    assert_eq!(outbox_rows(workspace_id).await?.len(), 4);
    let status_url3 = format!("/api/v1/assets/{asset_id}/submissions/{submission3_id}/status");
    app.patch(&status_url3)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.patch(&status_url3)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok();
    assert_eq!(outbox_rows(workspace_id).await?.len(), 4);

    // Review notifications disabled: approval creates no email.
    save_notification_settings(&app, DEMO_API_TOKEN, false, false, false, "").await;
    let receipt4 = submit_public_page(&app, &slug, full_answers("carol@example.test")).await;
    let submission4_id = receipt4["submission_id"].as_str().expect("submission id");
    let status_url4 = format!("/api/v1/assets/{asset_id}/submissions/{submission4_id}/status");
    app.patch(&status_url4)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "start", "expected_revision": 1 }))
        .await
        .assert_ok();
    app.patch(&status_url4)
        .token(DEMO_API_TOKEN)
        .json(json!({ "action": "approve", "expected_revision": 2 }))
        .await
        .assert_ok();
    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 4, "disabled review setting creates no decision email");
    assert_eq!(rows.iter().filter(|row| row.purpose == "review_decision").count(), 2);
    mail.assert_sent_times::<Message>(4);

    Ok(())
}

#[laravel::test]
async fn outbox_api_and_settings_props_list_automatic_notification_emails(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();
    save_notification_settings(&app, DEMO_API_TOKEN, true, true, false, "officer@example.test").await;
    let (_asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Outbox", "notif-outbox")).await;
    let receipt = submit_public_page(&app, &slug, full_answers("respondent@example.test")).await;
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");

    let response = app.get("/api/v1/workspace/email-outbox").token(DEMO_API_TOKEN).await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["total"].as_i64(), Some(2));
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 2);
    let purposes: Vec<&str> = items.iter().filter_map(|item| item["purpose"].as_str()).collect();
    assert!(purposes.contains(&"officer_notification"));
    assert!(purposes.contains(&"respondent_receipt"));
    let recipients: Vec<&str> = items.iter().filter_map(|item| item["recipient"].as_str()).collect();
    assert!(recipients.contains(&"officer@example.test"));
    assert!(recipients.contains(&"respondent@example.test"));
    for item in items {
        assert_eq!(item["status"], "sent");
        assert_eq!(item["attempts"], 1);
        assert!(item["sent_at"].is_string());
        assert!(item["created_at"].is_string());
        assert!(item.get("body_text").is_none());
        assert!(item.get("body_html").is_none());
    }
    assert!(response.text().contains(&format!("#{receipt_number}")));
    assert!(!response.text().contains(RAW_SENSITIVE_VALUE));
    mail.assert_sent_times::<Message>(2);

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.get("/settings/email")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .equals("notification_settings.officer_notifications_enabled", true)
        .equals("notification_settings.officer_recipients", "officer@example.test")
        .has_count("email_outbox", 2);

    Ok(())
}

#[laravel::test]
async fn automatic_emails_render_saved_workspace_message_templates(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let mail = mail::fake();
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await.auth_user();

    let mut document = message_templates::load(&admin).await.expect("templates load");
    for template in &mut document.templates {
        if template.id == "officer_notification" {
            template.subject = "Pengajuan baru {{receipt_number}}".to_owned();
            template.body = "Judul: {{form_title}} (#{{receipt_number}})\nPetugas, jawaban masuk {{submitted_at}} dengan status {{status}}.\n{{response_details}}\nBuka: {{response_url}}".to_owned();
        }
        if template.id == "respondent_receipt" {
            template.subject = "Bukti {{receipt_number}}".to_owned();
            template.body = "Terima kasih, {{form_title}} (#{{receipt_number}}) diterima {{submitted_at}} ({{status}}).\n{{response_details}}\nTautan: {{verify_url}}".to_owned();
        }
    }
    message_templates::save(
        &admin,
        SaveMessageTemplatesRequest {
            revision: document.revision,
            templates: document.templates,
        },
    )
    .await
    .expect("templates save");

    save_notification_settings(&app, DEMO_API_TOKEN, true, true, false, "officer@example.test").await;
    let (_asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Templat", "notif-templat")).await;
    let receipt = submit_public_page(&app, &slug, full_answers("templat@example.test")).await;
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");

    let rows = outbox_rows(workspace_id).await?;
    assert_eq!(rows.len(), 2);
    let officer = rows
        .iter()
        .find(|row| row.purpose == "officer_notification")
        .expect("officer email");
    assert_eq!(officer.recipient, "officer@example.test");
    assert_eq!(officer.subject, format!("Pengajuan baru {receipt_number}"));
    assert!(officer.body_text.starts_with(&format!(
        "Judul: Formulir Templat (#{receipt_number})\nPetugas, jawaban masuk "
    )));
    assert!(officer.body_text.contains("dengan status Pending."));
    assert!(officer.body_text.contains("NIK Rahasia: [REDACTED]"));
    assert!(officer.body_text.contains("PIN Verifikasi: ••••••"));
    assert!(officer.body_text.contains("Buka: http"));
    assert!(officer.body_text.contains("/responses?asset="));
    assert!(!officer.body_text.contains("{{"));
    assert!(!officer.body_text.contains(RAW_SENSITIVE_VALUE));

    let respondent = rows
        .iter()
        .find(|row| row.purpose == "respondent_receipt")
        .expect("respondent email");
    assert_eq!(respondent.recipient, "templat@example.test");
    assert_eq!(respondent.subject, format!("Bukti {receipt_number}"));
    assert!(
        respondent
            .body_text
            .starts_with(&format!("Terima kasih, Formulir Templat (#{receipt_number}) diterima "))
    );
    assert!(respondent.body_text.contains("(Pending)."));
    assert!(
        respondent
            .body_text
            .contains(&format!("/p/{slug}?receipt={receipt_number}"))
    );
    assert!(!respondent.body_text.contains("{{"));
    assert!(!respondent.body_text.contains(RAW_SENSITIVE_VALUE));
    mail.assert_sent_times::<Message>(2);

    Ok(())
}
