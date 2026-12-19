mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::governance::validate_export_limits;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;
use sha2::{Digest, Sha256};
use support::{create_api_token, create_member, demo_id, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

#[test]
fn snapshot_export_limits_match_fixture() {
    assert!(validate_export_limits(50_000, 33_554_432));
    // GOVERNANCE-SNAPSHOTS-007: row ceiling exceeded.
    assert!(!validate_export_limits(50_001, 0));
    assert!(!validate_export_limits(1, 33_554_433));
}

#[laravel::test]
async fn governance_snapshots_status_trigger_download_and_exports(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T03:04:05Z"));
    let super_admin = create_member(
        demo_id(DEMO_WORKSPACE_ID),
        "super.snapshot@example.test",
        "Super Snapshot",
        "super_admin",
        &[demo_id(DEMO_PROJECT_PRODI_ID)],
    )
    .await?;
    create_api_token(super_admin.user.id, demo_id(DEMO_WORKSPACE_ID), "super-snapshot-token").await?;
    let prefix: String = demo_id(DEMO_WORKSPACE_ID).to_string().chars().take(8).collect();

    // GOVERNANCE-SNAPSHOTS-009: unauthenticated status -> 401.
    app.get("/api/v1/governance/snapshots/status")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // GOVERNANCE-SNAPSHOTS-001: empty status.
    let status = app
        .get("/api/v1/governance/snapshots/status")
        .token(DEMO_API_TOKEN)
        .await;
    status
        .assert_ok()
        .assert_json_path("database_engine", "PostgreSQL 16")
        .assert_json_path("scheduled_enabled", false)
        .assert_json_path("schedule_cron", "Not configured")
        .assert_json_path("backup_retention_days", 0)
        .assert_json_path("health", "manual_only")
        .assert_json_path("recent_snapshots", json!([]));
    let zero: Timestamp = status.json()["next_scheduled_at"]
        .as_str()
        .expect("next_scheduled_at")
        .parse()
        .expect("timestamp");
    assert_eq!(zero.as_second(), 0);
    assert!(status.json().get("last_snapshot_at").is_none());

    // Admin cannot trigger/download/export snapshots.
    app.post("/api/v1/governance/snapshots/trigger")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/governance/snapshots/export-sql")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/governance/snapshots/export-json")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Manual default uses SQL (GOVERNANCE-SNAPSHOTS-003) and works even with an empty body.
    let sql_meta = app
        .post("/api/v1/governance/snapshots/trigger")
        .token("super-snapshot-token")
        .await;
    sql_meta
        .assert_ok()
        .assert_json_path("kind", "manual")
        .assert_json_path("format", "sql")
        .assert_json_path("status", "completed")
        .assert_json_path("creator_name", "Super Snapshot")
        .assert_json_path("created_by", super_admin.user.id.to_string())
        .assert_json_path("table_count", 24);
    let sql_json = sql_meta.json();
    let sql_id = sql_json["id"].as_str().expect("sql id").to_owned();
    let sql_filename = sql_json["filename"].as_str().expect("sql filename").to_owned();
    assert!(sql_filename.starts_with(&format!("tautan_backup_{prefix}_")));
    assert!(sql_filename.ends_with(".sql"));
    assert_eq!(sql_json["sha256"].as_str().map(str::len), Some(64));
    assert!(sql_json["size_bytes"].as_i64().unwrap_or(0) > 0);
    assert!(sql_json["record_count"].as_i64().unwrap_or(0) > 0);
    assert!(!sql_meta.text().contains("INSERT INTO"));

    // Case-insensitive format JSON (GOVERNANCE-SNAPSHOTS-002).
    app.travel_to(ts("2026-06-01T03:04:06Z"));
    let json_meta = app
        .post("/api/v1/governance/snapshots/trigger")
        .token("super-snapshot-token")
        .json(json!({ "kind": " JSON " }))
        .await;
    json_meta
        .assert_ok()
        .assert_json_path("kind", "json")
        .assert_json_path("format", "json")
        .assert_json_path("status", "completed");
    let json_json = json_meta.json();
    let json_id = json_json["id"].as_str().expect("json id").to_owned();
    let json_filename = json_json["filename"].as_str().expect("json filename").to_owned();
    assert!(json_filename.starts_with(&format!("tautan_snapshot_{prefix}_")));
    assert!(json_filename.ends_with(".json"));

    // Malformed trigger JSON is ignored and creates a manual SQL snapshot.
    app.travel_to(ts("2026-06-01T03:04:07Z"));
    app.post("/api/v1/governance/snapshots/trigger")
        .token("super-snapshot-token")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_ok()
        .assert_json_path("kind", "manual")
        .assert_json_path("format", "sql");

    // Status lists recent snapshots newest first, metadata only.
    let status = app
        .get("/api/v1/governance/snapshots/status")
        .token(DEMO_API_TOKEN)
        .await;
    status.assert_ok();
    let status_json = status.json();
    let recent = status_json["recent_snapshots"].as_array().expect("recent");
    assert_eq!(recent.len(), 3);
    assert_eq!(recent[0]["format"], "sql");
    assert_eq!(recent[1]["id"], json_id);
    assert_eq!(recent[2]["id"], sql_id);
    assert_eq!(status_json["last_snapshot_meta"]["id"], recent[0]["id"]);
    assert!(status_json["last_snapshot_at"].as_str().is_some());
    assert!(!status.text().contains("payload_enc"));

    // Download JSON snapshot: attachment, verified checksum, decrypted payload.
    let json_download = app
        .get(format!("/api/v1/governance/snapshots/{json_id}/download"))
        .token("super-snapshot-token")
        .await;
    json_download
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let json_disposition = json_download.header("content-disposition").unwrap_or("");
    assert!(json_disposition.contains("attachment"));
    assert!(json_disposition.contains(&json_filename));
    let json_bytes = json_download.bytes().to_vec();
    assert_eq!(
        hex::encode(Sha256::digest(&json_bytes)),
        json_json["sha256"].as_str().unwrap_or("")
    );
    assert_eq!(
        i64::try_from(json_bytes.len()).unwrap_or(0),
        json_json["size_bytes"].as_i64().unwrap_or(-1)
    );
    let snapshot_doc: serde_json::Value = serde_json::from_slice(&json_bytes)?;
    assert_eq!(snapshot_doc["metadata"]["schema_version"], 1);
    assert_eq!(snapshot_doc["metadata"]["scope"], "workspace_database_data");
    assert_eq!(
        snapshot_doc["metadata"]["workspace_id"],
        demo_id(DEMO_WORKSPACE_ID).to_string()
    );
    assert_eq!(snapshot_doc["workspace"]["id"], demo_id(DEMO_WORKSPACE_ID).to_string());
    assert!(
        snapshot_doc["tables"]["projects"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
    assert_eq!(snapshot_doc["projects"], snapshot_doc["tables"]["projects"]);
    assert!(snapshot_doc.get("workspaces").is_none());

    // Download SQL snapshot: octet-stream attachment with SQL dump.
    let sql_download = app
        .get(format!("/api/v1/governance/snapshots/{sql_id}/download"))
        .token("super-snapshot-token")
        .await;
    sql_download
        .assert_ok()
        .assert_header("content-type", "application/octet-stream")
        .assert_header("cache-control", "private, no-store");
    let sql_bytes = sql_download.bytes().to_vec();
    assert_eq!(
        hex::encode(Sha256::digest(&sql_bytes)),
        sql_json["sha256"].as_str().unwrap_or("")
    );
    let sql_text = String::from_utf8(sql_bytes)?;
    assert!(sql_text.starts_with("-- Nuralink PostgreSQL 16 workspace dump\nBEGIN;"));
    assert!(sql_text.contains("INSERT INTO \"projects\""));
    assert!(sql_text.ends_with("COMMIT;\n"));

    // Stored payload is encrypted at rest.
    let payload_enc: Option<String> = db::query!("SELECT payload_enc FROM governance_snapshots WHERE id = {json_id}")
        .select_one_as::<String>()
        .await?;
    let payload_enc = payload_enc.expect("encrypted payload");
    assert!(!payload_enc.contains("workspace_database_data"));
    assert!(!payload_enc.contains("\"tables\""));

    // Download access rules.
    app.get(format!("/api/v1/governance/snapshots/{json_id}/download"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "SNAPSHOT_UNAVAILABLE");
    app.get("/api/v1/governance/snapshots/bad/download")
        .token("super-snapshot-token")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    app.get(format!("/api/v1/governance/snapshots/{}/download", Uuid::nil()))
        .token("super-snapshot-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "SNAPSHOT_UNAVAILABLE");
    app.get(format!("/api/v1/governance/snapshots/{json_id}/download"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // Direct exports are fresh attachments and do not add snapshot history.
    let export_json = app
        .get("/api/v1/governance/snapshots/export-json")
        .token("super-snapshot-token")
        .await;
    export_json
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header("cache-control", "private, no-store");
    let export_json_name = export_json.header("content-disposition").unwrap_or("");
    assert!(export_json_name.contains(&format!("tautan_snapshot_{prefix}_")));
    let exported: serde_json::Value = serde_json::from_slice(export_json.bytes())?;
    assert_eq!(exported["metadata"]["scope"], "workspace_database_data");
    let export_sql = app
        .get("/api/v1/governance/snapshots/export-sql")
        .token("super-snapshot-token")
        .await;
    export_sql.assert_ok().assert_header("content-type", "application/sql");
    let export_sql_name = export_sql.header("content-disposition").unwrap_or("");
    assert!(export_sql_name.contains(&format!("tautan_pg16_dump_{prefix}_")));
    assert!(String::from_utf8(export_sql.bytes().to_vec())?.contains("INSERT INTO \"projects\""));
    let status_after = app
        .get("/api/v1/governance/snapshots/status")
        .token("super-snapshot-token")
        .await;
    status_after.assert_ok();
    assert_eq!(
        status_after.json()["recent_snapshots"].as_array().map(Vec::len),
        Some(3)
    );

    Ok(())
}
