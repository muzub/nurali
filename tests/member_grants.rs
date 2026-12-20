mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, demo_id, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("timestamp")
}

async fn post_grant(app: &Application, token: &str, body: Value) -> laravel::testing::TestResponse {
    app.post("/api/v1/workspace/member-grants")
        .token(token)
        .json(body)
        .await
}

#[laravel::test]
async fn member_grants_enforce_permissions_validation_and_audit(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-09T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);

    let member = create_member(
        workspace_id,
        "grant.member@example.test",
        "Grant Member",
        "content_editor",
        &[project_id],
    )
    .await?;
    create_api_token(member.user.id, workspace_id, "grant-member-token").await?;
    let member_id = member.user.id.to_string();

    // Auth and permission gates.
    app.get("/api/v1/workspace/member-grants")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/api/v1/workspace/member-grants")
        .token("grant-member-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    post_grant(
        &app,
        "grant-member-token",
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": [] }),
    )
    .await
    .assert_forbidden();
    let random_grant = Uuid::parse_str("00000000-0000-7000-8000-000000000888").expect("uuid");
    app.delete(format!("/api/v1/workspace/member-grants/{random_grant}"))
        .token("grant-member-token")
        .await
        .assert_forbidden();

    // Query validation and body limits.
    app.get("/api/v1/workspace/member-grants?member_id=bad")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_MEMBER");
    app.get("/api/v1/workspace/member-grants?member_id=00000000-0000-0000-0000-000000000000")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("grants", json!([]));
    app.post("/api/v1/workspace/member-grants")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    app.post("/api/v1/workspace/member-grants")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body(" ".repeat(32 * 1024 + 1))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
    post_grant(&app, DEMO_API_TOKEN, json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_MEMBER");
    post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({ "member_id": "00000000-0000-0000-0000-000000000000", "department_code": "X" }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_MEMBER");
    post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({ "member_id": random_grant, "department_code": "X" }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_MEMBER");

    // Grant field validation.
    let too_many_keys: Vec<String> = (0..51).map(|index| format!("svc-{index}")).collect();
    let invalid_payloads: Vec<Value> = vec![
        json!({ "member_id": member_id, "department_code": "   ", "service_keys": [] }),
        json!({ "member_id": member_id, "department_code": "x".repeat(161), "service_keys": [] }),
        json!({ "member_id": member_id, "department_code": "Teknik\nSipil", "service_keys": [] }),
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": ["sample", " sample "] }),
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": ["  "] }),
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": ["x".repeat(121)] }),
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": ["a\tb"] }),
        json!({ "member_id": member_id, "department_code": "Teknik", "service_keys": too_many_keys }),
    ];
    for payload in invalid_payloads {
        post_grant(&app, DEMO_API_TOKEN, payload)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "MEMBER_GRANT_INVALID");
    }
    let count: Option<i64> =
        db::query!("SELECT count(*) AS total FROM member_service_grants WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(count.unwrap_or(0), 0);

    // Create grant with trimmed department and keys, preserving order.
    let created = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({
            "member_id": member_id,
            "department_code": "  Teknik Sipil  ",
            "service_keys": ["  sample ", "Surat", "surat"]
        }),
    )
    .await;
    created
        .assert_ok()
        .assert_json_path("member_id", member_id.as_str())
        .assert_json_path("member_name", "Grant Member")
        .assert_json_path("member_email", "grant.member@example.test")
        .assert_json_path("department_code", "Teknik Sipil")
        .assert_json_path("service_keys", json!(["sample", "Surat", "surat"]))
        .assert_json_path("revoked_at", Value::Null);
    let payload = created.json();
    let grant_id = payload["id"].as_str().expect("grant id").to_owned();
    assert!(Uuid::parse_str(&grant_id).is_ok());
    assert!(payload["created_at"].is_string());

    // Audit saved event recorded in the same flow.
    let saved_audits: Option<i64> = db::query!(
        "SELECT count(*) AS total FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'member_service_grant_saved' AND target_id = {grant_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(saved_audits.unwrap_or(0), 1);

    // Upsert same member + department replaces keys and keeps row/id.
    let updated = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({ "member_id": member_id, "department_code": "Teknik Sipil", "service_keys": [] }),
    )
    .await;
    updated
        .assert_ok()
        .assert_json_path("id", grant_id.as_str())
        .assert_json_path("service_keys", json!([]));
    let rows: Option<i64> = db::query!(
        "SELECT count(*) AS total FROM member_service_grants WHERE workspace_id = {workspace_id} AND member_id = {member.user.id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(rows.unwrap_or(0), 1);

    // Revoke -> 204, appears in list with revoked_at, second revoke 404.
    app.delete(format!("/api/v1/workspace/member-grants/{grant_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(204);
    app.delete(format!("/api/v1/workspace/member-grants/{grant_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.delete("/api/v1/workspace/member-grants/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let revoked_audits: Option<i64> = db::query!(
        "SELECT count(*) AS total FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'member_service_grant_revoked' AND target_id = {grant_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(revoked_audits.unwrap_or(0), 1);

    let listed = app
        .get(format!("/api/v1/workspace/member-grants?member_id={member_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    listed.assert_ok();
    let grants = listed.json()["grants"].as_array().expect("grants").clone();
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0]["id"], grant_id.as_str());
    assert!(grants[0]["revoked_at"].is_string());

    // Re-granting after revoke clears revocation on the same row.
    app.travel_to(ts("2026-06-09T10:05:00Z"));
    let regranted = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({
            "member_id": member_id,
            "department_code": "Teknik Sipil",
            "service_keys": ["Surat"]
        }),
    )
    .await;
    regranted
        .assert_ok()
        .assert_json_path("id", grant_id.as_str())
        .assert_json_path("service_keys", json!(["Surat"]))
        .assert_json_path("revoked_at", Value::Null);

    Ok(())
}

#[laravel::test]
async fn member_grants_list_order_and_member_filter(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-09T11:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let member_a = create_member(
        workspace_id,
        "grant.a@example.test",
        "Grant A",
        "content_editor",
        &[project_id],
    )
    .await?;
    let member_b = create_member(
        workspace_id,
        "grant.b@example.test",
        "Grant B",
        "content_editor",
        &[project_id],
    )
    .await?;

    let first = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({
            "member_id": member_a.user.id.to_string(),
            "department_code": "Keuangan",
            "service_keys": ["kp4"]
        }),
    )
    .await;
    first.assert_ok();
    let first_id = first.json()["id"].as_str().expect("first id").to_owned();
    let first_uuid = Uuid::parse_str(&first_id).expect("uuid");
    db::query!(
        "UPDATE member_service_grants SET created_at = '2026-06-09T11:00:00Z'::timestamptz WHERE id = {first_uuid}"
    )
    .update()
    .await?;

    app.travel_to(ts("2026-06-09T11:05:00Z"));
    let second = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({
            "member_id": member_b.user.id.to_string(),
            "department_code": "Akademik",
            "service_keys": []
        }),
    )
    .await;
    second.assert_ok();
    let second_id = second.json()["id"].as_str().expect("second id").to_owned();
    let second_uuid = Uuid::parse_str(&second_id).expect("uuid");
    db::query!(
        "UPDATE member_service_grants SET created_at = '2026-06-09T11:05:00Z'::timestamptz WHERE id = {second_uuid}"
    )
    .update()
    .await?;

    app.travel_to(ts("2026-06-09T11:10:00Z"));
    let third = post_grant(
        &app,
        DEMO_API_TOKEN,
        json!({
            "member_id": member_a.user.id.to_string(),
            "department_code": "Umum",
            "service_keys": ["umum"]
        }),
    )
    .await;
    third.assert_ok();
    let third_id = third.json()["id"].as_str().expect("third id").to_owned();
    let third_uuid = Uuid::parse_str(&third_id).expect("uuid");
    db::query!(
        "UPDATE member_service_grants SET created_at = '2026-06-09T11:10:00Z'::timestamptz WHERE id = {third_uuid}"
    )
    .update()
    .await?;

    // Newest first across all members.
    let all = app.get("/api/v1/workspace/member-grants").token(DEMO_API_TOKEN).await;
    all.assert_ok();
    let ids: Vec<String> = all.json()["grants"]
        .as_array()
        .expect("grants")
        .iter()
        .map(|grant| grant["id"].as_str().expect("id").to_owned())
        .collect();
    assert_eq!(ids, vec![third_id.clone(), second_id.clone(), first_id.clone()]);

    // Filter by member A returns A's two latest grants.
    let filtered = app
        .get(format!(
            "/api/v1/workspace/member-grants?member_id={}",
            member_a.user.id
        ))
        .token(DEMO_API_TOKEN)
        .await;
    filtered.assert_ok();
    let filtered_ids: Vec<String> = filtered.json()["grants"]
        .as_array()
        .expect("grants")
        .iter()
        .map(|grant| grant["id"].as_str().expect("id").to_owned())
        .collect();
    assert_eq!(filtered_ids, vec![third_id, first_id]);

    Ok(())
}
