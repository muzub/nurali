mod support;

use app::jobs::SendChannelAlertJob;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::notification_channels;
use laravel::crypt;
use laravel::db;
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, create_workspace, demo_id, principal,
    seed_demo, submit_public_page,
};

const TELEGRAM_TOKEN: &str = "123456:TEST-telegram-secret-token";
const TELEGRAM_CHAT_ID: &str = "-1001234567890";
const WHATSAPP_KEY: &str = "wa-secret-key-123";
const WHATSAPP_GATEWAY: &str = "https://gateway.example.com/hooks/notify";
const WHATSAPP_TARGET: &str = "+628123456789";
const RAW_SENSITIVE_VALUE: &str = "3201010101010001";

#[derive(db::FromRow)]
struct StoredSettingsRow {
    telegram_enabled: bool,
    telegram_bot_token_enc: String,
    telegram_chat_id: String,
    telegram_message_thread_id: Option<i64>,
    whatsapp_enabled: bool,
    whatsapp_gateway_url: String,
    whatsapp_target: String,
    whatsapp_api_key_enc: String,
}

#[derive(db::FromRow)]
struct AuditMetadataRow {
    metadata: String,
}

async fn stored_settings(workspace_id: Uuid) -> laravel::Result<Option<StoredSettingsRow>> {
    db::query!(
        "SELECT telegram_enabled, telegram_bot_token_enc, telegram_chat_id, telegram_message_thread_id,
                whatsapp_enabled, whatsapp_gateway_url, whatsapp_target, whatsapp_api_key_enc
         FROM workspace_notification_settings
         WHERE workspace_id = {workspace_id}"
    )
    .select_one_as::<StoredSettingsRow>()
    .await
}

fn base_settings() -> Value {
    json!({
        "officer_notifications_enabled": false,
        "respondent_receipt_enabled": false,
        "review_notifications_enabled": false,
        "officer_recipients": ""
    })
}

fn with_fields(mut base: Value, extra: Value) -> Value {
    let base_object = base.as_object_mut().expect("settings object");
    for (key, value) in extra.as_object().expect("extra object") {
        base_object.insert(key.clone(), value.clone());
    }
    base
}

fn configured_channels() -> Value {
    json!({
        "telegram_enabled": true,
        "telegram_bot_token": TELEGRAM_TOKEN,
        "telegram_chat_id": TELEGRAM_CHAT_ID,
        "telegram_message_thread_id": 42,
        "whatsapp_enabled": true,
        "whatsapp_gateway_url": WHATSAPP_GATEWAY,
        "whatsapp_target": WHATSAPP_TARGET,
        "whatsapp_api_key": WHATSAPP_KEY
    })
}

async fn put_settings(app: &Application, token: &str, body: Value) -> Value {
    let response = app
        .put("/api/v1/workspace/notification-settings")
        .token(token)
        .json(body)
        .await;
    response.assert_ok();
    response.json()
}

async fn enable_channels(app: &Application, token: &str) -> Value {
    put_settings(app, token, with_fields(base_settings(), configured_channels())).await
}

