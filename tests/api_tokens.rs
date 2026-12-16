mod support;

use app::dto::api_tokens::CreateApiTokenRequest;
use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_WORKSPACE_ID};
use app::services::api_tokens as api_token_service;
use app::support::AppError;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

#[derive(db::FromRow)]
struct StoredApiToken {
    user_id: Uuid,
    workspace_id: Uuid,
    name: String,
    token_hash: String,
    token_prefix: String,
    created_at: Timestamp,
    expires_at: Option<Timestamp>,
    revoked_at: Option<Timestamp>,
    last_used_at: Option<Timestamp>,
}

async fn stored_token(token_id: Uuid) -> laravel::Result<StoredApiToken> {
    let row: Option<StoredApiToken> = db::query!(
        "SELECT user_id, workspace_id, name, token_hash, token_prefix,
                created_at, expires_at, revoked_at, last_used_at
         FROM api_tokens WHERE id = {token_id}"
    )
    .select_one_as()
    .await?;
    Ok(row.expect("stored API token"))
}

async fn create_token_via_api(app: &Application, token: &str, body: Value) -> (Uuid, Value) {
    let response = app.post("/api/v1/workspace/api-tokens").token(token).json(body).await;
    response.assert_created();
    let payload = response.json();
    let token_id = demo_id(payload["token"]["id"].as_str().expect("token id"));
    (token_id, payload)
}

fn assert_raw_token_shape(raw: &str) {
    assert_eq!(raw.len(), 44, "raw token is nrl_ plus 40 hex characters");
    let hex_part = raw
        .strip_prefix("nrl_")
        .unwrap_or_else(|| panic!("raw token must start with nrl_: {raw}"));
    assert_eq!(hex_part.len(), 40);
    assert!(
        hex_part
            .chars()
            .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character)),
        "raw token must be lowercase hex: {raw}"
    );
}

