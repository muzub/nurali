mod support;

use app::auth::Principal;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::operations;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::json;
use support::{create_api_token, create_member, demo_id, principal, seed_demo};

const SUPER_TOKEN: &str = "super-admin-operations-token";

async fn create_super_admin(workspace_id: Uuid) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, "ops.super@nuralink.test", "Ops Super", "super_admin", &[]).await?;
    create_api_token(member.user.id, workspace_id, SUPER_TOKEN).await?;
    Ok(member)
}

async fn insert_outbox_row(workspace_id: Uuid, sender_user_id: Uuid, status: &str) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let purpose = "system";
    let recipient = "ops@nuralink.test";
    let subject = "Ops";
    let body_html = "<p>Ops</p>";
    let body_text = "Ops";
    db::query!(
        "INSERT INTO email_outbox
         (id, workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
          status, attempts, created_at, updated_at)
         VALUES ({id}, {workspace_id}, {sender_user_id}, {purpose}, {recipient}, {subject},
                 {body_html}, {body_text}, {status}, 0, clock_timestamp(), clock_timestamp())"
    )
    .insert()
    .await?;
    Ok(id)
}

#[derive(db::FromRow)]
struct MaintenanceAuditRow {
    action: String,
    target_type: String,
    target_id: String,
    metadata: String,
}