fn notification_page_body(title: &str, slug: &str) -> Value {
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

fn full_answers(email: &str) -> Value {
    json!({
        "nama": "Budi Santoso",
        "email": email,
        "rahasia": RAW_SENSITIVE_VALUE,
        "pin": "1234",
        "catatan": "should be ignored",
        "pilihan": ["a", "b"]
    })
}

fn app_with_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

fn default_settings_json() -> Value {
    json!({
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
    })
}

#[laravel::test]
fn safe_public_https_url_rejects_private_and_unsafe_targets() {
    for valid in [
        "https://gateway.example.com/hooks/notify",
        "https://hooks.example.co.id:8443/whatsapp",
        "https://8.8.8.8/hook",
        "https://[2606:4700:4700::1111]/hook",
    ] {
        assert!(
            notification_channels::is_safe_public_https_url(valid),
            "{valid} should be accepted"
        );
    }

    let long_url = format!("https://gateway.example.com/{}", "a".repeat(1000));
    let invalid = [
        "",
        "   ",
        " http://gateway.example.com/hook",
        "http://gateway.example.com/hook",
        "ftp://gateway.example.com/hook",
        "javascript:alert(1)",
        "not a url",
        "https://user:pass@gateway.example.com/hook",
        "https://user@gateway.example.com/hook",
        "https://gateway.example.com/hook?token=1",
        "https://gateway.example.com/hook#fragment",
        "https://localhost/hook",
        "https://api.localhost/hook",
        "https://gateway.local/hook",
        "https://gateway.internal/hook",
        "https://gateway/hook",
        "https://127.0.0.1/hook",
        "https://127.10.0.1/hook",
        "https://10.0.0.5/hook",
        "https://192.168.1.10/hook",
        "https://172.16.0.1/hook",
        "https://172.31.255.254/hook",
        "https://169.254.1.1/hook",
        "https://0.0.0.0/hook",
        "https://[::1]/hook",
        "https://[::]/hook",
        "https://[fc00::1]/hook",
        "https://[fd12:3456::1]/hook",
        "https://[fe80::1]/hook",
        "https://[::ffff:127.0.0.1]/hook",
        "https://[::ffff:10.0.0.1]/hook",
        "https://gateway.example.com/hook with space",
        long_url.as_str(),
    ];
    for raw in invalid {
        assert!(
            !notification_channels::is_safe_public_https_url(raw),
            "{raw:?} should be rejected"
        );
    }
}

#[laravel::test]
fn format_channel_alert_limits_rows_truncates_values_and_escapes_html() {
    let mut lines: Vec<String> = (0..20).map(|index| format!("Label {index}: Value {index}")).collect();
    lines[0] = format!("Panjang: {}", "x".repeat(200));
    let link = "https://app.example.com/responses?asset=1&submission=2";

    let plain = notification_channels::format_channel_alert(
        "Formulir <Uji> & Coba",
        "RCPT-001",
        "2026-01-02 03:04:05 UTC",
        &lines,
        Some(link),
        false,
    );
    assert!(plain.contains("Formulir <Uji> & Coba"));
    assert!(plain.contains("RCPT-001"));
    assert!(plain.contains("2026-01-02 03:04:05 UTC"));
    assert!(plain.contains("Label 14: Value 14"));
    assert!(!plain.contains("Label 15: Value 15"));
    assert!(plain.contains(link));
    let truncated_line = plain
        .lines()
        .find(|line| line.starts_with("Panjang: "))
        .expect("truncated row");
    assert_eq!(truncated_line.chars().count(), 150);
    assert!(truncated_line.ends_with("..."));

    let html = notification_channels::format_channel_alert(
        "Formulir <Uji> & Coba",
        "RCPT-001",
        "2026-01-02 03:04:05 UTC",
        &lines,
        Some(link),
        true,
    );
    assert!(html.contains("Formulir &lt;Uji&gt; &amp; Coba"));
    assert!(html.contains("Label 14: Value 14"));
    assert!(!html.contains("Label 15: Value 15"));
    assert!(html.contains("href=\"https://app.example.com/responses?asset=1&amp;submission=2\""));
    assert!(!html.contains("<Uji>"));

    let no_link = notification_channels::format_channel_alert("Judul", "RCPT-002", "Waktu", &[], None, false);
    assert!(no_link.contains("Judul"));
    assert!(no_link.contains("RCPT-002"));
    assert!(no_link.ends_with("\n\n-"));
    assert!(!no_link.contains("Lihat detail"));
}

#[laravel::test]
async fn settings_defaults_validation_and_permissions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    app.get("/api/v1/workspace/notification-settings")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.put("/api/v1/workspace/notification-settings")
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post("/api/v1/workspace/notification-channels/test")
        .json(json!({ "channel": "telegram" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    let defaults = default_settings_json();
    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(defaults.clone());

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let editor_token = "editor-channel-settings-token";
    create_api_token(editor.user.id, workspace_id, editor_token).await?;
    app.get("/api/v1/workspace/notification-settings")
        .token(editor_token)
        .await
        .assert_forbidden();
    app.put("/api/v1/workspace/notification-settings")
        .token(editor_token)
        .json(with_fields(
            base_settings(),
            json!({ "telegram_enabled": true, "telegram_bot_token": "t", "telegram_chat_id": "1" }),
        ))
        .await
        .assert_forbidden();
    app.post("/api/v1/workspace/notification-channels/test")
        .token(editor_token)
        .json(json!({ "channel": "telegram" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/settings/email/notifications")
        .acting_as(&editor)
        .json(with_fields(
            base_settings(),
            json!({ "telegram_enabled": true, "telegram_bot_token": "t", "telegram_chat_id": "1" }),
        ))
        .await
        .assert_forbidden();
    app.post("/settings/email/channels/test")
        .acting_as(&editor)
        .json(json!({ "channel": "telegram" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/settings/email/channels/test")
        .await
        .assert_redirect_to("/login");

    // Telegram: token and chat id are required when enabling.
    let no_token = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(base_settings(), json!({ "telegram_enabled": true })))
        .await;
    no_token
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.telegram_bot_token", "telegram bot token is required");

    let no_chat = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({ "telegram_enabled": true, "telegram_bot_token": TELEGRAM_TOKEN }),
        ))
        .await;
    no_chat
        .assert_unprocessable()
        .assert_json_path("field_errors.telegram_chat_id", "telegram chat id is required");

    let invalid_thread = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({
                "telegram_enabled": true,
                "telegram_bot_token": TELEGRAM_TOKEN,
                "telegram_chat_id": TELEGRAM_CHAT_ID,
                "telegram_message_thread_id": 0
            }),
        ))
        .await;
    invalid_thread.assert_unprocessable().assert_json_path(
        "field_errors.telegram_message_thread_id",
        "message thread id must be positive",
    );

    let negative_thread = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({
                "telegram_enabled": true,
                "telegram_bot_token": TELEGRAM_TOKEN,
                "telegram_chat_id": TELEGRAM_CHAT_ID,
                "telegram_message_thread_id": -5
            }),
        ))
        .await;
    negative_thread.assert_unprocessable().assert_json_path(
        "field_errors.telegram_message_thread_id",
        "message thread id must be positive",
    );

    let bad_chat = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({
                "telegram_enabled": true,
                "telegram_bot_token": TELEGRAM_TOKEN,
                "telegram_chat_id": "123 456"
            }),
        ))
        .await;
    bad_chat
        .assert_unprocessable()
        .assert_json_path("field_errors.telegram_chat_id", "telegram chat id is invalid");

    // WhatsApp: gateway URL must be a safe public https URL and target is required.
    let unsafe_urls = [
        "http://gateway.example.com/hook",
        "https://localhost/hook",
        "https://gateway.local/hook",
        "https://gateway.internal/hook",
        "https://127.0.0.1/hook",
        "https://10.1.2.3/hook",
        "https://192.168.10.20/hook",
        "https://172.16.0.9/hook",
        "https://172.31.255.1/hook",
        "https://169.254.10.1/hook",
        "https://[::1]/hook",
        "https://[fc00::1]/hook",
        "https://[fe80::1]/hook",
        "https://user:pass@gateway.example.com/hook",
        "https://gateway.example.com/hook?debug=1",
        "https://gateway.example.com/hook#frag",
    ];
    for url in unsafe_urls {
        let response = app
            .put("/api/v1/workspace/notification-settings")
            .token(DEMO_API_TOKEN)
            .json(with_fields(
                base_settings(),
                json!({
                    "whatsapp_enabled": true,
                    "whatsapp_gateway_url": url,
                    "whatsapp_target": WHATSAPP_TARGET
                }),
            ))
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path_where("field_errors.whatsapp_gateway_url", |message: String| {
                !message.is_empty()
            });
    }

    let no_target = app
        .put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({ "whatsapp_enabled": true, "whatsapp_gateway_url": WHATSAPP_GATEWAY }),
        ))
        .await;
    no_target
        .assert_unprocessable()
        .assert_json_path("field_errors.whatsapp_target", "whatsapp target is required");

    let too_long_token = "t".repeat(501);
    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({ "telegram_bot_token": too_long_token }),
        ))
        .await
        .assert_unprocessable()
        .assert_json_path_where("field_errors.telegram_bot_token", |message: String| !message.is_empty());

    let too_long_url = format!("https://gateway.example.com/{}", "a".repeat(1000));
    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({ "whatsapp_gateway_url": too_long_url }),
        ))
        .await
        .assert_unprocessable()
        .assert_json_path_where("field_errors.whatsapp_gateway_url", |message: String| {
            !message.is_empty()
        });

    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(defaults);

    Ok(())
}

