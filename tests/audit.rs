mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::audit;
use app::support::AppError;
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_api_token, create_document_page, create_document_template_api, create_member, create_published_submission,
    create_role, create_workspace, demo_id, issue_document_request, principal, seed_demo, update_document_settings_api,
};

fn event_by_action<'a>(events: &'a [Value], action: &str) -> &'a Value {
    events
        .iter()
        .find(|event| event["action"] == action)
        .unwrap_or_else(|| panic!("missing audit event {action} in {events:?}"))
}

fn event_for_target<'a>(events: &'a [Value], action: &str, target_id: &str) -> &'a Value {
    events
        .iter()
        .find(|event| event["action"] == action && event["target_id"] == target_id)
        .unwrap_or_else(|| panic!("missing audit event {action} for target {target_id} in {events:?}"))
}

async fn list_audit(app: &Application, token: &str, query: &str) -> Value {
    let path = if query.is_empty() {
        "/api/v1/workspace/audit".to_owned()
    } else {
        format!("/api/v1/workspace/audit?{query}")
    };
    let response = app.get(&path).token(token).await;
    response.assert_ok();
    response.json()
}

#[laravel::test]
fn redact_metadata_masks_sensitive_keys_recursively_without_mutating_input() {
    let fixture_001 = json!({
        "metadata": { "list": [{ "ApiKey": "demo", "tag": "Blue" }] }
    });
    assert_eq!(
        audit::redact_metadata(&fixture_001),
        json!({
            "metadata": { "list": [{ "ApiKey": "[REDACTED]", "tag": "Blue" }] }
        })
    );

    let fixture_002 = json!({
        "metadata": { "shipping": ["item"] }
    });
    assert_eq!(
        audit::redact_metadata(&fixture_002),
        json!({
            "metadata": { "shipping": "[REDACTED]" }
        })
    );

    let mut sensitive_keys = serde_json::Map::new();
    for (index, key) in [
        "pass",
        "password",
        "PWD",
        "token",
        "secret",
        "nik",
        "KTP",
        "credential",
        "pin",
        "author",
        "authorization",
        "cvv",
        "card",
        "api_key",
        "ApiKey",
        "private_key",
    ]
    .into_iter()
    .enumerate()
    {
        sensitive_keys.insert(key.to_owned(), json!({ "nested": ["value", index], "index": index }));
    }
    let redacted_keys = audit::redact_metadata(&Value::Object(sensitive_keys));
    for key in [
        "pass",
        "password",
        "PWD",
        "token",
        "secret",
        "nik",
        "KTP",
        "credential",
        "pin",
        "author",
        "authorization",
        "cvv",
        "card",
        "api_key",
        "ApiKey",
        "private_key",
    ] {
        assert_eq!(redacted_keys[key], "[REDACTED]", "key {key} should be fully redacted");
    }

    let input = json!({
        "nested": {
            "token": { "deep": 1 },
            "author": "Ani",
            "safe": "plain token password text"
        },
        "items": [
            { "private_key": "k", "keep": "yes" },
            { "credential": [1, 2], "api_key": "a", "count": 3 },
            { "card": { "number": "4111" }, "pin": "1234", "ok": true }
        ],
        "plain": "string containing token and password words",
        "number": 7,
        "flag": false,
        "nothing": null
    });
    let original = input.clone();
    let redacted = audit::redact_metadata(&input);

    assert_eq!(input, original, "redact_metadata must not mutate its input");
    assert_eq!(redacted["nested"]["token"], "[REDACTED]");
    assert_eq!(redacted["nested"]["author"], "[REDACTED]");
    assert_eq!(redacted["nested"]["safe"], "plain token password text");
    assert_eq!(redacted["items"][0]["private_key"], "[REDACTED]");
    assert_eq!(redacted["items"][0]["keep"], "yes");
    assert_eq!(redacted["items"][1]["credential"], "[REDACTED]");
    assert_eq!(redacted["items"][1]["api_key"], "[REDACTED]");
    assert_eq!(redacted["items"][1]["count"], 3);
    assert_eq!(redacted["items"][2]["card"], "[REDACTED]");
    assert_eq!(redacted["items"][2]["pin"], "[REDACTED]");
    assert_eq!(redacted["items"][2]["ok"], true);
    assert_eq!(redacted["plain"], "string containing token and password words");
    assert_eq!(redacted["number"], 7);
    assert_eq!(redacted["flag"], false);
    assert_eq!(redacted["nothing"], Value::Null);
}