fn lowercase_hex_sha256(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

#[laravel::test]
fn generate_api_token_produces_nrl_prefixed_secret_hash_and_prefix() {
    let (raw_a, hash_a, prefix_a) = api_token_service::generate_api_token();
    let (raw_b, hash_b, prefix_b) = api_token_service::generate_api_token();

    assert_ne!(raw_a, raw_b);
    assert_ne!(hash_a, hash_b);
    for (raw, hash, prefix) in [(&raw_a, &hash_a, &prefix_a), (&raw_b, &hash_b, &prefix_b)] {
        assert_raw_token_shape(raw);
        assert_eq!(hash.len(), 64);
        assert!(
            hash.chars()
                .all(|character| character.is_ascii_digit() || ('a'..='f').contains(&character))
        );
        let expected_hash = lowercase_hex_sha256(raw);
        assert_eq!(hash, &expected_hash);
        assert_eq!(hash, &api_token_service::hash_api_token(raw));
        assert_eq!(api_token_service::hash_api_token(&format!("  {raw}\n")), *hash);
        assert_eq!(prefix.len(), 12);
        assert_eq!(prefix.as_str(), &raw[..12]);
        assert!(raw.starts_with(prefix.as_str()));
    }
}

#[laravel::test]
async fn api_token_service_enforces_permissions_validation_and_lifecycle(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await.auth_user();
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await.auth_user();

    assert!(matches!(
        api_token_service::list_api_tokens(&editor).await,
        Err(AppError::Forbidden)
    ));
    assert!(matches!(
        api_token_service::create_api_token(&editor, CreateApiTokenRequest::default()).await,
        Err(AppError::Forbidden)
    ));
    let editor_target = laravel::str::uuid7();
    assert!(matches!(
        api_token_service::revoke_api_token(&editor, editor_target).await,
        Err(AppError::Forbidden)
    ));

    for invalid in [
        CreateApiTokenRequest {
            name: Some("   ".to_owned()),
            expires_in_days: None,
        },
        CreateApiTokenRequest {
            name: Some("x".repeat(101)),
            expires_in_days: None,
        },
        CreateApiTokenRequest {
            name: Some("Valid".to_owned()),
            expires_in_days: Some(0),
        },
        CreateApiTokenRequest {
            name: Some("Valid".to_owned()),
            expires_in_days: Some(366),
        },
    ] {
        assert!(matches!(
            api_token_service::create_api_token(&admin, invalid).await,
            Err(AppError::InvalidInput(_))
        ));
    }

    let created = api_token_service::create_api_token(
        &admin,
        CreateApiTokenRequest {
            name: Some("  Service token  ".to_owned()),
            expires_in_days: Some(7),
        },
    )
    .await
    .expect("service creates token");
    assert_raw_token_shape(&created.raw_token);
    assert_eq!(created.token.name, "Service token");
    assert_eq!(created.token.token_prefix.as_str(), &created.raw_token[..12]);
    assert_eq!(created.token.user_id, demo_id(DEMO_ADMIN_ID));
    assert_eq!(created.token.user_name.as_deref(), Some("Admin Nuralink"));
    assert_eq!(created.token.user_email.as_deref(), Some("admin@nuralink.test"));
    assert!(created.token.expires_at.is_some());
    assert!(!created.token.is_revoked);
    assert!(!created.token.is_expired);

    let listed = api_token_service::list_api_tokens(&admin).await.expect("lists tokens");
    assert_eq!(listed.tokens.len(), 2);
    let service_token = listed
        .tokens
        .iter()
        .find(|token| token.id == created.token.id)
        .expect("created token listed");
    assert_eq!(service_token.token_prefix, created.token.token_prefix);
    assert_eq!(service_token.user_id, demo_id(DEMO_ADMIN_ID));

    api_token_service::revoke_api_token(&admin, created.token.id)
        .await
        .expect("revokes token");
    let listed = api_token_service::list_api_tokens(&admin)
        .await
        .expect("lists after revoke");
    let revoked = listed
        .tokens
        .iter()
        .find(|token| token.id == created.token.id)
        .expect("revoked token listed");
    assert!(revoked.is_revoked);
    assert!(revoked.revoked_at.is_some());

    let missing = laravel::str::uuid7();
    assert!(matches!(
        api_token_service::revoke_api_token(&admin, missing).await,
        Err(AppError::ApiTokenNotFound)
    ));
    Ok(())
}

#[laravel::test]
async fn api_tokens_require_bearer_and_settings_permission(app: Application) -> laravel::Result<()> {
    let missing_id = laravel::str::uuid7();
    app.get("/api/v1/workspace/api-tokens")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post("/api/v1/workspace/api-tokens")
        .json(json!({ "name": "No auth" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.delete(format!("/api/v1/workspace/api-tokens/{missing_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "token-editor-bearer").await?;
    create_role(workspace_id, "token_users_only", "Token Users Only", &["users"]).await?;
    let users_member = create_member(
        workspace_id,
        "tokens.users@nuralink.test",
        "Tokens Users",
        "token_users_only",
        &[],
    )
    .await?;
    create_api_token(users_member.user.id, workspace_id, "token-users-bearer").await?;
    create_role(
        workspace_id,
        "token_settings_only",
        "Token Settings Only",
        &["settings"],
    )
    .await?;
    let settings_member = create_member(
        workspace_id,
        "tokens.settings@nuralink.test",
        "Tokens Settings",
        "token_settings_only",
        &[],
    )
    .await?;
    create_api_token(settings_member.user.id, workspace_id, "token-settings-bearer").await?;

    let demo_token_id: Uuid = db::query!("SELECT id FROM api_tokens WHERE name = 'Local demo token'")
        .select_one_as()
        .await?
        .expect("demo token id");

    for bearer in ["token-editor-bearer", "token-users-bearer"] {
        app.get("/api/v1/workspace/api-tokens")
            .token(bearer)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.post("/api/v1/workspace/api-tokens")
            .token(bearer)
            .json(json!({ "name": "Blocked" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
        app.delete(format!("/api/v1/workspace/api-tokens/{demo_token_id}"))
            .token(bearer)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }
    assert_eq!(stored_token(demo_token_id).await?.revoked_at, None);
    app.assert_database_count("api_tokens", 4).await;

    app.get("/api/v1/workspace/api-tokens")
        .token("token-settings-bearer")
        .await
        .assert_ok()
        .assert_json_count_at("tokens", 4);

    let (created_id, created) =
        create_token_via_api(&app, "token-settings-bearer", json!({ "name": "Settings Managed" })).await;
    assert_eq!(created["token"]["user_id"], settings_member.user.id.to_string());
    assert_eq!(created["token"]["user_name"], "Tokens Settings");
    assert_eq!(created["token"]["user_email"], "tokens.settings@nuralink.test");
    let created_raw = created["raw_token"].as_str().expect("raw token").to_owned();
    assert_raw_token_shape(&created_raw);

    app.delete(format!("/api/v1/workspace/api-tokens/{created_id}"))
        .token("token-settings-bearer")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert!(stored_token(created_id).await?.revoked_at.is_some());
    app.get("/api/v1/projects")
        .token(&created_raw)
        .await
        .assert_unauthorized();
    Ok(())
}

#[laravel::test]
async fn api_list_tokens_orders_newest_first_joins_users_flags_status_and_isolates_workspaces(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (first_id, first) = create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "First Token" })).await;
    let (second_id, second) = create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "Second Token" })).await;
    let (expired_id, _expired) = create_token_via_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Expired Token", "expires_in_days": 1 }),
    )
    .await;
    let (revoked_id, _revoked) = create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "Revoked Token" })).await;

    db::query!("UPDATE api_tokens SET created_at = now() - interval '5 hours' WHERE name = 'Local demo token'")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '3 hours' WHERE id = {first_id}")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '1 hour' WHERE id = {second_id}")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '2 hours' WHERE id = {expired_id}")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET created_at = now() - interval '4 hours' WHERE id = {revoked_id}")
        .update()
        .await?;
    db::query!("UPDATE api_tokens SET expires_at = now() - interval '1 minute' WHERE id = {expired_id}")
        .update()
        .await?;
    app.delete(format!("/api/v1/workspace/api-tokens/{revoked_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let listed = app.get("/api/v1/workspace/api-tokens").token(DEMO_API_TOKEN).await;
    listed
        .assert_ok()
        .assert_json_count_at("tokens", 5)
        .assert_json_path("tokens.0.id", second_id.to_string())
        .assert_json_path("tokens.0.name", "Second Token")
        .assert_json_path("tokens.0.user_id", DEMO_ADMIN_ID)
        .assert_json_path("tokens.0.user_name", "Admin Nuralink")
        .assert_json_path("tokens.0.user_email", "admin@nuralink.test")
        .assert_json_path("tokens.0.is_revoked", false)
        .assert_json_path("tokens.0.is_expired", false)
        .assert_json_missing_path("tokens.0.token_hash")
        .assert_json_missing_path("tokens.0.raw_token")
        .assert_json_path("tokens.1.id", expired_id.to_string())
        .assert_json_path("tokens.1.is_expired", true)
        .assert_json_path("tokens.1.is_revoked", false)
        .assert_json_path("tokens.2.id", first_id.to_string())
        .assert_json_path("tokens.3.id", revoked_id.to_string())
        .assert_json_path("tokens.3.is_revoked", true)
        .assert_json_path("tokens.3.is_expired", false)
        .assert_json_path("tokens.4.name", "Local demo token")
        .assert_json_path("tokens.4.token_prefix", "")
        .assert_json_path("tokens.4.user_id", DEMO_ADMIN_ID)
        .assert_json_path("tokens.4.user_name", "Admin Nuralink")
        .assert_json_path("tokens.4.is_revoked", false)
        .assert_json_path("tokens.4.is_expired", false);

    let second_raw = second["raw_token"].as_str().expect("second raw");
    let second_prefix = second["token"]["token_prefix"].as_str().expect("second prefix");
    assert_eq!(second_prefix.len(), 12);
    assert_eq!(second_prefix, &second_raw[..12]);

    let listed_json = listed.json();
    assert_eq!(listed_json["tokens"][0]["token_prefix"], second_prefix);
    assert!(listed_json["tokens"][0].get("expires_at").is_none_or(Value::is_null));
    assert!(listed_json["tokens"][0].get("revoked_at").is_none_or(Value::is_null));
    assert!(listed_json["tokens"][1]["expires_at"].is_string());
    assert!(listed_json["tokens"][3]["revoked_at"].is_string());

    let listed_text = listed.text();
    assert!(!listed_text.contains("token_hash"));
    assert!(!listed_text.contains(second_raw));
    let first_raw = first["raw_token"].as_str().expect("first raw");
    assert!(!listed_text.contains(first_raw));

    let other_workspace = create_workspace("Other Tokens", "other-tokens-list").await?;
    let other_admin = create_member(
        other_workspace,
        "other.tokens@nuralink.test",
        "Other Tokens",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-list-bearer").await?;
    let other_list = app.get("/api/v1/workspace/api-tokens").token("other-list-bearer").await;
    other_list
        .assert_ok()
        .assert_json_count_at("tokens", 1)
        .assert_json_path("tokens.0.name", "Test token")
        .assert_json_path("tokens.0.user_id", other_admin.user.id.to_string())
        .assert_json_path("tokens.0.user_name", "Other Tokens")
        .assert_json_path("tokens.0.user_email", "other.tokens@nuralink.test");
    assert!(!other_list.text().contains("Second Token"));
    assert!(!other_list.text().contains("Local demo token"));
    assert!(!other_list.text().contains(DEMO_WORKSPACE_ID));
    Ok(())
}

#[laravel::test]
async fn api_create_token_returns_raw_once_stores_only_hash_and_works_as_bearer(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let now_seconds = laravel::now().timestamp().as_second();

    let response = app
        .post("/api/v1/workspace/api-tokens")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "  Integration Token  ", "expires_in_days": 30 }))
        .await;
    response
        .assert_created()
        .assert_json_path("token.name", "Integration Token")
        .assert_json_path("token.user_id", DEMO_ADMIN_ID)
        .assert_json_path("token.user_name", "Admin Nuralink")
        .assert_json_path("token.user_email", "admin@nuralink.test")
        .assert_json_path("token.is_revoked", false)
        .assert_json_path("token.is_expired", false)
        .assert_json_missing_path("token.token_hash")
        .assert_json_missing_path("token.raw_token");

    let body = response.json();
    let raw = body["raw_token"].as_str().expect("raw token").to_owned();
    assert_raw_token_shape(&raw);
    let prefix = body["token"]["token_prefix"].as_str().expect("token prefix").to_owned();
    assert_eq!(prefix.len(), 12);
    assert_eq!(prefix.as_str(), &raw[..12]);

    let token_id = demo_id(body["token"]["id"].as_str().expect("token id"));
    let token_id_text = token_id.to_string();
    let created_at: Timestamp = body["token"]["created_at"]
        .as_str()
        .expect("created_at")
        .parse()
        .expect("valid created_at");
    let expires_at: Timestamp = body["token"]["expires_at"]
        .as_str()
        .expect("expires_at")
        .parse()
        .expect("valid expires_at");
    assert!((expires_at.as_second() - created_at.as_second() - 30 * 86_400).abs() <= 10);
    assert!((expires_at.as_second() - now_seconds - 30 * 86_400).abs() <= 15);

    let stored = stored_token(token_id).await?;
    assert_eq!(stored.user_id, demo_id(DEMO_ADMIN_ID));
    assert_eq!(stored.workspace_id, demo_id(DEMO_WORKSPACE_ID));
    assert_eq!(stored.name, "Integration Token");
    let expected_hash = api_token_service::hash_api_token(&raw);
    assert_eq!(stored.token_hash, expected_hash);
    assert_ne!(stored.token_hash, raw);
    assert_eq!(stored.token_hash.len(), 64);
    assert_eq!(stored.token_prefix, prefix);
    assert_eq!(stored.created_at, created_at);
    assert_eq!(stored.expires_at, Some(expires_at));
    assert_eq!(stored.revoked_at, None);
    assert_eq!(stored.last_used_at, None);

    let row_text: Option<String> =
        db::query!("SELECT row_to_json(t)::text AS row FROM api_tokens t WHERE t.id = {token_id}")
            .select_one_as()
            .await?;
    let row_text = row_text.expect("stored token row");
    assert!(!row_text.contains(&raw), "raw token must not be stored in any column");
    let create_text = response.text();
    assert!(!create_text.contains("token_hash"));
    assert!(!create_text.contains(&expected_hash));

    app.get("/api/v1/projects")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_count_at("projects", 3)
        .assert_json_path("projects.0.name", "Program Studi");
    app.get("/api/v1/workspace/settings")
        .token(&raw)
        .await
        .assert_ok()
        .assert_json_path("id", DEMO_WORKSPACE_ID);

    let after_use = stored_token(token_id).await?;
    assert!(after_use.last_used_at.is_some(), "bearer guard records last_used_at");

    let listed = app.get("/api/v1/workspace/api-tokens").token(DEMO_API_TOKEN).await;
    listed.assert_ok();
    let listed_json = listed.json();
    let listed_token = listed_json["tokens"]
        .as_array()
        .expect("tokens array")
        .iter()
        .find(|token| token["id"].as_str() == Some(token_id_text.as_str()))
        .expect("created token listed");
    assert_eq!(listed_token["token_prefix"], prefix.as_str());
    assert_eq!(listed_token["is_revoked"], false);
    assert!(listed_token["last_used_at"].is_string());

    let audit_response = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit_response.assert_ok();
    let audit_body = audit_response.json();
    let created_event = audit_body["events"]
        .as_array()
        .expect("events array")
        .iter()
        .find(|event| {
            event["action"] == "api_token_created" && event["target_id"].as_str() == Some(token_id_text.as_str())
        })
        .expect("api_token_created audit event");
    assert_eq!(created_event["target_type"], "api_token");
    assert_eq!(created_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(created_event["actor_name"], "Admin Nuralink");
    assert_eq!(created_event["metadata"]["name"], "Integration Token");
    assert_eq!(created_event["metadata"]["token_prefix"], "[REDACTED]");
    assert!(created_event["metadata"].get("token_hash").is_none());
    let audit_text = audit_response.text();
    assert!(!audit_text.contains(&raw));
    assert!(!audit_text.contains(&expected_hash));
    Ok(())
}