#[laravel::test]
async fn settings_encrypt_secrets_preserve_on_blank_and_disable_and_isolate_workspaces(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let saved = enable_channels(&app, DEMO_API_TOKEN).await;
    assert_eq!(saved["telegram_enabled"], json!(true));
    assert_eq!(saved["telegram_chat_id"], json!(TELEGRAM_CHAT_ID));
    assert_eq!(saved["telegram_message_thread_id"], json!(42));
    assert_eq!(saved["telegram_bot_token_set"], json!(true));
    assert_eq!(saved["whatsapp_enabled"], json!(true));
    assert_eq!(saved["whatsapp_gateway_url"], json!(WHATSAPP_GATEWAY));
    assert_eq!(saved["whatsapp_target"], json!(WHATSAPP_TARGET));
    assert_eq!(saved["whatsapp_api_key_set"], json!(true));
    assert!(saved.get("telegram_bot_token").is_none());
    assert!(saved.get("whatsapp_api_key").is_none());

    let stored = stored_settings(workspace_id).await?.expect("settings row exists");
    assert!(stored.telegram_enabled);
    assert_eq!(stored.telegram_chat_id, TELEGRAM_CHAT_ID);
    assert_eq!(stored.telegram_message_thread_id, Some(42));
    assert_ne!(stored.telegram_bot_token_enc, TELEGRAM_TOKEN);
    assert!(!stored.telegram_bot_token_enc.is_empty());
    assert_eq!(crypt::decrypt_string(&stored.telegram_bot_token_enc)?, TELEGRAM_TOKEN);
    assert!(stored.whatsapp_enabled);
    assert_eq!(stored.whatsapp_gateway_url, WHATSAPP_GATEWAY);
    assert_eq!(stored.whatsapp_target, WHATSAPP_TARGET);
    assert_ne!(stored.whatsapp_api_key_enc, WHATSAPP_KEY);
    assert!(!stored.whatsapp_api_key_enc.is_empty());
    assert_eq!(crypt::decrypt_string(&stored.whatsapp_api_key_enc)?, WHATSAPP_KEY);

    let response_text = serde_json::to_string(&saved).expect("saved settings JSON");
    for secret in [
        TELEGRAM_TOKEN,
        WHATSAPP_KEY,
        stored.telegram_bot_token_enc.as_str(),
        stored.whatsapp_api_key_enc.as_str(),
    ] {
        assert!(
            !response_text.contains(secret),
            "settings response must not expose secrets"
        );
    }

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
    let metadata: Value = serde_json::from_str(&audit_row.metadata).expect("audit metadata JSON");
    assert_eq!(metadata["telegram_enabled"], json!(true));
    assert_eq!(metadata["whatsapp_enabled"], json!(true));
    assert_eq!(metadata["recipient_count"], json!(0));
    for sensitive in [
        TELEGRAM_TOKEN,
        WHATSAPP_KEY,
        TELEGRAM_CHAT_ID,
        WHATSAPP_GATEWAY,
        WHATSAPP_TARGET,
        stored.telegram_bot_token_enc.as_str(),
        stored.whatsapp_api_key_enc.as_str(),
    ] {
        assert!(
            !audit_row.metadata.contains(sensitive),
            "audit metadata must not expose {sensitive}"
        );
    }

    // Blank secrets retain existing ciphertext; omitting the thread id clears it.
    let preserved = put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "telegram_bot_token": "   ",
                "whatsapp_api_key": ""
            }),
        ),
    )
    .await;
    assert_eq!(preserved["telegram_enabled"], json!(true));
    assert_eq!(preserved["telegram_bot_token_set"], json!(true));
    assert_eq!(preserved["telegram_message_thread_id"], Value::Null);
    assert_eq!(preserved["whatsapp_enabled"], json!(true));
    assert_eq!(preserved["whatsapp_api_key_set"], json!(true));
    let stored_after_blank = stored_settings(workspace_id).await?.expect("settings row exists");
    assert_eq!(stored_after_blank.telegram_bot_token_enc, stored.telegram_bot_token_enc);
    assert_eq!(stored_after_blank.whatsapp_api_key_enc, stored.whatsapp_api_key_enc);
    assert_eq!(stored_after_blank.telegram_message_thread_id, None);
    assert_eq!(stored_after_blank.telegram_chat_id, TELEGRAM_CHAT_ID);
    assert_eq!(stored_after_blank.whatsapp_gateway_url, WHATSAPP_GATEWAY);
    assert_eq!(stored_after_blank.whatsapp_target, WHATSAPP_TARGET);

    // Disabling retains stored secrets and channel configuration.
    let disabled = put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "telegram_enabled": false,
                "whatsapp_enabled": false,
                "telegram_bot_token": "",
                "whatsapp_api_key": " "
            }),
        ),
    )
    .await;
    assert_eq!(disabled["telegram_enabled"], json!(false));
    assert_eq!(disabled["whatsapp_enabled"], json!(false));
    assert_eq!(disabled["telegram_bot_token_set"], json!(true));
    assert_eq!(disabled["whatsapp_api_key_set"], json!(true));
    assert_eq!(disabled["telegram_chat_id"], json!(TELEGRAM_CHAT_ID));
    assert_eq!(disabled["whatsapp_gateway_url"], json!(WHATSAPP_GATEWAY));
    assert_eq!(disabled["whatsapp_target"], json!(WHATSAPP_TARGET));
    let stored_after_disable = stored_settings(workspace_id).await?.expect("settings row exists");
    assert_eq!(
        stored_after_disable.telegram_bot_token_enc,
        stored.telegram_bot_token_enc
    );
    assert_eq!(stored_after_disable.whatsapp_api_key_enc, stored.whatsapp_api_key_enc);
    assert_eq!(stored_after_disable.telegram_chat_id, TELEGRAM_CHAT_ID);
    assert_eq!(stored_after_disable.whatsapp_gateway_url, WHATSAPP_GATEWAY);
    assert_eq!(stored_after_disable.whatsapp_target, WHATSAPP_TARGET);

    // Disabled channels allow partial saves, including an insecure URL and a new token.
    let partial = put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "telegram_bot_token": "  new-telegram-token  ",
                "telegram_chat_id": "  @mychannel  ",
                "whatsapp_gateway_url": "http://insecure.example.com/hook"
            }),
        ),
    )
    .await;
    assert_eq!(partial["telegram_enabled"], json!(false));
    assert_eq!(partial["telegram_chat_id"], json!("@mychannel"));
    assert_eq!(
        partial["whatsapp_gateway_url"],
        json!("http://insecure.example.com/hook")
    );
    assert_eq!(partial["telegram_bot_token_set"], json!(true));
    assert_eq!(partial["whatsapp_api_key_set"], json!(true));
    let stored_after_partial = stored_settings(workspace_id).await?.expect("settings row exists");
    assert_eq!(
        crypt::decrypt_string(&stored_after_partial.telegram_bot_token_enc)?,
        "new-telegram-token"
    );
    assert_ne!(
        stored_after_partial.telegram_bot_token_enc,
        stored.telegram_bot_token_enc
    );

    // Workspace isolation.
    let other_workspace = create_workspace("Other Channel Workspace", "other-channel-settings").await?;
    create_role(
        other_workspace,
        "other_channel_settings",
        "Other Channel Settings",
        &["settings"],
    )
    .await?;
    let other_member = create_member(
        other_workspace,
        "other.channel@example.test",
        "Other Channel",
        "other_channel_settings",
        &[],
    )
    .await?;
    let other_token = "other-channel-settings-token";
    create_api_token(other_member.user.id, other_workspace, other_token).await?;
    app.get("/api/v1/workspace/notification-settings")
        .token(other_token)
        .await
        .assert_ok()
        .assert_json(default_settings_json());
    let other_saved = put_settings(
        &app,
        other_token,
        with_fields(
            base_settings(),
            json!({
                "telegram_enabled": true,
                "telegram_bot_token": "other-token",
                "telegram_chat_id": "-100999",
                "whatsapp_enabled": true,
                "whatsapp_gateway_url": "https://other.example.com/hook",
                "whatsapp_target": "+620000"
            }),
        ),
    )
    .await;
    assert_eq!(other_saved["telegram_chat_id"], json!("-100999"));
    assert_eq!(other_saved["whatsapp_target"], json!("+620000"));
    assert_eq!(other_saved["whatsapp_api_key_set"], json!(false));

    app.get("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("telegram_chat_id", "@mychannel")
        .assert_json_path("whatsapp_gateway_url", "http://insecure.example.com/hook");
    app.get("/api/v1/workspace/notification-settings")
        .token(other_token)
        .await
        .assert_ok()
        .assert_json_path("telegram_chat_id", "-100999")
        .assert_json_path("whatsapp_gateway_url", "https://other.example.com/hook");

    Ok(())
}