#[laravel::test]
async fn record_event_sanitizes_metadata_and_list_events_returns_joined_actor_and_aliases(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    audit::record_event(
        workspace_id,
        Some(admin_id),
        "probe_recorded",
        "probe",
        "p-1",
        json!({
            "token": "tok-secret-xyz",
            "nested": { "pin": "pin-secret-xyz", "label": "nested" },
            "list": [{ "Password": "p", "keep": true }],
            "ok": "visible"
        }),
    )
    .await
    .expect("record_event succeeds");
    audit::record_for(&admin.auth_user(), "probe_for", "probe", "p-2", json!({}))
        .await
        .expect("record_for succeeds");
    audit::record_event(workspace_id, None, "system_probe", "system", "", json!({}))
        .await
        .expect("system event succeeds");

    let stored: Option<String> = db::query!(
        "SELECT metadata::text AS metadata
         FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'probe_recorded'"
    )
    .select_one_as()
    .await?;
    let stored: Value = serde_json::from_str(&stored.expect("stored metadata")).expect("stored metadata is JSON");
    assert_eq!(stored["token"], "[REDACTED]");
    assert_eq!(stored["nested"]["pin"], "[REDACTED]");
    assert_eq!(stored["nested"]["label"], "nested");
    assert_eq!(stored["list"][0]["Password"], "[REDACTED]");
    assert_eq!(stored["list"][0]["keep"], true);
    assert_eq!(stored["ok"], "visible");

    let list = audit::list_events(&admin.auth_user(), None, None)
        .await
        .expect("list_events succeeds");
    assert_eq!(list.events, list.audit);
    assert_eq!(list.events.len(), 3);

    let probe = list
        .events
        .iter()
        .find(|event| event.action == "probe_recorded")
        .expect("probe_recorded event");
    assert_eq!(probe.workspace_id, workspace_id);
    assert_eq!(probe.user_id, Some(admin_id));
    assert_eq!(probe.actor_name.as_deref(), Some("Admin Nuralink"));
    assert_eq!(probe.actor_email.as_deref(), Some("admin@nuralink.test"));
    assert_eq!(probe.target_type, "probe");
    assert_eq!(probe.target_id, "p-1");
    assert_eq!(probe.metadata["nested"]["pin"], "[REDACTED]");
    assert_eq!(probe.metadata["ok"], "visible");
    assert!(!probe.id.to_string().is_empty());

    let for_event = list
        .events
        .iter()
        .find(|event| event.action == "probe_for")
        .expect("record_for event");
    assert_eq!(for_event.user_id, Some(admin_id));
    assert_eq!(for_event.actor_name.as_deref(), Some("Admin Nuralink"));
    assert_eq!(for_event.metadata, json!({}));

    let system = list
        .events
        .iter()
        .find(|event| event.action == "system_probe")
        .expect("system event");
    assert_eq!(system.user_id, None);
    assert_eq!(system.actor_name, None);
    assert_eq!(system.actor_email, None);
    assert_eq!(system.metadata, json!({}));
    Ok(())
}