async fn maintenance_audits() -> laravel::Result<Vec<MaintenanceAuditRow>> {
    db::query!(
        "SELECT action, target_type, target_id, metadata::text AS metadata
         FROM audit_events
         WHERE action IN ('maintenance_entered', 'maintenance_exited')
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<MaintenanceAuditRow>()
    .await
}

#[laravel::test]
async fn public_probes_metrics_and_health_checks_report_healthy_stack(app: Application) -> laravel::Result<()> {
    let livez = app.get("/livez").await;
    livez.assert_ok().assert_header_contains("content-type", "text/plain");
    assert_eq!(livez.text(), "ok\n");

    let up = app.get("/up").await;
    up.assert_ok();
    assert_eq!(up.text(), "OK");

    for path in ["/readyz", "/healthz"] {
        let response = app.get(path).await;
        response
            .assert_ok()
            .assert_header_contains("content-type", "text/plain");
        assert_eq!(response.text(), "ready\n", "{path}");
    }

    let health = app.get("/api/v1/health").await;
    health
        .assert_ok()
        .assert_json_path("status", "healthy")
        .assert_json_path("version", laravel::VERSION)
        .assert_json_path("checks.database", "ok")
        .assert_json_path("checks.storage", "ok")
        .assert_json_path_where("uptime_seconds", |value: i64| value >= 0);
    assert!(health.json()["timestamp"].is_string());

    let metrics = app.get("/metrics").await;
    metrics.assert_ok().assert_header_contains("content-type", "text/plain");
    let text = metrics.text();
    assert!(text.contains("# HELP nuralink_build_info"));
    assert!(text.contains(&format!("nuralink_build_info{{laravel=\"{}\"}} 1", laravel::VERSION)));
    assert!(text.contains("nuralink_uptime_seconds "));
    assert!(text.contains("nuralink_maintenance_active 0"));
    assert!(text.contains("nuralink_email_outbox{status=\"pending\"} 0"));
    assert!(text.contains("nuralink_email_outbox{status=\"failed\"} 0"));
    assert!(text.contains("nuralink_jobs_pending 0"));

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json(json!({
            "blocked": false,
            "status": "off",
            "message": null,
        }));

    Ok(())
}

#[laravel::test]
fn metrics_authorization_requires_matching_bearer_token_when_configured_or_in_production() {
    assert!(operations::metrics_authorized(None, None, false));
    assert!(operations::metrics_authorized(Some("   "), None, false));
    assert!(!operations::metrics_authorized(None, None, true));
    assert!(!operations::metrics_authorized(Some(""), Some("Bearer anything"), true));
    assert!(operations::metrics_authorized(
        Some("metrics-secret"),
        Some("Bearer metrics-secret"),
        true
    ));
    assert!(operations::metrics_authorized(
        Some("metrics-secret"),
        Some("bearer metrics-secret"),
        false
    ));
    assert!(!operations::metrics_authorized(
        Some("metrics-secret"),
        Some("Bearer wrong"),
        true
    ));
    assert!(!operations::metrics_authorized(
        Some("metrics-secret"),
        Some("Basic metrics-secret"),
        true
    ));
    assert!(!operations::metrics_authorized(Some("metrics-secret"), None, true));
    assert!(!operations::metrics_authorized(
        Some("metrics-secret"),
        Some("Bearer metrics-secret-extra"),
        true
    ));
    assert!(!operations::metrics_authorized(Some("metrics-secret"), None, false));
}

#[laravel::test]
async fn maintenance_api_enforces_permissions_validation_and_bearer_auth(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let _super_admin = create_super_admin(workspace_id).await?;
    let editor_token = "editor-operations-token";
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, editor_token).await?;

    app.get("/api/v1/maintenance").await.assert_unauthorized();
    app.get("/api/v1/system-health").await.assert_unauthorized();
    app.post("/api/v1/maintenance/enter")
        .json(json!({ "scope": "workspace", "acknowledge_write_pause": true }))
        .await
        .assert_unauthorized();
    app.post("/api/v1/maintenance/exit")
        .json(json!({ "scope": "workspace" }))
        .await
        .assert_unauthorized();

    app.get("/api/v1/maintenance")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/system-health")
        .token(editor_token)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/maintenance/enter")
        .token(editor_token)
        .json(json!({ "scope": "workspace", "acknowledge_write_pause": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "server", "acknowledge_write_pause": true }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "workspace" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.acknowledge_write_pause", |message: String| {
            !message.is_empty()
        });

    let long_message = "x".repeat(241);
    let invalid_messages = ["<b>Down</b>".to_owned(), long_message, "line one\nline two".to_owned()];
    for message in invalid_messages {
        app.post("/api/v1/maintenance/enter")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "scope": "workspace",
                "message": message,
                "acknowledge_write_pause": true,
            }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_ERROR")
            .assert_json_path_where("field_errors.message", |error: String| !error.is_empty());
    }

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "global", "acknowledge_write_pause": true }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.scope", |message: String| !message.is_empty());

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.post("/api/v1/maintenance/pause")
        .token(SUPER_TOKEN)
        .json(json!({ "scope": "workspace" }))
        .await
        .assert_not_found();

    let snapshot = app.get("/api/v1/maintenance").token(DEMO_API_TOKEN).await;
    snapshot
        .assert_ok()
        .assert_json_path("workspace.status", "off")
        .assert_json_path("workspace.revision", 0)
        .assert_json_path("server.status", "off")
        .assert_json_path("server.revision", 0)
        .assert_json_path("can_manage_workspace", true)
        .assert_json_path("can_manage_server", false);

    let super_snapshot = app.get("/api/v1/maintenance").token(SUPER_TOKEN).await;
    super_snapshot
        .assert_ok()
        .assert_json_path("can_manage_workspace", true)
        .assert_json_path("can_manage_server", true);

    let entered = app
        .post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "scope": "workspace",
            "message": "   ",
            "acknowledge_write_pause": true,
        }))
        .await;
    entered
        .assert_ok()
        .assert_json_path("scope", "workspace")
        .assert_json_path("status", "active")
        .assert_json_path("active", true)
        .assert_json_path("message", operations::DEFAULT_MAINTENANCE_MESSAGE)
        .assert_json_path("revision", 1)
        .assert_json_path_where("updated_at", |value: String| !value.is_empty());
    assert_eq!(entered.json()["updated_by"], json!(DEMO_ADMIN_ID));

    let exited = app
        .post("/api/v1/maintenance/exit")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 1 }))
        .await;
    exited
        .assert_ok()
        .assert_json_path("scope", "workspace")
        .assert_json_path("status", "off")
        .assert_json_path("active", false)
        .assert_json_path("message", "")
        .assert_json_path("revision", 2);
    assert_eq!(exited.json()["updated_by"], json!(DEMO_ADMIN_ID));

    app.post("/api/v1/maintenance/exit")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 2 }))
        .await
        .assert_ok()
        .assert_json_path("status", "off")
        .assert_json_path("revision", 2);

    app.post("/api/v1/maintenance/exit")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 1 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "MAINTENANCE_CONFLICT")
        .assert_json_path("message", "Maintenance changed. Refresh before trying again.");

    let health = app.get("/api/v1/system-health").token(DEMO_API_TOKEN).await;
    health
        .assert_ok()
        .assert_json_path("status", "healthy")
        .assert_json_path("version", laravel::VERSION);

    Ok(())
}