#[laravel::test]
async fn corrupted_stored_token_is_treated_as_unconfigured(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    enable_channels(&app, DEMO_API_TOKEN).await;

    db::query!(
        "UPDATE workspace_notification_settings
         SET telegram_bot_token_enc = 'not-a-valid-ciphertext'
         WHERE workspace_id = {workspace_id}"
    )
    .update()
    .await?;

    app.put("/api/v1/workspace/notification-settings")
        .token(DEMO_API_TOKEN)
        .json(with_fields(
            base_settings(),
            json!({
                "telegram_enabled": true,
                "telegram_chat_id": TELEGRAM_CHAT_ID
            }),
        ))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.telegram_bot_token", "telegram bot token is required");

    let http = client::fake();
    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "telegram" }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.telegram", "channel is not configured");
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn web_settings_update_supports_channels_and_flashes_toast(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let invalid = app
        .post("/settings/email/notifications")
        .acting_as(&admin)
        .json(with_fields(
            base_settings(),
            json!({
                "whatsapp_enabled": true,
                "whatsapp_gateway_url": "http://gateway.example.com/hook",
                "whatsapp_target": WHATSAPP_TARGET
            }),
        ))
        .await;
    invalid
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.whatsapp_gateway_url", |message: String| {
            !message.is_empty()
        });

    let saved = app
        .post("/settings/email/notifications")
        .acting_as(&admin)
        .json(with_fields(base_settings(), configured_channels()))
        .await;
    saved.assert_redirect_to("/settings/email");

    let page = app
        .get("/settings/email")
        .acting_as(&admin)
        .with_cookies_from(&saved)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "email")
        .has("notification_settings")
        .equals("notification_settings.telegram_enabled", true)
        .equals("notification_settings.telegram_chat_id", TELEGRAM_CHAT_ID)
        .equals("notification_settings.telegram_message_thread_id", 42)
        .equals("notification_settings.telegram_bot_token_set", true)
        .equals("notification_settings.whatsapp_enabled", true)
        .equals("notification_settings.whatsapp_gateway_url", WHATSAPP_GATEWAY)
        .equals("notification_settings.whatsapp_target", WHATSAPP_TARGET)
        .equals("notification_settings.whatsapp_api_key_set", true)
        .flash("toast", "Pengaturan notifikasi disimpan.");
    let text = page.text();
    assert!(!text.contains(TELEGRAM_TOKEN));
    assert!(!text.contains(WHATSAPP_KEY));

    Ok(())
}