#[laravel::test]
async fn list_events_requires_settings_and_filters_workspace_before_offset(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    assert!(matches!(
        audit::list_events(&editor.auth_user(), None, None).await,
        Err(AppError::Forbidden)
    ));

    create_role(workspace_id, "audit_users_only", "Audit Users Only", &["users"]).await?;
    let users_member = create_member(
        workspace_id,
        "audit.users@nuralink.test",
        "Audit Users",
        "audit_users_only",
        &[],
    )
    .await?;
    assert!(matches!(
        audit::list_events(&users_member.auth_user(), None, None).await,
        Err(AppError::Forbidden)
    ));

    create_role(
        workspace_id,
        "audit_settings_only",
        "Audit Settings Only",
        &["settings"],
    )
    .await?;
    let settings_member = create_member(
        workspace_id,
        "audit.settings@nuralink.test",
        "Audit Settings",
        "audit_settings_only",
        &[],
    )
    .await?;

    let other_workspace = create_workspace("Other Audit", "other-audit-filter").await?;
    audit::record_event(workspace_id, Some(admin_id), "workspace_a", "probe", "a", json!({}))
        .await
        .expect("record a");
    audit::record_event(other_workspace, None, "foreign_b", "probe", "b", json!({}))
        .await
        .expect("record b");
    audit::record_event(workspace_id, Some(admin_id), "workspace_c", "probe", "c", json!({}))
        .await
        .expect("record c");

    let timestamp_a = "2026-01-01 00:00:01+00";
    let timestamp_c = "2026-01-01 00:00:02+00";
    db::query!("UPDATE audit_events SET created_at = {timestamp_a}::timestamptz WHERE workspace_id = {workspace_id} AND target_id = 'a'")
        .update()
        .await?;
    db::query!("UPDATE audit_events SET created_at = {timestamp_c}::timestamptz WHERE workspace_id = {workspace_id} AND target_id = 'c'")
        .update()
        .await?;
    let timestamp_b = "2026-01-01 00:00:03+00";
    db::query!(
        "UPDATE audit_events SET created_at = {timestamp_b}::timestamptz WHERE workspace_id = {other_workspace}"
    )
    .update()
    .await?;

    // Global order is X:b, W:c, W:a. Filtering by W first makes offset 1 select W:a.
    let limited = audit::list_events(&settings_member.auth_user(), Some("1"), Some("1"))
        .await
        .expect("limited list succeeds");
    assert_eq!(limited.events.len(), 1);
    assert_eq!(limited.events[0].action, "workspace_a");
    assert_eq!(limited.audit, limited.events);

    let all = audit::list_events(&admin.auth_user(), Some("10"), None)
        .await
        .expect("full list succeeds");
    assert_eq!(all.events.len(), 2);
    assert_eq!(all.events[0].action, "workspace_c");
    assert_eq!(all.events[1].action, "workspace_a");
    assert!(all.events.iter().all(|event| event.action != "foreign_b"));
    Ok(())
}

#[laravel::test]
async fn list_events_parses_paging_and_falls_back_on_invalid_values(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    db::query!(
        "INSERT INTO audit_events (id, workspace_id, user_id, action, target_type, target_id, metadata, created_at)
         SELECT ('01900000-0000-7000-8000-' || lpad(g::text, 12, '0'))::uuid,
                {workspace_id}, NULL, 'bulk_event', 'bulk', g::text,
                jsonb_build_object('seq', g),
                timestamptz '2026-01-01 00:00:00+00' + g * interval '1 millisecond'
         FROM generate_series(1, 55) AS g"
    )
    .insert()
    .await?;

    let default = audit::list_events(&admin.auth_user(), None, None)
        .await
        .expect("default list succeeds");
    assert_eq!(default.events.len(), 50);
    assert_eq!(default.events[0].target_id, "55");
    assert_eq!(default.events[49].target_id, "6");
    assert_eq!(default.audit, default.events);

    for bad_limit in ["0", "201", "-1", "abc", "1.5", ""] {
        let result = audit::list_events(&admin.auth_user(), Some(bad_limit), None)
            .await
            .expect("fallback list succeeds");
        assert_eq!(result.events.len(), 50, "limit {bad_limit:?} should fall back to 50");
        assert_eq!(result.events[0].target_id, "55");
    }

    let max = audit::list_events(&admin.auth_user(), Some("200"), None)
        .await
        .expect("max list succeeds");
    assert_eq!(max.events.len(), 55);

    let paged = audit::list_events(&admin.auth_user(), Some("2"), Some("3"))
        .await
        .expect("paged list succeeds");
    assert_eq!(paged.events.len(), 2);
    assert_eq!(paged.events[0].target_id, "52");
    assert_eq!(paged.events[1].target_id, "51");

    for bad_offset in ["-1", "abc", "1.5", ""] {
        let result = audit::list_events(&admin.auth_user(), Some("1"), Some(bad_offset))
            .await
            .expect("fallback offset list succeeds");
        assert_eq!(result.events.len(), 1);
        assert_eq!(
            result.events[0].target_id, "55",
            "offset {bad_offset:?} should fall back to 0"
        );
    }

    let beyond = audit::list_events(&admin.auth_user(), Some("10"), Some("100"))
        .await
        .expect("beyond list succeeds");
    assert!(beyond.events.is_empty());
    assert_eq!(beyond.audit, beyond.events);
    Ok(())
}

