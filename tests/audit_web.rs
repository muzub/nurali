mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::audit;
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::json;
use support::{create_member, create_role, demo_id, principal, seed_demo};

#[laravel::test]
async fn web_guests_are_redirected_to_login_from_settings_audit(app: Application) {
    app.get("/settings/audit").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_audit_tab_renders_latest_100_events_with_redacted_metadata(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    db::query!(
        "INSERT INTO audit_events (id, workspace_id, user_id, action, target_type, target_id, metadata, created_at)
         SELECT ('01900000-0000-7000-8000-' || lpad(g::text, 12, '0'))::uuid,
                {workspace_id}, NULL, 'bulk_event', 'bulk', g::text,
                jsonb_build_object('seq', g),
                now() - (200 - g) * interval '1 second'
         FROM generate_series(1, 100) AS g"
    )
    .insert()
    .await?;

    audit::record_event(
        workspace_id,
        Some(demo_id(DEMO_ADMIN_ID)),
        "sensitive_probe",
        "probe",
        "secret-target",
        json!({
            "token": "tok-secret-xyz",
            "nested": { "pin": "pin-secret-xyz" },
            "ok": "visible"
        }),
    )
    .await
    .expect("record secret probe");

    let response = app.get("/settings/audit").acting_as(&admin).await;
    response
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "audit")
        .has_count("audit_events", 100)
        .equals("audit_events.0.action", "sensitive_probe")
        .equals("audit_events.0.target_type", "probe")
        .equals("audit_events.0.target_id", "secret-target")
        .equals("audit_events.0.user_id", DEMO_ADMIN_ID)
        .equals("audit_events.0.actor_name", "Admin Nuralink")
        .equals("audit_events.0.actor_email", "admin@nuralink.test")
        .equals("audit_events.0.metadata.token", "[REDACTED]")
        .equals("audit_events.0.metadata.nested.pin", "[REDACTED]")
        .equals("audit_events.0.metadata.ok", "visible")
        .equals("audit_events.1.action", "bulk_event")
        .equals("audit_events.1.target_id", "100")
        .equals("audit_events.99.action", "bulk_event")
        .equals("audit_events.99.target_id", "2");
    assert!(!response.text().contains("tok-secret-xyz"));
    assert!(!response.text().contains("pin-secret-xyz"));
    Ok(())
}

#[laravel::test]
async fn web_settings_tabs_share_audit_events_prop_and_web_mutations_record_events(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    audit::record_event(
        demo_id(DEMO_WORKSPACE_ID),
        Some(demo_id(DEMO_ADMIN_ID)),
        "shared_probe",
        "probe",
        "shared",
        json!({ "token": "tok-secret-xyz", "ok": "visible" }),
    )
    .await
    .expect("record shared probe");

    for (path, expected_tab) in [
        ("/settings", "general"),
        ("/settings/general", "general"),
        ("/settings/features", "features"),
        ("/settings/templates", "templates"),
        ("/settings/message-templates", "templates"),
        ("/settings/documents", "documents"),
        ("/settings/document-studio", "documents"),
        ("/settings/audit", "audit"),
    ] {
        app.get(path)
            .acting_as(&admin)
            .await
            .assert_ok()
            .assert_inertia()
            .component("Settings/Index")
            .equals("tab", expected_tab)
            .has_count("audit_events", 1)
            .equals("audit_events.0.action", "shared_probe")
            .equals("audit_events.0.metadata.token", "[REDACTED]")
            .equals("audit_events.0.metadata.ok", "visible");
    }

    app.patch("/settings")
        .acting_as(&admin)
        .json(json!({ "name": "Web Audit Workspace" }))
        .await
        .assert_redirect_to("/settings");

    app.get("/settings/audit")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "audit")
        .has_count("audit_events", 2)
        .equals("audit_events.0.action", "settings_updated")
        .equals("audit_events.0.metadata.name", "Web Audit Workspace");
    Ok(())
}

#[laravel::test]
async fn web_audit_tab_permissions_editor_forbidden_and_users_only_falls_back_to_empty(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    audit::record_event(
        workspace_id,
        Some(demo_id(DEMO_ADMIN_ID)),
        "visibility_probe",
        "probe",
        "visible",
        json!({}),
    )
    .await
    .expect("record visibility probe");

    app.get("/settings/audit").acting_as(&editor).await.assert_forbidden();
    app.get("/settings").acting_as(&editor).await.assert_forbidden();

    create_role(workspace_id, "audit_web_users_only", "Audit Web Users Only", &["users"]).await?;
    let users_only = create_member(
        workspace_id,
        "audit.web.users@nuralink.test",
        "Audit Web Users",
        "audit_web_users_only",
        &[],
    )
    .await?;
    app.get("/settings/audit")
        .acting_as(&users_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "audit")
        .has_count("audit_events", 0);

    create_role(
        workspace_id,
        "audit_web_settings_only",
        "Audit Web Settings Only",
        &["settings"],
    )
    .await?;
    let settings_only = create_member(
        workspace_id,
        "audit.web.settings@nuralink.test",
        "Audit Web Settings",
        "audit_web_settings_only",
        &[],
    )
    .await?;
    app.get("/settings/audit")
        .acting_as(&settings_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Settings/Index")
        .equals("tab", "audit")
        .has_count("audit_events", 1)
        .equals("audit_events.0.action", "visibility_probe")
        .equals("audit_events.0.actor_name", "Admin Nuralink")
        .equals("audit_events.0.metadata", json!({}));
    Ok(())
}

#[laravel::test]
fn web_audit_frontend_assets_exist_and_export_csv_columns_match_contract() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "resources/js/pages/Settings/Index.tsx",
        "resources/js/components/settings/AuditLogPanel.tsx",
        "resources/js/lib/audit.ts",
        "resources/js/types/audit.ts",
    ] {
        assert!(root.join(path).exists(), "missing frontend asset: {path}");
    }

    let settings_page = std::fs::read_to_string(root.join("resources/js/pages/Settings/Index.tsx"))
        .expect("settings page source readable");
    assert!(settings_page.contains("AuditLogPanel"));
    assert!(settings_page.contains("audit_events"));

    let types_index = std::fs::read_to_string(root.join("resources/js/types/index.ts")).expect("types index readable");
    assert!(types_index.contains("AuditEvent"));

    let audit_lib = std::fs::read_to_string(root.join("resources/js/lib/audit.ts")).expect("audit lib readable");
    assert!(audit_lib.contains("ID,Action,Target,User,Timestamp"));
}