#[laravel::test]
async fn channel_test_api_sends_expected_telegram_and_whatsapp_requests(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    enable_channels(&app, DEMO_API_TOKEN).await;
    let http = client::fake();

    let telegram = app
        .post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "telegram" }))
        .await;
    telegram
        .assert_ok()
        .assert_json(json!({ "success": true, "message": "Pesan tes Telegram terkirim." }));
    http.assert_sent_count(1);
    let sent = http.sent();
    let request = &sent[0];
    assert_eq!(request.method().as_str(), "POST");
    assert_eq!(
        request.url(),
        format!("https://api.telegram.org/bot{TELEGRAM_TOKEN}/sendMessage")
    );
    assert!(
        request
            .header("content-type")
            .is_some_and(|value| value.starts_with("application/json"))
    );
    let data = request.data();
    assert_eq!(data["chat_id"], json!(TELEGRAM_CHAT_ID));
    assert_eq!(data["parse_mode"], json!("HTML"));
    assert_eq!(data["disable_web_page_preview"], json!(true));
    assert_eq!(data["message_thread_id"], json!(42));
    let telegram_text = data["text"].as_str().expect("telegram test text");
    assert!(telegram_text.contains("Tes notifikasi Telegram dari Nuralink (PSB FEB UI)."));

    let whatsapp = app
        .post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "whatsapp" }))
        .await;
    whatsapp
        .assert_ok()
        .assert_json(json!({ "success": true, "message": "Pesan tes WhatsApp terkirim." }));
    http.assert_sent_count(2);
    let sent = http.sent();
    let request = &sent[1];
    assert_eq!(request.method().as_str(), "POST");
    assert_eq!(request.url(), WHATSAPP_GATEWAY);
    assert_eq!(
        request.header("authorization"),
        Some(format!("Bearer {WHATSAPP_KEY}").as_str())
    );
    assert_eq!(request.header("x-api-key"), Some(WHATSAPP_KEY));
    assert!(
        request
            .header("content-type")
            .is_some_and(|value| value.starts_with("application/json"))
    );
    let data = request.data();
    assert_eq!(data["target"], json!(WHATSAPP_TARGET));
    assert_eq!(data["phone"], json!(WHATSAPP_TARGET));
    let whatsapp_text = data["message"].as_str().expect("whatsapp test text");
    assert_eq!(data["text"], json!(whatsapp_text));
    assert!(whatsapp_text.contains("Tes notifikasi WhatsApp dari Nuralink (PSB FEB UI)."));

    // Test buttons work while the channel is disabled, as long as it is configured.
    put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({ "telegram_enabled": false, "whatsapp_enabled": false }),
        ),
    )
    .await;
    drop(http);
    let http = client::fake();
    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "telegram" }))
        .await
        .assert_ok();
    http.assert_sent_count(1);
    let sent = http.sent();
    let data = sent[0].data();
    assert!(
        data.get("message_thread_id").is_none(),
        "cleared thread id must not be sent"
    );

    Ok(())
}