#[laravel::test]
async fn api_audit_requires_bearer_token_and_settings_permission(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/workspace/audit")
        .await
        .assert_unauthorized()
        .assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "audit-editor-token").await?;
    app.get("/api/v1/workspace/audit")
        .token("audit-editor-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "audit_api_users", "Audit API Users", &["users"]).await?;
    let users_member = create_member(
        workspace_id,
        "audit.api.users@nuralink.test",
        "Audit API Users",
        "audit_api_users",
        &[],
    )
    .await?;
    create_api_token(users_member.user.id, workspace_id, "audit-api-users-token").await?;
    app.get("/api/v1/workspace/audit")
        .token("audit-api-users-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "audit_api_settings", "Audit API Settings", &["settings"]).await?;
    let settings_member = create_member(
        workspace_id,
        "audit.api.settings@nuralink.test",
        "Audit API Settings",
        "audit_api_settings",
        &[],
    )
    .await?;
    create_api_token(settings_member.user.id, workspace_id, "audit-api-settings-token").await?;
    app.get("/api/v1/workspace/audit")
        .token("audit-api-settings-token")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "events": [], "audit": [] }));

    app.get("/api/v1/workspace/audit")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "events": [], "audit": [] }));
    Ok(())
}

#[laravel::test]
async fn api_audit_malformed_paging_reverts_to_defaults_with_empty_aliases(app: Application) {
    seed_demo(&app).await;

    let response = app
        .get("/api/v1/workspace/audit?limit=201&offset=-1")
        .token(DEMO_API_TOKEN)
        .await;
    response
        .assert_ok()
        .assert_exact_json(json!({ "events": [], "audit": [] }));

    app.get("/api/v1/workspace/audit")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "events": [], "audit": [] }));
}