#[laravel::test]
async fn api_create_token_validates_name_expiry_payload_and_size_without_side_effects(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let long_ascii = "a".repeat(101);
    let long_unicode = "é".repeat(51);

    for (body, expected_message) in [
        (json!({}), "name is required"),
        (json!({ "name": "   " }), "name is required"),
        (
            json!({ "name": long_ascii }),
            "name may not be greater than 100 characters",
        ),
        (
            json!({ "name": long_unicode }),
            "name may not be greater than 100 characters",
        ),
    ] {
        app.post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT")
            .assert_json_path("message", expected_message);
    }

    for days in [0_i64, -1_i64, 366_i64] {
        app.post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .json(json!({ "name": "Valid", "expires_in_days": days }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT")
            .assert_json_path("message", "expires_in_days must be between 1 and 365");
    }

    for body in [
        json!({ "name": "Valid", "expires_in_days": "10" }),
        json!({ "name": "Valid", "expires_in_days": 1.5 }),
        json!({ "name": 123 }),
        json!([{ "name": "Valid" }]),
    ] {
        app.post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT")
            .assert_json_path("message", "invalid API token request payload");
    }

    for raw_body in ["{", "", "null"] {
        app.post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .header("content-type", "application/json")
            .body(raw_body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }

    let oversized = format!(r#"{{"name":"{}"}}"#, "a".repeat(8 * 1024));
    app.post("/api/v1/workspace/api-tokens")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT")
        .assert_json_path("message", "invalid API token request payload");

    app.assert_database_count("api_tokens", 1).await;
    app.assert_database_count("audit_events", 0).await;

    let max_ascii = "b".repeat(100);
    let max_unicode = "é".repeat(50);
    for name in [max_ascii.as_str(), max_unicode.as_str()] {
        app.post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .json(json!({ "name": name }))
            .await
            .assert_created()
            .assert_json_path("token.name", name);
    }
    app.assert_database_count("api_tokens", 3).await;
    Ok(())
}

#[laravel::test]
async fn api_create_token_handles_omitted_null_and_boundary_expiry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let now_seconds = laravel::now().timestamp().as_second();

    for body in [
        json!({ "name": "Omitted Expiry" }),
        json!({ "name": "Null Expiry", "expires_in_days": null }),
    ] {
        let response = app
            .post("/api/v1/workspace/api-tokens")
            .token(DEMO_API_TOKEN)
            .json(body)
            .await;
        response.assert_created();
        let payload = response.json();
        assert!(payload["token"].get("expires_at").is_none_or(Value::is_null));
        let token_id = demo_id(payload["token"]["id"].as_str().expect("token id"));
        assert_eq!(stored_token(token_id).await?.expires_at, None);
    }

    for days in [1_i64, 365_i64] {
        let (token_id, payload) = create_token_via_api(
            &app,
            DEMO_API_TOKEN,
            json!({ "name": format!("Expiry {days}"), "expires_in_days": days }),
        )
        .await;
        let expires_at: Timestamp = payload["token"]["expires_at"]
            .as_str()
            .expect("expires_at")
            .parse()
            .expect("valid expires_at");
        let expected = days * 86_400;
        assert!(
            (expires_at.as_second() - now_seconds - expected).abs() <= 15,
            "unexpected expiry delta for {days} days"
        );
        assert_eq!(stored_token(token_id).await?.expires_at, Some(expires_at));
    }
    Ok(())
}

#[laravel::test]
async fn api_revoke_token_is_scoped_idempotent_and_invalidates_bearer(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (token_id, created) = create_token_via_api(&app, DEMO_API_TOKEN, json!({ "name": "Revoke Me" })).await;
    let token_id_text = token_id.to_string();
    let raw = created["raw_token"].as_str().expect("raw token").to_owned();

    app.get("/api/v1/projects").token(&raw).await.assert_ok();

    app.delete("/api/v1/workspace/api-tokens/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID")
        .assert_json_path("message", "Invalid identifier.");

    let missing = laravel::str::uuid7();
    app.delete(format!("/api/v1/workspace/api-tokens/{missing}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "API token not found");

    let other_workspace = create_workspace("Other Revoke", "other-revoke").await?;
    let other_admin = create_member(
        other_workspace,
        "other.revoke@nuralink.test",
        "Other Revoke",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-revoke-bearer").await?;
    let (foreign_id, foreign) =
        create_token_via_api(&app, "other-revoke-bearer", json!({ "name": "Foreign Token" })).await;
    let foreign_raw = foreign["raw_token"].as_str().expect("foreign raw").to_owned();

    app.delete(format!("/api/v1/workspace/api-tokens/{foreign_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND")
        .assert_json_path("message", "API token not found");
    assert_eq!(stored_token(foreign_id).await?.revoked_at, None);
    app.get("/api/v1/projects").token(&foreign_raw).await.assert_ok();

    app.delete(format!("/api/v1/workspace/api-tokens/{token_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    let first_revoked_at = stored_token(token_id).await?.revoked_at.expect("revoked_at set");

    let listed = app.get("/api/v1/workspace/api-tokens").token(DEMO_API_TOKEN).await;
    listed.assert_ok();
    let listed_json = listed.json();
    let listed_token = listed_json["tokens"]
        .as_array()
        .expect("tokens array")
        .iter()
        .find(|token| token["id"].as_str() == Some(token_id_text.as_str()))
        .expect("revoked token listed");
    assert_eq!(listed_token["is_revoked"], true);
    assert!(listed_token["revoked_at"].is_string());

    app.get("/api/v1/projects").token(&raw).await.assert_unauthorized();
    app.get("/api/v1/workspace/api-tokens")
        .token(&raw)
        .await
        .assert_unauthorized();

    let audit_response = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit_response.assert_ok();
    let audit_body = audit_response.json();
    let revoked_events: Vec<&Value> = audit_body["events"]
        .as_array()
        .expect("events array")
        .iter()
        .filter(|event| {
            event["action"] == "api_token_revoked" && event["target_id"].as_str() == Some(token_id_text.as_str())
        })
        .collect();
    assert_eq!(revoked_events.len(), 1);
    assert_eq!(revoked_events[0]["target_type"], "api_token");
    assert_eq!(revoked_events[0]["user_id"], DEMO_ADMIN_ID);
    assert_eq!(revoked_events[0]["metadata"], json!({ "name": "Revoke Me" }));
    assert!(!audit_response.text().contains(&raw));

    app.delete(format!("/api/v1/workspace/api-tokens/{token_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok" }));
    assert_eq!(stored_token(token_id).await?.revoked_at, Some(first_revoked_at));
    let listed_again = app.get("/api/v1/workspace/api-tokens").token(DEMO_API_TOKEN).await;
    listed_again.assert_ok();
    let listed_again_json = listed_again.json();
    let listed_again_token = listed_again_json["tokens"]
        .as_array()
        .expect("tokens array")
        .iter()
        .find(|token| token["id"].as_str() == Some(token_id_text.as_str()))
        .expect("token still listed after repeated revoke");
    assert_eq!(listed_again_token["is_revoked"], true);
    Ok(())
}

#[laravel::test]
async fn expired_token_is_listed_as_expired_and_rejected_by_bearer_guard(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let (token_id, created) = create_token_via_api(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": "Expiring Token", "expires_in_days": 1 }),
    )
    .await;
    let token_id_text = token_id.to_string();
    let raw = created["raw_token"].as_str().expect("raw token").to_owned();

    db::query!("UPDATE api_tokens SET expires_at = now() - interval '1 second' WHERE id = {token_id}")
        .update()
        .await?;

    let listed = app.get("/api/v1/workspace/api-tokens").token(DEMO_API_TOKEN).await;
    listed.assert_ok();
    let listed_json = listed.json();
    let expired = listed_json["tokens"]
        .as_array()
        .expect("tokens array")
        .iter()
        .find(|token| token["id"].as_str() == Some(token_id_text.as_str()))
        .expect("expired token listed");
    assert_eq!(expired["is_expired"], true);
    assert_eq!(expired["is_revoked"], false);
    assert!(expired["expires_at"].is_string());

    app.get("/api/v1/projects").token(&raw).await.assert_unauthorized();
    app.get("/api/v1/workspace/api-tokens")
        .token(&raw)
        .await
        .assert_unauthorized();
    assert_eq!(stored_token(token_id).await?.last_used_at, None);

    db::query!("UPDATE api_tokens SET expires_at = now() + interval '1 hour' WHERE id = {token_id}")
        .update()
        .await?;
    app.get("/api/v1/projects").token(&raw).await.assert_ok();
    assert!(stored_token(token_id).await?.last_used_at.is_some());
    Ok(())
}