#[laravel::test]
async fn channel_test_accepts_whatsapp_without_api_key(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let saved = put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "whatsapp_enabled": true,
                "whatsapp_gateway_url": WHATSAPP_GATEWAY,
                "whatsapp_target": WHATSAPP_TARGET
            }),
        ),
    )
    .await;
    assert_eq!(saved["whatsapp_api_key_set"], json!(false));

    let http = client::fake();
    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "whatsapp" }))
        .await
        .assert_ok()
        .assert_json(json!({ "success": true, "message": "Pesan tes WhatsApp terkirim." }));
    http.assert_sent_count(1);
    let sent = http.sent();
    let request = &sent[0];
    assert!(request.header("authorization").is_none());
    assert!(request.header("x-api-key").is_none());
    assert_eq!(request.data()["target"], json!(WHATSAPP_TARGET));

    Ok(())
}

#[laravel::test]
async fn channel_test_api_validates_channel_and_unconfigured_state(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let http = client::fake();

    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "sms" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.channel", "unknown channel");

    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": " Telegram " }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.telegram", "channel is not configured");

    app.post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "whatsapp" }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.whatsapp", "channel is not configured");

    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test]
async fn channel_test_delivery_failures_return_502_without_leaking_secrets(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    enable_channels(&app, DEMO_API_TOKEN).await;
    let long_body = format!("{} {}", "x".repeat(700), TELEGRAM_TOKEN);
    let http = client::fake()
        .with(
            "api.telegram.org/*",
            client::response()
                .status(500)
                .body(format!("echo {TELEGRAM_TOKEN} {long_body}")),
        )
        .with(
            "gateway.example.com/*",
            client::response()
                .status(503)
                .body(format!("gateway rejected key {WHATSAPP_KEY}")),
        );

    let telegram = app
        .post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "telegram" }))
        .await;
    telegram
        .assert_status(502)
        .assert_json_path("code", "CHANNEL_DELIVERY_FAILED");
    let body = telegram.json();
    let message = body["message"].as_str().expect("failure message");
    assert!(message.starts_with("Telegram delivery failed (status 500): "));
    assert!(message.contains("[REDACTED]"));
    assert!(!message.contains(TELEGRAM_TOKEN));
    assert!(message.chars().count() <= "Telegram delivery failed (status 500): ".len() + 512);
    assert!(message.matches('x').count() <= 512);
    assert!(!telegram.text().contains(TELEGRAM_TOKEN));

    let whatsapp = app
        .post("/api/v1/workspace/notification-channels/test")
        .token(DEMO_API_TOKEN)
        .json(json!({ "channel": "whatsapp" }))
        .await;
    whatsapp
        .assert_status(502)
        .assert_json_path("code", "CHANNEL_DELIVERY_FAILED");
    let body = whatsapp.json();
    let message = body["message"].as_str().expect("failure message");
    assert_eq!(
        message,
        "WhatsApp delivery failed (status 503): gateway rejected key [REDACTED]"
    );
    assert!(!whatsapp.text().contains(WHATSAPP_KEY));

    http.assert_sent_count(2);
    Ok(())
}