#[laravel::test]
async fn api_audit_lists_workspace_events_with_actors_redaction_paging_and_isolation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);

    audit::record_event(
        workspace_id,
        Some(admin_id),
        "first_event",
        "probe",
        "one",
        json!({
            "token": "tok-secret-xyz",
            "nested": { "pin": "pin-secret-xyz" },
            "ok": "visible"
        }),
    )
    .await
    .expect("record first event");
    audit::record_event(workspace_id, Some(admin_id), "second_event", "probe", "two", json!({}))
        .await
        .expect("record second event");

    let first_ts = "2026-02-01 00:00:01+00";
    let second_ts = "2026-02-01 00:00:02+00";
    db::query!("UPDATE audit_events SET created_at = {first_ts}::timestamptz WHERE workspace_id = {workspace_id} AND target_id = 'one'")
        .update()
        .await?;
    db::query!("UPDATE audit_events SET created_at = {second_ts}::timestamptz WHERE workspace_id = {workspace_id} AND target_id = 'two'")
        .update()
        .await?;

    let other_workspace = create_workspace("Other Audit API", "other-audit-api").await?;
    let other_admin = create_member(
        other_workspace,
        "other.audit@nuralink.test",
        "Other Audit",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-audit-token").await?;
    audit::record_event(
        other_workspace,
        Some(other_admin.user.id),
        "foreign_event",
        "probe",
        "foreign",
        json!({}),
    )
    .await
    .expect("record foreign event");

    let response = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["events"], body["audit"]);
    let events = body["events"].as_array().expect("events array");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["action"], "second_event");
    assert_eq!(events[1]["action"], "first_event");
    let first = event_by_action(events, "first_event");
    assert_eq!(first["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(first["user_id"], DEMO_ADMIN_ID);
    assert_eq!(first["actor_name"], "Admin Nuralink");
    assert_eq!(first["actor_email"], "admin@nuralink.test");
    assert_eq!(first["target_type"], "probe");
    assert_eq!(first["target_id"], "one");
    assert_eq!(first["metadata"]["token"], "[REDACTED]");
    assert_eq!(first["metadata"]["nested"]["pin"], "[REDACTED]");
    assert_eq!(first["metadata"]["ok"], "visible");
    assert!(first["created_at"].as_str().is_some_and(|value| !value.is_empty()));
    assert!(!response.text().contains("tok-secret-xyz"));
    assert!(!response.text().contains("pin-secret-xyz"));

    let limited = app
        .get("/api/v1/workspace/audit?limit=1&offset=1")
        .token(DEMO_API_TOKEN)
        .await;
    limited
        .assert_ok()
        .assert_json_count_at("events", 1)
        .assert_json_path("events.0.action", "first_event")
        .assert_json_path("events.0.target_id", "one");

    let foreign = app.get("/api/v1/workspace/audit").token("other-audit-token").await;
    foreign
        .assert_ok()
        .assert_json_count_at("events", 1)
        .assert_json_path("events.0.action", "foreign_event")
        .assert_json_path("events.0.target_id", "foreign")
        .assert_json_path("events.0.workspace_id", other_workspace.to_string())
        .assert_json_path("events.0.actor_name", "Other Audit")
        .assert_json_path("events.0.actor_email", "other.audit@nuralink.test");
    assert!(!foreign.text().contains("first_event"));
    assert!(!foreign.text().contains("second_event"));

    Ok(())
}

#[laravel::test]
async fn api_audit_invalid_query_paging_falls_back_to_defaults(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    for target in ["q-1", "q-2", "q-3"] {
        audit::record_event(workspace_id, Some(admin_id), "query_probe", "probe", target, json!({}))
            .await
            .expect("record query event");
    }

    for query in [
        "limit=0",
        "limit=201",
        "limit=abc",
        "limit=1.5",
        "offset=-1",
        "offset=abc",
        "offset=1.5",
        "limit=201&offset=-1",
    ] {
        let response = app
            .get(format!("/api/v1/workspace/audit?{query}"))
            .token(DEMO_API_TOKEN)
            .await;
        response
            .assert_ok()
            .assert_json_count_at("events", 3)
            .assert_json_count_at("audit", 3);
        assert_eq!(response.json()["events"], response.json()["audit"]);
    }

    app.get("/api/v1/workspace/audit?limit=2")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("events", 2);
    app.get("/api/v1/workspace/audit?offset=1")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("events", 2);
    Ok(())
}

#[laravel::test]
async fn settings_and_feature_hooks_record_audit_events(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.patch("/api/v1/workspace/settings")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "  Audit Workspace  " }))
        .await
        .assert_ok()
        .assert_json_path("name", "Audit Workspace");

    app.patch("/api/v1/workspace/features/pages")
        .token(DEMO_API_TOKEN)
        .json(json!({ "enabled": false }))
        .await
        .assert_ok()
        .assert_json_path("enabled", false);

    let body = list_audit(&app, DEMO_API_TOKEN, "").await;
    assert_eq!(body["events"], body["audit"]);
    let events = body["events"].as_array().expect("events array");
    assert_eq!(events.len(), 2);

    let settings_event = event_by_action(events, "settings_updated");
    assert_eq!(settings_event["target_type"], "workspace");
    assert_eq!(settings_event["target_id"], DEMO_WORKSPACE_ID);
    assert_eq!(settings_event["metadata"], json!({ "name": "Audit Workspace" }));
    assert_eq!(settings_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(settings_event["actor_name"], "Admin Nuralink");
    assert_eq!(settings_event["actor_email"], "admin@nuralink.test");

    let feature_event = event_by_action(events, "feature_toggled");
    assert_eq!(feature_event["target_type"], "feature");
    assert_eq!(feature_event["target_id"], "pages");
    assert_eq!(feature_event["metadata"], json!({ "enabled": false }));
    assert_eq!(feature_event["user_id"], DEMO_ADMIN_ID);
    Ok(())
}