#[laravel::test]
async fn maintenance_lifecycle_blocks_writes_updates_probes_and_audits(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_super_admin(workspace_id).await?;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let entered = app
        .post("/api/v1/maintenance/enter")
        .token(SUPER_TOKEN)
        .json(json!({
            "scope": "workspace",
            "message": "  Scheduled upgrade  ",
            "acknowledge_write_pause": true,
            "expected_revision": 0,
        }))
        .await;
    entered
        .assert_ok()
        .assert_json_path("scope", "workspace")
        .assert_json_path("status", "active")
        .assert_json_path("active", true)
        .assert_json_path("message", "Scheduled upgrade")
        .assert_json_path("revision", 1)
        .assert_json_path_where("updated_at", |value: String| !value.is_empty());
    assert_eq!(entered.json()["updated_by"], json!(super_admin.user.id.to_string()));

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json(json!({
            "blocked": true,
            "status": "active",
            "message": "Scheduled upgrade",
        }));

    for path in ["/readyz", "/healthz"] {
        app.get(path)
            .await
            .assert_status(503)
            .assert_header("retry-after", "30")
            .assert_json_path("status", "maintenance_or_unavailable");
    }
    app.get("/livez").await.assert_ok();
    assert!(
        app.get("/metrics")
            .await
            .text()
            .contains("nuralink_maintenance_active 1")
    );

    app.post("/api/v1/workspace/email-outbox/test")
        .token(SUPER_TOKEN)
        .await
        .assert_status(503)
        .assert_header("retry-after", "30")
        .assert_json_path("code", "MAINTENANCE_ACTIVE")
        .assert_json_path(
            "message",
            "maintenance is in progress; keep your input and try again later",
        );

    app.post("/projects")
        .acting_as(&admin)
        .json(json!({ "name": "Blocked by maintenance" }))
        .await
        .assert_status(503)
        .assert_header("retry-after", "30")
        .assert_json_path("code", "MAINTENANCE_ACTIVE");

    app.get("/api/v1/projects").token(SUPER_TOKEN).await.assert_ok();
    app.get("/api/v1/workspace/email-outbox")
        .token(SUPER_TOKEN)
        .await
        .assert_ok();

    app.post("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to("/projects");

    app.post("/api/v1/maintenance/exit")
        .token(SUPER_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 5 }))
        .await
        .assert_status(409)
        .assert_json_path("code", "MAINTENANCE_CONFLICT")
        .assert_json_path("message", "Maintenance changed. Refresh before trying again.");

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json_path("blocked", true)
        .assert_json_path("status", "active");

    let exited = app
        .post("/api/v1/maintenance/exit")
        .token(SUPER_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 1 }))
        .await;
    exited
        .assert_ok()
        .assert_json_path("scope", "workspace")
        .assert_json_path("status", "off")
        .assert_json_path("active", false)
        .assert_json_path("message", "")
        .assert_json_path("revision", 2);
    assert_eq!(exited.json()["updated_by"], json!(super_admin.user.id.to_string()));

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json(json!({
            "blocked": false,
            "status": "off",
            "message": null,
        }));
    for path in ["/readyz", "/healthz"] {
        let response = app.get(path).await;
        response.assert_ok();
        assert_eq!(response.text(), "ready\n");
    }
    app.get("/api/v1/health")
        .await
        .assert_ok()
        .assert_json_path("status", "healthy");

    let snapshot = app.get("/api/v1/maintenance").token(SUPER_TOKEN).await;
    snapshot
        .assert_ok()
        .assert_json_path("workspace.status", "off")
        .assert_json_path("workspace.revision", 2)
        .assert_json_path("server.status", "off");

    let audits = maintenance_audits().await?;
    assert_eq!(audits.len(), 2, "enter and exit each record one audit event");
    assert_eq!(audits[0].action, "maintenance_entered");
    assert_eq!(audits[0].target_type, "maintenance");
    assert_eq!(audits[0].target_id, format!("workspace:{workspace_id}"));
    let entered_metadata: serde_json::Value = serde_json::from_str(&audits[0].metadata)?;
    assert_eq!(
        entered_metadata,
        json!({ "scope": "workspace", "message": "Scheduled upgrade", "revision": 1 })
    );
    assert_eq!(audits[1].action, "maintenance_exited");
    assert_eq!(audits[1].target_id, format!("workspace:{workspace_id}"));
    let exited_metadata: serde_json::Value = serde_json::from_str(&audits[1].metadata)?;
    assert_eq!(exited_metadata, json!({ "scope": "workspace", "revision": 2 }));

    app.post("/api/v1/maintenance/exit")
        .token(SUPER_TOKEN)
        .json(json!({ "scope": "workspace", "expected_revision": 2 }))
        .await
        .assert_ok()
        .assert_json_path("revision", 2);
    assert_eq!(
        maintenance_audits().await?.len(),
        2,
        "exiting an already inactive scope is idempotent and not audited again"
    );

    let server_entered = app
        .post("/api/v1/maintenance/enter")
        .token(SUPER_TOKEN)
        .json(json!({
            "scope": "server",
            "acknowledge_write_pause": true,
        }))
        .await;
    server_entered
        .assert_ok()
        .assert_json_path("scope", "server")
        .assert_json_path("status", "active")
        .assert_json_path("message", operations::DEFAULT_MAINTENANCE_MESSAGE)
        .assert_json_path("revision", 1);

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json(json!({
            "blocked": true,
            "status": "active",
            "message": operations::DEFAULT_MAINTENANCE_MESSAGE,
        }));
    app.get("/readyz")
        .await
        .assert_status(503)
        .assert_header("retry-after", "30")
        .assert_json_path("status", "maintenance_or_unavailable");
    app.post("/api/v1/workspace/email-outbox/test")
        .token(SUPER_TOKEN)
        .await
        .assert_status(503)
        .assert_json_path("code", "MAINTENANCE_ACTIVE");

    let server_snapshot = app.get("/api/v1/maintenance").token(SUPER_TOKEN).await;
    server_snapshot
        .assert_ok()
        .assert_json_path("server.status", "active")
        .assert_json_path("server.revision", 1)
        .assert_json_path("workspace.status", "off")
        .assert_json_path("workspace.revision", 2);

    app.post("/api/v1/maintenance/exit")
        .token(SUPER_TOKEN)
        .json(json!({ "scope": "server", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("scope", "server")
        .assert_json_path("status", "off")
        .assert_json_path("message", "")
        .assert_json_path("revision", 2);

    app.get("/api/v1/public/maintenance")
        .await
        .assert_ok()
        .assert_json_path("blocked", false);
    let ready = app.get("/readyz").await;
    ready.assert_ok();
    assert_eq!(ready.text(), "ready\n");

    let audits = maintenance_audits().await?;
    assert_eq!(audits.len(), 4);
    assert_eq!(audits[2].action, "maintenance_entered");
    assert_eq!(audits[2].target_id, "server");
    let server_entered_metadata: serde_json::Value = serde_json::from_str(&audits[2].metadata)?;
    assert_eq!(
        server_entered_metadata,
        json!({ "scope": "server", "message": operations::DEFAULT_MAINTENANCE_MESSAGE, "revision": 1 })
    );
    assert_eq!(audits[3].action, "maintenance_exited");
    assert_eq!(audits[3].target_id, "server");

    Ok(())
}

#[laravel::test]
async fn system_health_reports_components_queue_counts_and_degrades_during_maintenance(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let sender_id = demo_id(DEMO_ADMIN_ID);
    insert_outbox_row(workspace_id, sender_id, "pending").await?;
    insert_outbox_row(workspace_id, sender_id, "pending").await?;
    insert_outbox_row(workspace_id, sender_id, "failed").await?;
    insert_outbox_row(workspace_id, sender_id, "sent").await?;

    let response = app.get("/api/v1/system-health").token(DEMO_API_TOKEN).await;
    response
        .assert_ok()
        .assert_json_path("status", "healthy")
        .assert_json_path("version", laravel::VERSION)
        .assert_json_path("queues.email_pending", 2)
        .assert_json_path("queues.email_failed", 1)
        .assert_json_path_where("queues.jobs_pending", |value: i64| value >= 0)
        .assert_json_path_where("queues.jobs_failed", |value: i64| value >= 0)
        .assert_json_path("maintenance.blocked", false)
        .assert_json_path("maintenance.status", "off")
        .assert_json_path_where("uptime_seconds", |value: i64| value >= 0);
    let body = response.json();
    assert!(body["observed_at"].is_string());

    let components = body["components"].as_array().expect("components array");
    let component = |id: &str| {
        components
            .iter()
            .find(|component| component["id"] == id)
            .unwrap_or_else(|| panic!("component {id} missing"))
    };
    let database = component("database");
    assert_eq!(database["status"], "ok");
    assert!(database["label"].as_str().is_some_and(|label| !label.is_empty()));
    assert!(database["message"].as_str().is_some_and(|message| !message.is_empty()));
    assert_eq!(component("storage")["status"], "ok");
    assert_eq!(component("mail")["status"], "not_configured");
    assert_eq!(
        component("mail")["message"],
        "Email hanya ditulis ke log (MAIL_MAILER=log)"
    );
    assert_eq!(component("maintenance")["status"], "ok");

    let metrics = app.get("/metrics").await;
    metrics.assert_ok();
    let text = metrics.text();
    assert!(text.contains("nuralink_email_outbox{status=\"pending\"} 2"));
    assert!(text.contains("nuralink_email_outbox{status=\"failed\"} 1"));
    assert!(text.contains("nuralink_email_outbox{status=\"sent\"} 1"));

    app.post("/api/v1/maintenance/enter")
        .token(DEMO_API_TOKEN)
        .json(json!({ "scope": "workspace", "acknowledge_write_pause": true }))
        .await
        .assert_ok();

    let degraded = app.get("/api/v1/system-health").token(DEMO_API_TOKEN).await;
    degraded
        .assert_ok()
        .assert_json_path("status", "degraded")
        .assert_json_path("maintenance.blocked", true)
        .assert_json_path("maintenance.status", "active");
    let body = degraded.json();
    let maintenance = body["components"]
        .as_array()
        .expect("components array")
        .iter()
        .find(|component| component["id"] == "maintenance")
        .expect("maintenance component");
    assert_eq!(maintenance["status"], "degraded");
    assert_eq!(maintenance["message"], "Maintenance aktif");

    assert!(
        app.get("/metrics")
            .await
            .text()
            .contains("nuralink_maintenance_active 1")
    );

    Ok(())
}

#[laravel::test]
async fn web_settings_health_and_maintenance_tabs_manage_lifecycle(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let super_admin = create_super_admin(workspace_id).await?;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.get("/settings/health")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "health")
        .has("system_health")
        .equals("system_health.status", "healthy")
        .equals("system_health.version", laravel::VERSION)
        .has("maintenance")
        .equals("maintenance.workspace.status", "off")
        .equals("maintenance.workspace.revision", 0)
        .equals("maintenance.server.status", "off")
        .equals("maintenance.can_manage_server", true)
        .equals("maintenance.can_manage_workspace", true);

    app.get("/settings/maintenance")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "maintenance")
        .has("system_health")
        .equals("maintenance.workspace.active", false);

    app.get("/settings/unknown-tab")
        .acting_as(&super_admin)
        .await
        .assert_not_found();

    app.post("/settings/maintenance/enter")
        .acting_as(&super_admin)
        .json(json!({
            "scope": "workspace",
            "acknowledge_write_pause": false,
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.acknowledge_write_pause", |message: String| {
            !message.is_empty()
        });

    app.post("/settings/maintenance/enter")
        .acting_as(&super_admin)
        .from("/settings/maintenance")
        .header("content-type", "application/json")
        .body(r#"{"scope":"workspace","acknowledge_write_pause":false}"#)
        .await
        .assert_redirect_back_with_errors(&["acknowledge_write_pause"]);

    app.post("/settings/maintenance/enter")
        .acting_as(&admin)
        .json(json!({
            "scope": "server",
            "acknowledge_write_pause": true,
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let entered = app
        .post("/settings/maintenance/enter")
        .acting_as(&super_admin)
        .json(json!({
            "scope": "workspace",
            "message": "Pemeliharaan terjadwal",
            "acknowledge_write_pause": true,
            "expected_revision": 0,
        }))
        .await;
    entered.assert_redirect_to("/settings/maintenance");

    app.get("/settings/maintenance")
        .acting_as(&super_admin)
        .with_cookies_from(&entered)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "maintenance")
        .equals("maintenance.workspace.status", "active")
        .equals("maintenance.workspace.active", true)
        .equals("maintenance.workspace.message", "Pemeliharaan terjadwal")
        .equals("maintenance.workspace.revision", 1)
        .flash("toast", "Mode maintenance diaktifkan.");

    app.post("/settings/maintenance/exit")
        .acting_as(&super_admin)
        .json(json!({
            "scope": "workspace",
            "expected_revision": 0,
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "Maintenance changed. Refresh before trying again.",
        );

    let exited = app
        .post("/settings/maintenance/exit")
        .acting_as(&super_admin)
        .json(json!({
            "scope": "workspace",
            "expected_revision": 1,
        }))
        .await;
    exited.assert_redirect_to("/settings/maintenance");

    app.get("/settings/maintenance")
        .acting_as(&super_admin)
        .with_cookies_from(&exited)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "maintenance")
        .equals("maintenance.workspace.status", "off")
        .equals("maintenance.workspace.active", false)
        .equals("maintenance.workspace.message", "")
        .equals("maintenance.workspace.revision", 2)
        .flash("toast", "Mode maintenance dinonaktifkan.");

    let uploads = std::path::Path::new("uploads");
    let mut leftovers = Vec::new();
    for _ in 0..20 {
        leftovers = std::fs::read_dir(uploads)
            .expect("uploads directory is readable")
            .filter_map(Result::ok)
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.starts_with(".health-probe-"))
            .collect();
        if leftovers.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        leftovers.is_empty(),
        "storage probes must remove their temporary files: {leftovers:?}"
    );

    Ok(())
}