#[laravel::test]
async fn web_channel_test_flashes_success_and_maps_failures(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    enable_channels(&app, DEMO_API_TOKEN).await;

    let http = client::fake();
    let response = app
        .post("/settings/email/channels/test")
        .acting_as(&admin)
        .json(json!({ "channel": "telegram" }))
        .await;
    response.assert_redirect_to("/settings/email");
    http.assert_sent_count(1);

    let page = app
        .get("/settings/email")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .flash("toast", "Pesan tes Telegram terkirim.");

    let response = app
        .post("/settings/email/channels/test")
        .acting_as(&admin)
        .json(json!({ "channel": "whatsapp" }))
        .await;
    response.assert_redirect_to("/settings/email");
    let page = app
        .get("/settings/email")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .await;
    page.assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .flash("toast", "Pesan tes WhatsApp terkirim.");

    drop(http);
    let http = client::fake().with(
        "api.telegram.org/*",
        client::response()
            .status(500)
            .body(format!("upstream exploded {}", TELEGRAM_TOKEN)),
    );
    let failed = app
        .post("/settings/email/channels/test")
        .acting_as(&admin)
        .json(json!({ "channel": "telegram" }))
        .await;
    failed
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.general", |message: String| {
            message.starts_with("Telegram delivery failed (status 500):")
        });
    assert!(!failed.text().contains(TELEGRAM_TOKEN));

    app.post("/settings/email/channels/test")
        .acting_as(&admin)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    app.post("/settings/email/channels/test")
        .acting_as(&admin)
        .json(json!({ "channel": "unknown" }))
        .await
        .assert_unprocessable()
        .assert_json_path("field_errors.channel", "unknown channel");

    http.assert_sent_count(1);
    Ok(())
}

#[laravel::test]
async fn submission_alerts_send_to_enabled_channels_with_redaction_and_email_unaffected(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();
    let http = client::fake();
    put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "officer_notifications_enabled": true,
                "officer_recipients": "officer@example.test",
                "telegram_enabled": true,
                "telegram_bot_token": TELEGRAM_TOKEN,
                "telegram_chat_id": TELEGRAM_CHAT_ID,
                "telegram_message_thread_id": 42,
                "whatsapp_enabled": true,
                "whatsapp_gateway_url": WHATSAPP_GATEWAY,
                "whatsapp_target": WHATSAPP_TARGET,
                "whatsapp_api_key": WHATSAPP_KEY
            }),
        ),
    )
    .await;

    let (asset_id, slug) = create_published_page(
        &app,
        notification_page_body("Formulir Kanal & Uji", "notif-channel-alert"),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, full_answers("Budi@Example.test")).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id");
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");

    http.assert_sent_count(2);
    let sent = http.sent();

    let telegram_request = sent
        .iter()
        .find(|request| request.url().contains("api.telegram.org"))
        .expect("telegram request sent");
    assert_eq!(telegram_request.method().as_str(), "POST");
    assert_eq!(
        telegram_request.url(),
        format!("https://api.telegram.org/bot{TELEGRAM_TOKEN}/sendMessage")
    );
    let telegram_data = telegram_request.data();
    assert_eq!(telegram_data["chat_id"], json!(TELEGRAM_CHAT_ID));
    assert_eq!(telegram_data["parse_mode"], json!("HTML"));
    assert_eq!(telegram_data["disable_web_page_preview"], json!(true));
    assert_eq!(telegram_data["message_thread_id"], json!(42));
    let telegram_text = telegram_data["text"].as_str().expect("telegram alert text");
    assert!(telegram_text.contains("Formulir Kanal &amp; Uji"));
    assert!(telegram_text.contains(receipt_number));
    assert!(telegram_text.contains("Waktu:"));
    assert!(telegram_text.contains("UTC"));
    assert!(telegram_text.contains("Nama Lengkap: Budi Santoso"));
    assert!(telegram_text.contains("Email Responden: Budi@Example.test"));
    assert!(telegram_text.contains("NIK Rahasia: [REDACTED]"));
    assert!(telegram_text.contains("PIN Verifikasi: ••••••"));
    assert!(telegram_text.contains("Pilihan: a, b"));
    assert!(telegram_text.contains(&format!("/responses?asset={asset_id}&amp;submission={submission_id}")));
    assert!(!telegram_text.contains(RAW_SENSITIVE_VALUE));
    assert!(!telegram_text.contains("should be ignored"));
    assert!(!telegram_text.contains("<b>Formulir Kanal & Uji</b>"));

    let whatsapp_request = sent
        .iter()
        .find(|request| request.url() == WHATSAPP_GATEWAY)
        .expect("whatsapp request sent");
    assert_eq!(whatsapp_request.method().as_str(), "POST");
    assert_eq!(
        whatsapp_request.header("authorization"),
        Some(format!("Bearer {WHATSAPP_KEY}").as_str())
    );
    assert_eq!(whatsapp_request.header("x-api-key"), Some(WHATSAPP_KEY));
    let whatsapp_data = whatsapp_request.data();
    assert_eq!(whatsapp_data["target"], json!(WHATSAPP_TARGET));
    assert_eq!(whatsapp_data["phone"], json!(WHATSAPP_TARGET));
    let whatsapp_text = whatsapp_data["message"].as_str().expect("whatsapp alert text");
    assert_eq!(whatsapp_data["text"], json!(whatsapp_text));
    assert!(whatsapp_text.contains("Formulir Kanal & Uji"));
    assert!(!whatsapp_text.contains("Formulir Kanal &amp; Uji"));
    assert!(whatsapp_text.contains(receipt_number));
    assert!(whatsapp_text.contains("Nama Lengkap: Budi Santoso"));
    assert!(whatsapp_text.contains("NIK Rahasia: [REDACTED]"));
    assert!(whatsapp_text.contains("PIN Verifikasi: ••••••"));
    assert!(whatsapp_text.contains(&format!("/responses?asset={asset_id}&submission={submission_id}")));
    assert!(!whatsapp_text.contains(RAW_SENSITIVE_VALUE));
    assert!(!whatsapp_text.contains("should be ignored"));

    mail.assert_sent_times::<Message>(1);
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("officer@example.test")
            && sent.subject() == format!("Notifikasi pengajuan baru: Formulir Kanal & Uji (#{receipt_number})")
    });

    Ok(())
}