#[laravel::test]
async fn invitation_lifecycle_hooks_record_audit_events(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = app
        .post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "email": "  Audit.Invitee@Example.TEST ",
            "role_id": "data_analyst"
        }))
        .await;
    created.assert_created();
    let created_json = created.json();
    let invitation_id = created_json["invitation"]["id"]
        .as_str()
        .expect("invitation id")
        .to_owned();
    assert_eq!(created_json["invitation"]["email"], "audit.invitee@example.test");

    let resent = app
        .post(format!("/api/v1/workspace/invitations/{invitation_id}/resend"))
        .token(DEMO_API_TOKEN)
        .await;
    resent.assert_created();
    let token = resent.json()["token"].as_str().expect("resent token").to_owned();

    let accepted = app
        .post(format!("/api/v1/public/invitations/{token}/accept"))
        .with_ip([203, 0, 113, 140])
        .json(json!({ "name": "Audit Invitee", "password": "secret-pass-123" }))
        .await;
    accepted.assert_ok().assert_json_path("accepted", true);
    let accepted_json = accepted.json();
    let accepted_user_id = accepted_json["user_id"].as_str().expect("accepted user id").to_owned();

    let second = app
        .post("/api/v1/workspace/invitations")
        .token(DEMO_API_TOKEN)
        .json(json!({ "email": "revoke.audit@example.test" }))
        .await;
    second.assert_created();
    let second_id = second.json()["invitation"]["id"]
        .as_str()
        .expect("second invitation id")
        .to_owned();
    app.delete(format!("/api/v1/workspace/invitations/{second_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let body = list_audit(&app, DEMO_API_TOKEN, "").await;
    assert_eq!(body["events"], body["audit"]);
    let events = body["events"].as_array().expect("events array");
    assert_eq!(events.len(), 5);

    let created_event = event_for_target(events, "invitation_created", &invitation_id);
    assert_eq!(created_event["target_type"], "invitation");
    assert_eq!(created_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(
        created_event["metadata"],
        json!({ "email": "audit.invitee@example.test", "role_id": "data_analyst" })
    );

    let resent_event = event_for_target(events, "invitation_resent", &invitation_id);
    assert_eq!(resent_event["target_type"], "invitation");
    assert_eq!(resent_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(resent_event["metadata"], json!({}));

    let accepted_event = event_for_target(events, "invitation_accepted", &invitation_id);
    assert_eq!(accepted_event["target_type"], "invitation");
    assert_eq!(accepted_event["user_id"], accepted_user_id.as_str());
    assert_eq!(accepted_event["actor_name"], "Audit Invitee");
    assert_eq!(accepted_event["actor_email"], "audit.invitee@example.test");
    assert_eq!(
        accepted_event["metadata"],
        json!({ "email": "audit.invitee@example.test", "role_id": "data_analyst" })
    );

    let second_created = event_for_target(events, "invitation_created", &second_id);
    assert_eq!(
        second_created["metadata"],
        json!({ "email": "revoke.audit@example.test", "role_id": "content_editor" })
    );
    let revoked_event = event_for_target(events, "invitation_revoked", &second_id);
    assert_eq!(revoked_event["target_type"], "invitation");
    assert_eq!(revoked_event["metadata"], json!({}));

    let serialized = body.to_string();
    assert!(!serialized.contains(&token));
    assert!(!serialized.contains("secret-pass-123"));
    Ok(())
}

#[laravel::test]
async fn document_settings_and_template_hooks_record_audit_events(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page_id = create_document_page(
        &app,
        DEMO_API_TOKEN,
        "Audit Templates Page",
        Some(DEMO_PROJECT_PRODI_ID),
    )
    .await;

    update_document_settings_api(&app, DEMO_API_TOKEN, json!({ "default_city": "Bandung" })).await;

    let created = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "  Audit Template  ", "asset_id": page_id }),
    )
    .await;
    let template_id = created["template"]["id"].as_str().expect("template id").to_owned();
    assert_eq!(created["template"]["name"], "Audit Template");

    app.put(format!("/api/v1/document-templates/{template_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Audit Template Updated", "expected_revision": 1 }))
        .await
        .assert_ok()
        .assert_json_path("template.revision", 2);

    app.delete(format!("/api/v1/document-templates/{template_id}?expected_revision=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("deleted", true);

    let body = list_audit(&app, DEMO_API_TOKEN, "").await;
    assert_eq!(body["events"], body["audit"]);
    let events = body["events"].as_array().expect("events array");
    assert_eq!(events.len(), 4);

    let settings_event = event_by_action(events, "document_settings_updated");
    assert_eq!(settings_event["target_type"], "workspace");
    assert_eq!(settings_event["target_id"], DEMO_WORKSPACE_ID);
    assert_eq!(settings_event["metadata"], json!({}));
    assert_eq!(settings_event["user_id"], DEMO_ADMIN_ID);

    let created_event = event_for_target(events, "document_template_created", &template_id);
    assert_eq!(created_event["target_type"], "document_template");
    assert_eq!(created_event["metadata"], json!({ "name": "Audit Template" }));
    assert_eq!(created_event["user_id"], DEMO_ADMIN_ID);

    let updated_event = event_for_target(events, "document_template_updated", &template_id);
    assert_eq!(updated_event["target_type"], "document_template");
    assert_eq!(updated_event["metadata"], json!({ "name": "Audit Template Updated" }));

    let deleted_event = event_for_target(events, "document_template_deleted", &template_id);
    assert_eq!(deleted_event["target_type"], "document_template");
    assert_eq!(deleted_event["metadata"], json!({ "name": "Audit Template Updated" }));
    Ok(())
}

#[laravel::test]
async fn document_issuance_records_audit_once_and_preview_or_replay_do_not_add_events(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let page = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Audit Issue Page",
        "initial_draft": {
            "fields": [{ "id": "x", "type": "short", "label": "Kode" }]
        }
    });
    let (asset_id, _slug, submission_id, _receipt_number, _receipt) =
        create_published_submission(&app, page, json!({ "x": "GO" })).await;
    let template = create_document_template_api(
        &app,
        DEMO_API_TOKEN,
        json!({
            "name": "Audit Issue Template",
            "asset_id": asset_id,
            "blocks": [{ "type": "paragraph", "body": "Halo {{x}}" }]
        }),
    )
    .await;
    let template_id = template["template"]["id"].as_str().expect("template id").to_owned();

    issue_document_request(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({
            "template_id": template_id,
            "format": "print",
            "record_issuance": false
        }),
    )
    .await
    .assert_ok()
    .assert_json_missing_path("record");
    app.assert_database_count("audit_events", 1).await;

    let issue_key = laravel::str::uuid7().to_string();
    let issue_body = json!({
        "template_id": template_id,
        "format": "print",
        "record_issuance": true,
        "letter_number": "AUD-ISSUE-1",
        "issue_key": issue_key
    });
    let issued = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, issue_body.clone()).await;
    issued
        .assert_ok()
        .assert_json_path("record.letter_number", "AUD-ISSUE-1")
        .assert_json_path("record.format", "print");
    let record_id = issued.json()["record"]["id"].as_str().expect("record id").to_owned();
    app.assert_database_count("audit_events", 2).await;

    let replay = issue_document_request(&app, DEMO_API_TOKEN, &asset_id, &submission_id, issue_body).await;
    replay
        .assert_ok()
        .assert_json_path("record.id", record_id.as_str())
        .assert_json_path("record.letter_number", "AUD-ISSUE-1");
    app.assert_database_count("issued_documents", 1).await;
    app.assert_database_count("audit_events", 2).await;

    let body = list_audit(&app, DEMO_API_TOKEN, "").await;
    let events = body["events"].as_array().expect("events array");
    assert_eq!(events.len(), 2);
    let issued_event = event_for_target(events, "document_issued", &record_id);
    assert_eq!(issued_event["target_type"], "issued_document");
    assert_eq!(issued_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(issued_event["actor_name"], "Admin Nuralink");
    assert_eq!(
        issued_event["metadata"],
        json!({ "letter_number": "AUD-ISSUE-1", "format": "print" })
    );
    let issued_count = events
        .iter()
        .filter(|event| event["action"] == "document_issued")
        .count();
    assert_eq!(issued_count, 1, "replay must not add another document_issued event");
    Ok(())
}

#[laravel::test]
async fn audit_metadata_is_jsonb_and_rejects_malformed_stored_json(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    audit::record_event(workspace_id, None, "jsonb_probe", "probe", "p", json!({}))
        .await
        .expect("record event");

    let result = db::query!("UPDATE audit_events SET metadata = 'not-json'::jsonb WHERE workspace_id = {workspace_id}")
        .update()
        .await;
    assert!(result.is_err(), "jsonb column rejects malformed stored metadata");

    let body = list_audit(&app, DEMO_API_TOKEN, "").await;
    assert_eq!(body["events"][0]["metadata"], json!({}));
    Ok(())
}