#[laravel::test]
async fn submission_alerts_are_not_sent_when_channels_are_disabled(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();
    let http = client::fake();

    // No row yet: nothing is configured.
    let (_asset_id, slug) =
        create_published_page(&app, notification_page_body("Formulir Senyap", "notif-channel-off")).await;
    submit_public_page(&app, &slug, full_answers("budi@example.test")).await;
    http.assert_nothing_sent();

    // Channels configured but disabled preserve credentials yet stay silent.
    enable_channels(&app, DEMO_API_TOKEN).await;
    put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({ "telegram_enabled": false, "whatsapp_enabled": false }),
        ),
    )
    .await;
    submit_public_page(&app, &slug, full_answers("budi@example.test")).await;
    http.assert_nothing_sent();
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn submission_succeeds_when_one_channel_fails_and_other_delivers(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let mail = mail::fake();
    let http = client::fake()
        .with(
            "api.telegram.org/*",
            client::response().status(500).body("telegram is down"),
        )
        .with("gateway.example.com/*", 200);
    put_settings(
        &app,
        DEMO_API_TOKEN,
        with_fields(
            base_settings(),
            json!({
                "officer_notifications_enabled": true,
                "officer_recipients": "officer@example.test",
                "telegram_enabled": true,
                "telegram_bot_token": TELEGRAM_TOKEN,
                "telegram_chat_id": TELEGRAM_CHAT_ID,
                "whatsapp_enabled": true,
                "whatsapp_gateway_url": WHATSAPP_GATEWAY,
                "whatsapp_target": WHATSAPP_TARGET,
                "whatsapp_api_key": WHATSAPP_KEY
            }),
        ),
    )
    .await;

    let (_asset_id, slug) = create_published_page(
        &app,
        notification_page_body("Formulir Gagal Sebagian", "notif-channel-partial-fail"),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, full_answers("budi@example.test")).await;
    assert!(
        receipt["receipt_number"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );

    http.assert_sent_count(2);
    let sent = http.sent();
    assert_eq!(
        sent.iter()
            .filter(|request| request.url().contains("api.telegram.org"))
            .count(),
        1,
        "failed channel must not retry or spam"
    );
    assert!(sent.iter().any(|request| request.url() == WHATSAPP_GATEWAY));
    mail.assert_sent_times::<Message>(1);

    Ok(())
}

#[laravel::test(app = app_with_database_queue)]
async fn submission_enqueues_channel_alert_jobs_on_database_queue(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let http = client::fake();
    enable_channels(&app, DEMO_API_TOKEN).await;

    let (_asset_id, slug) = create_published_page(
        &app,
        notification_page_body("Formulir Antrean Kanal", "notif-channel-queue"),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, full_answers("budi@example.test")).await;
    let receipt_number = receipt["receipt_number"].as_str().expect("receipt number");

    http.assert_nothing_sent();
    let rows: Vec<String> = db::query!("SELECT payload FROM jobs ORDER BY id ASC")
        .select_as::<String>()
        .await?;
    assert_eq!(rows.len(), 2, "one queued job per enabled channel");
    let telegram_payload = rows
        .iter()
        .find(|payload| payload.contains("\"telegram\""))
        .expect("telegram job payload");
    let whatsapp_payload = rows
        .iter()
        .find(|payload| payload.contains("\"whatsapp\""))
        .expect("whatsapp job payload");
    for payload in [telegram_payload, whatsapp_payload] {
        assert!(payload.contains("SendChannelAlertJob"));
        assert!(payload.contains(&workspace_id.to_string()));
        assert!(payload.contains(receipt_number));
        assert!(payload.contains("Formulir Antrean Kanal"));
    }

    app.job(SendChannelAlertJob {
        workspace_id,
        channel: "telegram".to_owned(),
        text: notification_channels::format_channel_alert(
            "Formulir Antrean Kanal",
            receipt_number,
            "2026-01-01 00:00:00 UTC",
            &["Nama: Budi".to_owned()],
            None,
            true,
        ),
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(1);
    let sent = http.sent();
    assert!(sent[0].url().contains("api.telegram.org"));

    Ok(())
}
