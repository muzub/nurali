mod support;

use app::auth::Principal;
use app::jobs::{ProcessExportJob, SendOutboxEmailJob};
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID,
    DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn minute_ts(prefix: &str, minute: u32) -> Timestamp {
    format!("{prefix}T00:{minute:02}:00Z")
        .parse::<Timestamp>()
        .expect("valid minute timestamp")
}

fn app_with_database_queue() -> Application {
    app::testing::configure()
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

struct ExportFixture {
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    requester_id: Uuid,
    status: &'static str,
    include_sensitive: bool,
    error_message: &'static str,
    expires_at: Timestamp,
    created_at: Timestamp,
    updated_at: Timestamp,
}

fn export_fixture(
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    requester_id: Uuid,
    status: &'static str,
    created_at: Timestamp,
) -> ExportFixture {
    ExportFixture {
        workspace_id,
        project_id,
        asset_id,
        requester_id,
        status,
        include_sensitive: false,
        error_message: "",
        expires_at: ts("2030-01-01T00:00:00Z"),
        created_at,
        updated_at: created_at,
    }
}

async fn insert_export_job(fixture: ExportFixture) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let ExportFixture {
        workspace_id,
        project_id,
        asset_id,
        requester_id,
        status,
        include_sensitive,
        error_message,
        expires_at,
        created_at,
        updated_at,
    } = fixture;
    let format = "csv";
    let download_token = format!("dl_secret_{}", id.to_string().replace('-', ""));
    let storage_path = "";
    let file_name = "secret-export-file-name.csv";
    let file_size = 0_i64;
    let row_count = 0_i32;
    db::query!(
        "INSERT INTO export_jobs
         (id, workspace_id, project_id, asset_id, requester_id, format, status, download_token, storage_path,
          file_name, file_size, row_count, error_message, expires_at, created_at, updated_at, include_sensitive)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {requester_id}, {format}, {status},
                 {download_token}, {storage_path}, {file_name}, {file_size}, {row_count}, {error_message},
                 {expires_at}, {created_at}, {updated_at}, {include_sensitive})"
    )
    .insert()
    .await?;
    Ok(id)
}

struct EmailFixture {
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    status: &'static str,
    attempts: i32,
    last_error: Option<String>,
    sent_at: Option<Timestamp>,
    created_at: Timestamp,
    updated_at: Timestamp,
}

fn email_fixture(
    workspace_id: Uuid,
    sender_user_id: Option<Uuid>,
    status: &'static str,
    created_at: Timestamp,
) -> EmailFixture {
    EmailFixture {
        workspace_id,
        sender_user_id,
        status,
        attempts: 0,
        last_error: None,
        sent_at: None,
        created_at,
        updated_at: created_at,
    }
}

async fn insert_email_job(fixture: EmailFixture) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let EmailFixture {
        workspace_id,
        sender_user_id,
        status,
        attempts,
        last_error,
        sent_at,
        created_at,
        updated_at,
    } = fixture;
    let purpose = "system";
    let recipient = "secret-recipient@example.test";
    let subject = "Top Secret Subject Line";
    let body_html = "<p>Top secret body html</p>";
    let body_text = "Top secret body text";
    db::query!(
        "INSERT INTO email_outbox
         (id, workspace_id, sender_user_id, purpose, recipient, subject, body_html, body_text,
          status, attempts, last_error, created_at, updated_at, sent_at)
         VALUES ({id}, {workspace_id}, {sender_user_id}, {purpose}, {recipient}, {subject}, {body_html},
                 {body_text}, {status}, {attempts}, {last_error}, {created_at}, {updated_at}, {sent_at})"
    )
    .insert()
    .await?;
    Ok(id)
}

async fn insert_asset(
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    owner_id: Uuid,
    deleted: bool,
    title: &str,
) -> laravel::Result<Uuid> {
    let id = laravel::str::uuid7();
    let deleted_at = if deleted {
        Some(laravel::now().timestamp())
    } else {
        None
    };
    db::query!(
        "INSERT INTO assets
         (id, workspace_id, project_id, owner_id, type, title, slug, status, created_at, updated_at, deleted_at)
         VALUES ({id}, {workspace_id}, {project_id}, {owner_id}, 'page', {title}, '', 'Draft',
                 clock_timestamp(), clock_timestamp(), {deleted_at})"
    )
    .insert()
    .await?;
    Ok(id)
}

async fn member_with_token(
    workspace_id: Uuid,
    email: &str,
    name: &str,
    role_id: &str,
    projects: &[Uuid],
    token: &str,
) -> laravel::Result<Principal> {
    let member = create_member(workspace_id, email, name, role_id, projects).await?;
    create_api_token(member.user.id, workspace_id, token).await?;
    Ok(member)
}

fn find_item(page: &Value, id: Uuid) -> &Value {
    page["items"]
        .as_array()
        .expect("items array")
        .iter()
        .find(|item| item["id"] == json!(id.to_string()))
        .unwrap_or_else(|| panic!("job {id} missing from page"))
}

fn ids_of(page: &Value) -> Vec<String> {
    page["items"]
        .as_array()
        .expect("items array")
        .iter()
        .map(|item| item["id"].as_str().expect("job id string").to_owned())
        .collect()
}

fn ids_strings(ids: &[Uuid]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

fn assert_omitted(item: &Value, keys: &[&str]) {
    for key in keys {
        assert!(item.get(*key).is_none(), "field {key} must be omitted: {item}");
    }
}

fn assert_no_secrets(text: &str) {
    for secret in [
        "secret-recipient@example.test",
        "Top Secret Subject Line",
        "Top secret body html",
        "Top secret body text",
        "smtp raw secret error",
        "secret-export-file-name.csv",
        "dl_secret_",
        "RAW_SENSITIVE_EXPORT_FAILURE_DETAIL",
        "RAW_SECRET_FAILURE",
        "raw secret failure detail",
    ] {
        assert!(!text.contains(secret), "response leaked secret {secret:?}");
    }
}

fn base64_url(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    for chunk in input.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let combined = (first << 16) | (second << 8) | third;
        output.push(ALPHABET[((combined >> 18) & 63) as usize] as char);
        output.push(ALPHABET[((combined >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[((combined >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[(combined & 63) as usize] as char);
        }
    }
    output
}

#[derive(db::FromRow)]
struct AuditRow {
    action: String,
    target_type: String,
    target_id: String,
    metadata: String,
}

async fn audit_rows() -> laravel::Result<Vec<AuditRow>> {
    db::query!(
        "SELECT action, target_type, target_id, metadata::text AS metadata
         FROM audit_events
         ORDER BY created_at ASC, id ASC"
    )
    .select_as::<AuditRow>()
    .await
}

#[derive(db::FromRow)]
struct ExportStateRow {
    status: String,
    error_message: String,
    expires_at: Timestamp,
    updated_at: Timestamp,
}

async fn load_export_state(job_id: Uuid) -> laravel::Result<Option<ExportStateRow>> {
    db::query!("SELECT status, error_message, expires_at, updated_at FROM export_jobs WHERE id = {job_id}")
        .select_one_as::<ExportStateRow>()
        .await
}

#[derive(db::FromRow)]
struct EmailStateRow {
    status: String,
    attempts: i32,
    last_error: Option<String>,
    sent_at: Option<Timestamp>,
    updated_at: Timestamp,
}

async fn load_email_state(outbox_id: Uuid) -> laravel::Result<Option<EmailStateRow>> {
    db::query!("SELECT status, attempts, last_error, sent_at, updated_at FROM email_outbox WHERE id = {outbox_id}")
        .select_one_as::<EmailStateRow>()
        .await
}

#[derive(db::FromRow)]
struct QueuePayloadRow {
    payload: String,
}

async fn queue_payloads() -> laravel::Result<Vec<String>> {
    let rows: Vec<QueuePayloadRow> = db::query!("SELECT payload FROM jobs")
        .select_as::<QueuePayloadRow>()
        .await?;
    Ok(rows.into_iter().map(|row| row.payload).collect())
}

#[laravel::test]
async fn api_job_center_requires_auth_and_monitor_permission(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let job_id = laravel::str::uuid7();

    app.get("/api/v1/operation-jobs")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get(format!("/api/v1/operation-jobs/export/{job_id}"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.post(format!("/api/v1/operation-jobs/export/{job_id}/cancel"))
        .json(json!({}))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    let staff = member_with_token(
        workspace_id,
        "jc.staff@nuralink.test",
        "JC Staff",
        "field_staff",
        &[],
        "staff-jc-token",
    )
    .await?;
    assert_eq!(staff.auth_user().permissions, vec!["checkin".to_owned()]);

    app.get("/api/v1/operation-jobs")
        .token("staff-jc-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/operation-jobs/export/{job_id}"))
        .token("staff-jc-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/operation-jobs/export/{job_id}/cancel"))
        .token("staff-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    create_api_token(editor.user.id, workspace_id, "editor-jc-token").await?;
    app.get("/api/v1/operation-jobs")
        .token("editor-jc-token")
        .await
        .assert_ok()
        .assert_json_path("items", json!([]))
        .assert_json_path("sheets_jobs_available", false);

    Ok(())
}

#[laravel::test]
async fn api_job_center_validates_filters_and_paginates_across_kinds(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let asset_prodi = insert_asset(workspace_id, Some(prodi), admin_id, false, "Filter Prodi").await?;
    let asset_kemahasiswaan = insert_asset(
        workspace_id,
        Some(kemahasiswaan),
        admin_id,
        false,
        "Filter Kemahasiswaan",
    )
    .await?;
    let asset_none = insert_asset(workspace_id, None, admin_id, false, "Filter None").await?;

    struct ExpectedJob {
        id: Uuid,
        kind: &'static str,
        created_at: Timestamp,
        status: String,
        project_id: Option<Uuid>,
    }
    let mut expected: Vec<ExpectedJob> = Vec::new();
    let statuses = ["completed", "failed", "queued", "processing"];
    for index in 0..26_u32 {
        let status = statuses[(index % 4) as usize];
        let minute = if index == 25 { 30 } else { index };
        let created_at = minute_ts("2026-03-01", minute);
        let project_id = if index % 5 == 0 {
            None
        } else if index % 2 == 0 {
            Some(prodi)
        } else {
            Some(kemahasiswaan)
        };
        let asset_id = match project_id {
            Some(id) if id == prodi => asset_prodi,
            Some(_) => asset_kemahasiswaan,
            None => asset_none,
        };
        let fixture = export_fixture(workspace_id, project_id, asset_id, admin_id, status, created_at);
        let id = insert_export_job(fixture).await?;
        expected.push(ExpectedJob {
            id,
            kind: "export",
            created_at,
            status: status.to_owned(),
            project_id,
        });
    }
    let email_statuses = ["pending", "sent", "failed", "cancelled"];
    for (index, status) in email_statuses.iter().enumerate() {
        let created_at = minute_ts("2026-03-01", 30 + index as u32);
        let fixture = email_fixture(workspace_id, Some(admin_id), status, created_at);
        let id = insert_email_job(fixture).await?;
        expected.push(ExpectedJob {
            id,
            kind: "email",
            created_at,
            status: (*status).to_owned(),
            project_id: None,
        });
    }
    expected
        .sort_by(|left, right| (right.created_at, right.kind, right.id).cmp(&(left.created_at, left.kind, left.id)));
    let expected_ids: Vec<String> = expected.iter().map(|job| job.id.to_string()).collect();
    assert_eq!(expected.len(), 30);
    // The export job at 00:30:00 and the email job at 00:30:00 verify kind tie-breaking.
    let tied: Vec<&ExpectedJob> = expected
        .iter()
        .filter(|job| job.created_at == minute_ts("2026-03-01", 30))
        .collect();
    assert_eq!(tied.len(), 2);
    assert_eq!(tied[0].kind, "export");
    assert_eq!(tied[1].kind, "email");

    let default_page = app.get("/api/v1/operation-jobs").token(DEMO_API_TOKEN).await;
    default_page
        .assert_ok()
        .assert_json_path("sheets_jobs_available", false)
        .assert_json_path_where("next_cursor", |cursor: String| !cursor.is_empty());
    let default_page = default_page.json();
    assert_eq!(default_page["items"].as_array().expect("items").len(), 25);
    assert_eq!(ids_of(&default_page), expected_ids[..25]);

    let full_page = app.get("/api/v1/operation-jobs?limit=50").token(DEMO_API_TOKEN).await;
    full_page.assert_ok();
    let full_page_json = full_page.json();
    assert_eq!(ids_of(&full_page_json), expected_ids);
    assert!(
        full_page_json.get("next_cursor").is_none(),
        "last page omits next_cursor"
    );
    assert_no_secrets(&full_page.text());

    let mut collected = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let mut url = String::from("/api/v1/operation-jobs?limit=2");
        if let Some(cursor) = &cursor {
            url.push_str("&cursor=");
            url.push_str(cursor);
        }
        let response = app.get(&url).token(DEMO_API_TOKEN).await;
        response.assert_ok();
        let page = response.json();
        let page_ids = ids_of(&page);
        let expected_slice = &expected_ids[collected.len()..collected.len() + page_ids.len()];
        assert_eq!(page_ids, expected_slice, "page {pages} order");
        collected.extend(page_ids);
        pages += 1;
        assert!(pages <= 20, "pagination did not terminate");
        match page.get("next_cursor").and_then(Value::as_str) {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }
    assert_eq!(pages, 15);
    assert_eq!(collected, expected_ids);

    let single = app.get("/api/v1/operation-jobs?limit=1").token(DEMO_API_TOKEN).await;
    single
        .assert_ok()
        .assert_json_path_where("next_cursor", |cursor: String| !cursor.is_empty());
    assert_eq!(ids_of(&single.json()), expected_ids[..1]);

    let filtered_ids = |predicate: &dyn Fn(&ExpectedJob) -> bool| -> Vec<String> {
        expected
            .iter()
            .filter(|job| predicate(job))
            .map(|job| job.id.to_string())
            .collect()
    };

    let exports = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    exports.assert_ok();
    assert_eq!(ids_of(&exports.json()), filtered_ids(&|job| job.kind == "export"));
    let emails = app
        .get("/api/v1/operation-jobs?kind=email&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    emails.assert_ok();
    assert_eq!(ids_of(&emails.json()), filtered_ids(&|job| job.kind == "email"));
    let suite = app
        .get("/api/v1/operation-jobs?kind=suite&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    suite.assert_ok().assert_json_path("items", json!([]));
    assert!(suite.json().get("next_cursor").is_none());
    let empty_kind = app
        .get("/api/v1/operation-jobs?kind=&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    empty_kind.assert_ok();
    assert_eq!(ids_of(&empty_kind.json()), expected_ids);

    let completed = app
        .get("/api/v1/operation-jobs?status=completed&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    completed.assert_ok();
    assert_eq!(
        ids_of(&completed.json()),
        filtered_ids(&|job| job.kind == "export" && job.status == "completed")
    );
    let sent = app
        .get("/api/v1/operation-jobs?status=sent&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    sent.assert_ok();
    assert_eq!(
        ids_of(&sent.json()),
        filtered_ids(&|job| job.kind == "email" && job.status == "sent")
    );
    let failed_export = app
        .get("/api/v1/operation-jobs?kind=export&status=failed&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    failed_export.assert_ok();
    assert_eq!(
        ids_of(&failed_export.json()),
        filtered_ids(&|job| job.kind == "export" && job.status == "failed")
    );
    let failed_all = app
        .get("/api/v1/operation-jobs?status=failed&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    failed_all.assert_ok();
    assert_eq!(ids_of(&failed_all.json()), filtered_ids(&|job| job.status == "failed"));
    let running = app
        .get("/api/v1/operation-jobs?kind=export&status=running&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    running.assert_ok();
    assert_eq!(
        ids_of(&running.json()),
        filtered_ids(&|job| job.kind == "export" && job.status == "processing")
    );
    let email_processing = app
        .get("/api/v1/operation-jobs?kind=email&status=processing&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    email_processing.assert_ok();
    assert_eq!(
        ids_of(&email_processing.json()),
        filtered_ids(&|job| job.kind == "email" && job.status == "pending")
    );
    let retry_wait = app
        .get("/api/v1/operation-jobs?status=retry_wait&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    retry_wait.assert_ok().assert_json_path("items", json!([]));

    let prodi_page = app
        .get(format!("/api/v1/operation-jobs?project_id={prodi}&limit=50"))
        .token(DEMO_API_TOKEN)
        .await;
    prodi_page.assert_ok();
    assert_eq!(
        ids_of(&prodi_page.json()),
        filtered_ids(&|job| job.project_id == Some(prodi))
    );
    let kemahasiswaan_page = app
        .get(format!("/api/v1/operation-jobs?project_id={kemahasiswaan}&limit=50"))
        .token(DEMO_API_TOKEN)
        .await;
    kemahasiswaan_page.assert_ok();
    assert_eq!(
        ids_of(&kemahasiswaan_page.json()),
        filtered_ids(&|job| job.project_id == Some(kemahasiswaan))
    );
    let zero_project = app
        .get("/api/v1/operation-jobs?project_id=00000000-0000-0000-0000-000000000000&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    zero_project.assert_ok();
    assert_eq!(ids_of(&zero_project.json()), expected_ids);
    let prodi_email = app
        .get(format!("/api/v1/operation-jobs?project_id={prodi}&kind=email&limit=50"))
        .token(DEMO_API_TOKEN)
        .await;
    prodi_email.assert_ok().assert_json_path("items", json!([]));

    let from = ts("2026-03-01T00:05:00Z");
    let until = ts("2026-03-01T00:10:00Z");
    let ranged = app
        .get("/api/v1/operation-jobs?from=2026-03-01T00:05:00Z&until=2026-03-01T00:10:00Z&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    ranged.assert_ok();
    assert_eq!(
        ids_of(&ranged.json()),
        filtered_ids(&|job| job.created_at >= from && job.created_at <= until)
    );
    let exact = app
        .get("/api/v1/operation-jobs?from=2026-03-01T00:30:00Z&until=2026-03-01T00:30:00Z&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    exact.assert_ok();
    assert_eq!(
        ids_of(&exact.json()),
        vec![tied[0].id.to_string(), tied[1].id.to_string()]
    );

    let after = ts("2026-03-01T00:20:00Z");
    let from_only = app
        .get("/api/v1/operation-jobs?from=2026-03-01T00:20:00Z&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    from_only.assert_ok();
    assert_eq!(ids_of(&from_only.json()), filtered_ids(&|job| job.created_at >= after));
    let before = ts("2026-03-01T00:03:00Z");
    let until_only = app
        .get("/api/v1/operation-jobs?until=2026-03-01T00:03:00Z&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    until_only.assert_ok();
    assert_eq!(
        ids_of(&until_only.json()),
        filtered_ids(&|job| job.created_at <= before)
    );

    let cursor_json = |value: Value| base64_url(value.to_string().as_bytes());
    let valid_cursor_base = base64_url(b"{}");
    let invalid_queries = vec![
        "limit=0".to_owned(),
        "limit=51".to_owned(),
        "limit=abc".to_owned(),
        "limit=1.5".to_owned(),
        "kind=all".to_owned(),
        "kind=bogus".to_owned(),
        "status=bogus".to_owned(),
        "status=all".to_owned(),
        "project_id=not-a-uuid".to_owned(),
        "from=not-a-date".to_owned(),
        "until=2026-13-99".to_owned(),
        "from=2026-03-02T00:00:00Z&until=2026-03-01T00:00:00Z".to_owned(),
        "cursor=not-base64!".to_owned(),
        format!("cursor={}", "a".repeat(513)),
        "cursor=a".to_owned(),
        format!("cursor={}", base64_url(b"not json")),
        format!("cursor={}", cursor_json(json!({}))),
        format!(
            "cursor={}",
            cursor_json(json!({
                "at": "1970-01-01T00:00:00Z",
                "kind": "export",
                "id": "01900000-0000-7000-8000-000000000011"
            }))
        ),
        format!(
            "cursor={}",
            cursor_json(json!({
                "at": "2026-01-01T00:00:00Z",
                "kind": "bogus",
                "id": "01900000-0000-7000-8000-000000000011"
            }))
        ),
        format!(
            "cursor={}",
            cursor_json(json!({
                "at": "2026-01-01T00:00:00Z",
                "kind": "export",
                "id": "00000000-0000-0000-0000-000000000000"
            }))
        ),
        format!("cursor={valid_cursor_base}="),
    ];
    for query in invalid_queries {
        let response = app
            .get(format!("/api/v1/operation-jobs?{query}"))
            .token(DEMO_API_TOKEN)
            .await;
        response
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT")
            .assert_json_path("message", "Invalid input.");
    }

    Ok(())
}

#[laravel::test]
async fn api_export_jobs_visibility_projection_and_detail_scope(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let editor_id = demo_id(DEMO_EDITOR_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let kemahasiswaan = demo_id(DEMO_PROJECT_KEMAHASISWAAN_ID);
    let arsip = demo_id(DEMO_PROJECT_ARSIP_ID);

    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    create_api_token(editor.user.id, workspace_id, "editor-jc-token").await?;
    let analyst = member_with_token(
        workspace_id,
        "jc.analyst@nuralink.test",
        "JC Analyst",
        "data_analyst",
        &[prodi],
        "analyst-jc-token",
    )
    .await?;
    create_role(workspace_id, "jc_exporter", "JC Exporter", &["export"]).await?;
    let exporter = member_with_token(
        workspace_id,
        "jc.exporter@nuralink.test",
        "JC Exporter",
        "jc_exporter",
        &[prodi],
        "exporter-jc-token",
    )
    .await?;
    let _other_admin = member_with_token(
        workspace_id,
        "jc.other.admin@nuralink.test",
        "JC Other Admin",
        "admin",
        &[],
        "other-admin-jc-token",
    )
    .await?;

    let asset_prodi = insert_asset(workspace_id, Some(prodi), admin_id, false, "Prodi Page").await?;
    let asset_kemahasiswaan =
        insert_asset(workspace_id, Some(kemahasiswaan), admin_id, false, "Kemahasiswaan Page").await?;
    let asset_archived = insert_asset(workspace_id, Some(arsip), admin_id, false, "Archived Project Page").await?;
    let asset_deleted = insert_asset(workspace_id, Some(prodi), admin_id, true, "Deleted Page").await?;
    let asset_no_project = insert_asset(workspace_id, None, admin_id, false, "No Project Page").await?;

    let mut fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        admin_id,
        "completed",
        minute_ts("2026-01-01", 1),
    );
    let exp_admin_completed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "queued",
        minute_ts("2026-01-01", 2),
    );
    let exp_analyst_queued = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 3),
    );
    fixture.error_message = "RAW_SENSITIVE_EXPORT_FAILURE_DETAIL";
    let exp_analyst_failed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 4),
    );
    fixture.include_sensitive = true;
    let exp_analyst_sensitive_failed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        exporter.user.id,
        "failed",
        minute_ts("2026-01-01", 5),
    );
    fixture.include_sensitive = true;
    let exp_exporter_sensitive_failed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        exporter.user.id,
        "failed",
        minute_ts("2026-01-01", 6),
    );
    let exp_exporter_failed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        admin_id,
        "queued",
        minute_ts("2026-01-01", 7),
    );
    let exp_admin_queued = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(arsip),
        asset_archived,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 8),
    );
    let exp_analyst_archived = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_deleted,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 9),
    );
    let exp_analyst_deleted = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        editor_id,
        "failed",
        minute_ts("2026-01-01", 10),
    );
    let exp_editor_failed = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(kemahasiswaan),
        asset_kemahasiswaan,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 11),
    );
    let exp_analyst_other_project = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        None,
        asset_no_project,
        analyst.user.id,
        "failed",
        minute_ts("2026-01-01", 12),
    );
    let exp_analyst_projectless = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "processing",
        minute_ts("2026-01-01", 13),
    );
    let exp_analyst_processing = insert_export_job(fixture).await?;

    let analyst_list = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token("analyst-jc-token")
        .await;
    analyst_list.assert_ok();
    assert_no_secrets(&analyst_list.text());
    let analyst_page = analyst_list.json();
    let mut analyst_ids = ids_of(&analyst_page);
    analyst_ids.sort();
    let mut expected_analyst_ids = ids_strings(&[
        exp_analyst_queued,
        exp_analyst_failed,
        exp_analyst_sensitive_failed,
        exp_analyst_processing,
        exp_analyst_projectless,
    ]);
    expected_analyst_ids.sort();
    assert_eq!(analyst_ids, expected_analyst_ids);
    assert_eq!(analyst_page["items"].as_array().expect("items").len(), 5);
    assert_eq!(
        find_item(&analyst_page, exp_analyst_queued)["actions"],
        json!(["cancel"])
    );
    assert_eq!(
        find_item(&analyst_page, exp_analyst_failed)["actions"],
        json!(["retry"])
    );
    assert_eq!(
        find_item(&analyst_page, exp_analyst_sensitive_failed)["actions"],
        json!(["retry"])
    );
    assert_eq!(
        find_item(&analyst_page, exp_analyst_processing)["actions"],
        json!(["cancel"])
    );
    assert_eq!(
        find_item(&analyst_page, exp_analyst_projectless)["actions"],
        json!(["retry"])
    );
    for hidden in [
        exp_admin_completed,
        exp_admin_queued,
        exp_analyst_archived,
        exp_analyst_deleted,
        exp_editor_failed,
        exp_analyst_other_project,
    ] {
        assert!(
            analyst_page["items"]
                .as_array()
                .expect("items")
                .iter()
                .all(|item| item["id"] != json!(hidden.to_string())),
            "hidden job {hidden} must not be listed"
        );
    }

    let exporter_list = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token("exporter-jc-token")
        .await;
    exporter_list.assert_ok();
    let exporter_page = exporter_list.json();
    assert_eq!(exporter_page["items"].as_array().expect("items").len(), 2);
    assert_eq!(
        find_item(&exporter_page, exp_exporter_sensitive_failed)["actions"],
        json!([])
    );
    assert_eq!(
        find_item(&exporter_page, exp_exporter_failed)["actions"],
        json!(["retry"])
    );

    let editor_list = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token("editor-jc-token")
        .await;
    editor_list.assert_ok().assert_json_path("items", json!([]));

    let admin_list = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    admin_list.assert_ok();
    assert_no_secrets(&admin_list.text());
    let admin_page = admin_list.json();
    let admin_items = admin_page["items"].as_array().expect("items");
    assert_eq!(admin_items.len(), 11);
    assert_eq!(find_item(&admin_page, exp_admin_queued)["actions"], json!(["cancel"]));
    assert_eq!(find_item(&admin_page, exp_admin_completed)["actions"], json!([]));
    assert_eq!(find_item(&admin_page, exp_analyst_queued)["actions"], json!([]));
    assert!(
        admin_items
            .iter()
            .all(|item| item["id"] != json!(exp_analyst_archived.to_string()))
    );
    assert!(
        admin_items
            .iter()
            .all(|item| item["id"] != json!(exp_analyst_deleted.to_string()))
    );

    let other_admin_list = app
        .get("/api/v1/operation-jobs?kind=export&limit=50")
        .token("other-admin-jc-token")
        .await;
    other_admin_list.assert_ok();
    let other_admin_page = other_admin_list.json();
    assert_eq!(other_admin_page["items"].as_array().expect("items").len(), 11);
    assert_eq!(
        find_item(&other_admin_page, exp_admin_queued)["actions"],
        json!([]),
        "admin cannot act on another requester's export job"
    );
    assert_eq!(find_item(&other_admin_page, exp_analyst_queued)["actions"], json!([]));

    let detail = app
        .get(format!("/api/v1/operation-jobs/export/{exp_analyst_failed}"))
        .token("analyst-jc-token")
        .await;
    detail.assert_ok();
    assert_no_secrets(&detail.text());
    let detail_json = detail.json();
    assert_eq!(detail_json["kind"], "export");
    assert_eq!(detail_json["id"], exp_analyst_failed.to_string());
    assert_eq!(detail_json["status"], "failed");
    assert_eq!(detail_json["project_id"], prodi.to_string());
    assert_eq!(detail_json["resource_id"], asset_prodi.to_string());
    assert_eq!(detail_json["resource_type"], "asset");
    assert_eq!(detail_json["attempts"], 1);
    assert_eq!(detail_json["code"], "EXPORT_FAILED");
    assert_eq!(detail_json["steps_done"], 1);
    assert_eq!(detail_json["steps_total"], 1);
    assert_eq!(detail_json["actions"], json!(["retry"]));
    assert_eq!(detail_json["created_at"], "2026-01-01T00:03:00Z");
    assert_eq!(detail_json["updated_at"], "2026-01-01T00:03:00Z");
    assert_omitted(
        &detail_json,
        &[
            "error_message",
            "file_name",
            "download_token",
            "recipient",
            "subject",
            "body_html",
            "body_text",
            "last_error",
        ],
    );

    let completed = app
        .get(format!("/api/v1/operation-jobs/export/{exp_admin_completed}"))
        .token(DEMO_API_TOKEN)
        .await;
    completed.assert_ok();
    let completed_json = completed.json();
    assert_eq!(completed_json["status"], "completed");
    assert_eq!(completed_json["actions"], json!([]));
    assert_eq!(completed_json["steps_done"], 1);
    assert_omitted(&completed_json, &["code"]);

    let projectless = app
        .get(format!("/api/v1/operation-jobs/export/{exp_analyst_projectless}"))
        .token("analyst-jc-token")
        .await;
    projectless.assert_ok();
    let projectless_json = projectless.json();
    assert_eq!(projectless_json["actions"], json!(["retry"]));
    assert_omitted(&projectless_json, &["project_id"]);

    let other_admin_detail = app
        .get(format!("/api/v1/operation-jobs/export/{exp_admin_queued}"))
        .token("other-admin-jc-token")
        .await;
    other_admin_detail.assert_ok();
    assert_eq!(other_admin_detail.json()["actions"], json!([]));

    for hidden_id in [
        exp_admin_completed,
        exp_admin_queued,
        exp_analyst_archived,
        exp_analyst_deleted,
        exp_analyst_other_project,
        exp_editor_failed,
    ] {
        app.get(format!("/api/v1/operation-jobs/export/{hidden_id}"))
            .token("analyst-jc-token")
            .await
            .assert_not_found()
            .assert_json_path("code", "NOT_FOUND");
    }
    app.get(format!("/api/v1/operation-jobs/export/{exp_editor_failed}"))
        .token("editor-jc-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    for hidden_id in [exp_analyst_archived, exp_analyst_deleted] {
        app.get(format!("/api/v1/operation-jobs/export/{hidden_id}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_not_found()
            .assert_json_path("code", "NOT_FOUND");
    }
    app.get(format!("/api/v1/operation-jobs/suite/{exp_analyst_failed}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/operation-jobs/bogus/{exp_analyst_failed}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    app.get("/api/v1/operation-jobs/export/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    Ok(())
}

#[laravel::test]
async fn api_export_actions_enforce_owner_version_state_and_audit(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let arsip = demo_id(DEMO_PROJECT_ARSIP_ID);
    let analyst = member_with_token(
        workspace_id,
        "jc.action.analyst@nuralink.test",
        "JC Action Analyst",
        "data_analyst",
        &[prodi],
        "analyst-action-jc-token",
    )
    .await?;
    let _other_admin = member_with_token(
        workspace_id,
        "jc.action.admin@nuralink.test",
        "JC Action Admin",
        "admin",
        &[],
        "other-admin-action-jc-token",
    )
    .await?;
    let asset_prodi = insert_asset(workspace_id, Some(prodi), admin_id, false, "Action Prodi").await?;
    let asset_archived = insert_asset(workspace_id, Some(arsip), admin_id, false, "Action Arsip").await?;

    let updated_at = ts("2026-01-02T00:00:00Z");
    let mut fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "queued",
        ts("2026-01-01T00:00:00Z"),
    );
    fixture.updated_at = updated_at;
    let queued_job = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "failed",
        ts("2026-01-01T00:00:01Z"),
    );
    fixture.updated_at = updated_at;
    fixture.error_message = "RAW_SECRET_FAILURE";
    let failed_job = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset_prodi,
        analyst.user.id,
        "completed",
        ts("2026-01-01T00:00:02Z"),
    );
    fixture.updated_at = updated_at;
    let completed_job = insert_export_job(fixture).await?;

    fixture = export_fixture(
        workspace_id,
        Some(arsip),
        asset_archived,
        analyst.user.id,
        "failed",
        ts("2026-01-01T00:00:03Z"),
    );
    fixture.updated_at = updated_at;
    let archived_job = insert_export_job(fixture).await?;

    let stale_cancel = app
        .post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-01T00:00:00Z" }))
        .await;
    stale_cancel
        .assert_status(409)
        .assert_json_path("code", "JOB_CONFLICT")
        .assert_json_path("message", "Job changed. Reload and try again.");
    assert_eq!(load_export_state(queued_job).await?.expect("row").status, "queued");
    assert!(audit_rows().await?.is_empty());

    let stale_retry = app
        .post(format!("/api/v1/operation-jobs/export/{failed_job}/retry"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-01T00:00:00Z" }))
        .await;
    stale_retry.assert_status(409).assert_json_path("code", "JOB_CONFLICT");
    assert_eq!(load_export_state(failed_job).await?.expect("row").status, "failed");
    assert!(queue_payloads().await?.is_empty());

    for body in [
        json!({}),
        json!({ "expected_updated_at": "1970-01-01T00:00:00Z" }),
        json!({ "expected_updated_at": null }),
    ] {
        app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
            .token("analyst-action-jc-token")
            .json(body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }
    for raw_body in ["{", "[]", "null", "\"cancel\""] {
        app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
            .token("analyst-action-jc-token")
            .header("accept", "application/json")
            .header("content-type", "application/json")
            .body(raw_body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_INPUT");
    }
    app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");
    let oversized = json!({
        "expected_updated_at": "2026-01-02T00:00:00Z",
        "padding": "x".repeat(17 * 1024),
    })
    .to_string();
    app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body(oversized)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_INPUT");

    app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("other-admin-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    assert_eq!(load_export_state(queued_job).await?.expect("row").status, "queued");

    for action in ["retry", "cancel"] {
        app.post(format!("/api/v1/operation-jobs/export/{completed_job}/{action}"))
            .token("analyst-action-jc-token")
            .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }
    app.post(format!("/api/v1/operation-jobs/export/{failed_job}/resume"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/operation-jobs/export/{archived_job}/retry"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.post(format!("/api/v1/operation-jobs/suite/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let cancelled = app
        .post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await;
    cancelled.assert_ok();
    let cancelled_json = cancelled.json();
    assert_eq!(cancelled_json["status"], "cancelled");
    assert_eq!(cancelled_json["actions"], json!([]));
    assert_eq!(cancelled_json["steps_done"], 1);
    assert_eq!(cancelled_json["steps_total"], 1);
    assert_omitted(&cancelled_json, &["code"]);
    assert_ne!(cancelled_json["updated_at"], "2026-01-02T00:00:00Z");
    let state = load_export_state(queued_job).await?.expect("row");
    assert_eq!(state.status, "cancelled");
    assert!(state.updated_at > updated_at);

    let audits = audit_rows().await?;
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].action, "job_cancelled");
    assert_eq!(audits[0].target_type, "operation_job");
    assert_eq!(audits[0].target_id, queued_job.to_string());
    let metadata: Value = serde_json::from_str(&audits[0].metadata)?;
    assert_eq!(metadata, json!({ "kind": "export", "job_id": queued_job.to_string() }));

    app.post(format!("/api/v1/operation-jobs/export/{queued_job}/cancel"))
        .token("analyst-action-jc-token")
        .json(json!({ "expected_updated_at": cancelled_json["updated_at"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.job(ProcessExportJob { job_id: queued_job })
        .await
        .assert_succeeded();
    assert_eq!(load_export_state(queued_job).await?.expect("row").status, "cancelled");

    Ok(())
}

#[laravel::test]
async fn api_job_action_rate_limit_returns_429_with_retry_after(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let asset = insert_asset(workspace_id, Some(prodi), admin_id, false, "Rate Limit Page").await?;
    let mut fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        admin_id,
        "completed",
        ts("2026-01-01T00:00:00Z"),
    );
    fixture.updated_at = ts("2026-01-02T00:00:00Z");
    let job_id = insert_export_job(fixture).await?;

    app.freeze_time();
    for _ in 0..30 {
        app.post(format!("/api/v1/operation-jobs/export/{job_id}/cancel"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }
    app.post(format!("/api/v1/operation-jobs/export/{job_id}/cancel"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_too_many_requests()
        .assert_header("retry-after", "60")
        .assert_json_path("code", "RATE_LIMITED");

    Ok(())
}

#[laravel::test(app = app_with_database_queue)]
async fn api_export_retry_requeues_dispatches_and_conflicts(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let analyst = member_with_token(
        workspace_id,
        "jc.retry.analyst@nuralink.test",
        "JC Retry Analyst",
        "data_analyst",
        &[prodi],
        "analyst-retry-jc-token",
    )
    .await?;
    let asset = insert_asset(workspace_id, Some(prodi), admin_id, false, "Retry Page").await?;

    let mut fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        analyst.user.id,
        "failed",
        ts("2026-01-01T00:00:00Z"),
    );
    fixture.updated_at = ts("2026-01-02T00:00:00.123456Z");
    fixture.error_message = "RAW_SECRET_FAILURE";
    fixture.expires_at = ts("2020-01-01T00:00:00Z");
    let failed_job = insert_export_job(fixture).await?;

    let failed_detail = app
        .get(format!("/api/v1/operation-jobs/export/{failed_job}"))
        .token("analyst-retry-jc-token")
        .await;
    failed_detail.assert_ok().assert_json_path("actions", json!(["retry"]));
    let expected_updated_at = failed_detail.json()["updated_at"]
        .as_str()
        .expect("updated_at string")
        .to_owned();
    assert_eq!(expected_updated_at, "2026-01-02T00:00:00.123456Z");

    let mut stale_fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        analyst.user.id,
        "failed",
        ts("2026-01-01T00:00:01Z"),
    );
    stale_fixture.updated_at = ts("2026-01-02T00:00:00Z");
    let stale_failed_job = insert_export_job(stale_fixture).await?;

    let stale = app
        .post(format!("/api/v1/operation-jobs/export/{stale_failed_job}/retry"))
        .token("analyst-retry-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-01T00:00:00Z" }))
        .await;
    stale
        .assert_status(409)
        .assert_json_path("code", "JOB_CONFLICT")
        .assert_json_path("message", "Job changed. Reload and try again.");
    assert!(queue_payloads().await?.is_empty());
    assert_eq!(
        load_export_state(stale_failed_job).await?.expect("row").status,
        "failed"
    );

    let retried = app
        .post(format!("/api/v1/operation-jobs/export/{failed_job}/retry"))
        .token("analyst-retry-jc-token")
        .json(json!({ "expected_updated_at": expected_updated_at }))
        .await;
    retried.assert_ok();
    assert!(!retried.text().contains("RAW_SECRET_FAILURE"));
    let retried_json = retried.json();
    assert_eq!(retried_json["status"], "queued");
    assert_eq!(retried_json["actions"], json!(["cancel"]));
    assert_eq!(retried_json["steps_done"], 0);
    assert_eq!(retried_json["steps_total"], 1);
    assert_omitted(&retried_json, &["code"]);

    let state = load_export_state(failed_job).await?.expect("row");
    assert_eq!(state.status, "queued");
    assert_eq!(state.error_message, "");
    assert!(state.updated_at > ts("2026-01-02T00:00:00.123456Z"));
    assert!(state.expires_at > ts("2026-01-02T00:00:00Z"));
    let expiry_window: Option<bool> = db::query!(
        "SELECT (expires_at > now() + interval '23 hours' AND expires_at < now() + interval '25 hours') AS ok
         FROM export_jobs WHERE id = {failed_job}"
    )
    .scalar::<bool>()
    .await?;
    assert_eq!(expiry_window, Some(true));

    let payloads = queue_payloads().await?;
    assert_eq!(payloads.len(), 1);
    assert!(
        payloads[0].contains("ProcessExportJob"),
        "payload names job: {}",
        payloads[0]
    );
    assert!(
        payloads[0].contains(&failed_job.to_string()),
        "payload carries job id: {}",
        payloads[0]
    );

    let audits = audit_rows().await?;
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].action, "job_retried");
    assert_eq!(audits[0].target_type, "operation_job");
    assert_eq!(audits[0].target_id, failed_job.to_string());
    let metadata: Value = serde_json::from_str(&audits[0].metadata)?;
    assert_eq!(metadata, json!({ "kind": "export", "job_id": failed_job.to_string() }));

    let stale_again = app
        .post(format!("/api/v1/operation-jobs/export/{failed_job}/retry"))
        .token("analyst-retry-jc-token")
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await;
    stale_again.assert_forbidden().assert_json_path("code", "FORBIDDEN");

    app.job(ProcessExportJob { job_id: failed_job })
        .await
        .assert_succeeded();
    let done = app
        .get(format!("/api/v1/operation-jobs/export/{failed_job}"))
        .token("analyst-retry-jc-token")
        .await;
    done.assert_ok()
        .assert_json_path("status", "completed")
        .assert_json_path("actions", json!([]))
        .assert_json_path("steps_done", 1);
    let state = load_export_state(failed_job).await?.expect("row");
    assert_eq!(state.status, "completed");
    assert_eq!(state.error_message, "");

    Ok(())
}

#[laravel::test(app = app_with_database_queue)]
async fn api_email_jobs_are_admin_only_private_and_recoverable(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    create_role(workspace_id, "jc_settings_only", "JC Settings Only", &["settings"]).await?;
    let _settings_member = member_with_token(
        workspace_id,
        "jc.settings@nuralink.test",
        "JC Settings",
        "jc_settings_only",
        &[prodi],
        "settings-jc-token",
    )
    .await?;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    create_api_token(editor.user.id, workspace_id, "editor-jc-token").await?;
    let other_workspace = create_workspace("Other Job Center WS", "other-job-center-ws").await?;
    member_with_token(
        other_workspace,
        "jc.other.ws.admin@nuralink.test",
        "Other WS Admin",
        "admin",
        &[],
        "other-ws-admin-jc-token",
    )
    .await?;

    let updated_at = ts("2026-01-02T00:00:00Z");
    let mut pending_fixture = email_fixture(workspace_id, Some(admin_id), "pending", ts("2026-01-01T00:00:01Z"));
    pending_fixture.updated_at = updated_at;
    let pending_job = insert_email_job(pending_fixture).await?;

    let mut failed_fixture = email_fixture(workspace_id, Some(admin_id), "failed", ts("2026-01-01T00:00:02Z"));
    failed_fixture.updated_at = updated_at;
    failed_fixture.attempts = 2;
    failed_fixture.last_error = Some("smtp raw secret error".to_owned());
    let failed_job = insert_email_job(failed_fixture).await?;

    let mut sent_fixture = email_fixture(workspace_id, Some(admin_id), "sent", ts("2026-01-01T00:00:03Z"));
    sent_fixture.updated_at = updated_at;
    sent_fixture.attempts = 1;
    sent_fixture.sent_at = Some(ts("2026-01-01T00:00:04Z"));
    let sent_job = insert_email_job(sent_fixture).await?;

    let mut cancelled_fixture = email_fixture(workspace_id, Some(admin_id), "cancelled", ts("2026-01-01T00:00:05Z"));
    cancelled_fixture.updated_at = updated_at;
    let cancelled_job = insert_email_job(cancelled_fixture).await?;

    let mut unknown_fixture = email_fixture(
        workspace_id,
        Some(admin_id),
        "delivery_unknown",
        ts("2026-01-01T00:00:06Z"),
    );
    unknown_fixture.updated_at = updated_at;
    unknown_fixture.attempts = 1;
    unknown_fixture.last_error = Some("delivery unknown raw secret".to_owned());
    let unknown_job = insert_email_job(unknown_fixture).await?;

    let admin_list = app
        .get("/api/v1/operation-jobs?kind=email&limit=50")
        .token(DEMO_API_TOKEN)
        .await;
    admin_list.assert_ok();
    assert_no_secrets(&admin_list.text());
    assert!(!admin_list.text().contains("delivery unknown raw secret"));
    let admin_page = admin_list.json();
    assert_eq!(admin_page["sheets_jobs_available"], false);
    let admin_items = admin_page["items"].as_array().expect("items");
    assert_eq!(admin_items.len(), 5);
    for item in admin_items {
        assert_eq!(item["kind"], "email");
        assert_eq!(item["resource_type"], "email");
        assert_omitted(
            item,
            &[
                "project_id",
                "resource_id",
                "recipient",
                "subject",
                "body_html",
                "body_text",
                "last_error",
                "error_message",
            ],
        );
    }
    assert_eq!(find_item(&admin_page, pending_job)["actions"], json!(["cancel"]));
    assert_eq!(find_item(&admin_page, failed_job)["actions"], json!(["retry"]));
    assert_eq!(find_item(&admin_page, failed_job)["attempts"], 2);
    assert_eq!(find_item(&admin_page, failed_job)["code"], "DELIVERY_FAILED");
    assert_eq!(find_item(&admin_page, sent_job)["actions"], json!([]));
    assert_omitted(find_item(&admin_page, sent_job), &["code"]);
    assert_eq!(find_item(&admin_page, cancelled_job)["actions"], json!([]));
    assert_eq!(
        find_item(&admin_page, unknown_job)["actions"],
        json!(["cancel", "retry"])
    );
    assert_eq!(find_item(&admin_page, unknown_job)["code"], "DELIVERY_UNKNOWN");

    let pending_detail = app
        .get(format!("/api/v1/operation-jobs/email/{pending_job}"))
        .token(DEMO_API_TOKEN)
        .await;
    pending_detail.assert_ok();
    assert_no_secrets(&pending_detail.text());
    assert_eq!(pending_detail.json()["status"], "pending");
    assert_eq!(pending_detail.json()["actions"], json!(["cancel"]));
    assert_eq!(pending_detail.json()["created_at"], "2026-01-01T00:00:01Z");
    assert_eq!(pending_detail.json()["updated_at"], "2026-01-02T00:00:00Z");

    let failed_detail = app
        .get(format!("/api/v1/operation-jobs/email/{failed_job}"))
        .token(DEMO_API_TOKEN)
        .await;
    failed_detail.assert_ok();
    assert_no_secrets(&failed_detail.text());
    assert_eq!(failed_detail.json()["code"], "DELIVERY_FAILED");
    assert_eq!(failed_detail.json()["actions"], json!(["retry"]));
    assert_eq!(failed_detail.json()["attempts"], 2);

    let unknown_detail = app
        .get(format!("/api/v1/operation-jobs/email/{unknown_job}"))
        .token(DEMO_API_TOKEN)
        .await;
    unknown_detail.assert_ok();
    assert_eq!(unknown_detail.json()["code"], "DELIVERY_UNKNOWN");
    assert_eq!(unknown_detail.json()["actions"], json!(["cancel", "retry"]));

    let settings_list = app
        .get("/api/v1/operation-jobs?kind=email&limit=50")
        .token("settings-jc-token")
        .await;
    settings_list.assert_ok().assert_json_path("items", json!([]));
    for token in ["settings-jc-token", "editor-jc-token", "other-ws-admin-jc-token"] {
        app.get(format!("/api/v1/operation-jobs/email/{pending_job}"))
            .token(token)
            .await
            .assert_not_found()
            .assert_json_path("code", "NOT_FOUND");
        app.post(format!("/api/v1/operation-jobs/email/{pending_job}/cancel"))
            .token(token)
            .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
            .await
            .assert_not_found()
            .assert_json_path("code", "NOT_FOUND");
    }
    let editor_list = app
        .get("/api/v1/operation-jobs?limit=50")
        .token("editor-jc-token")
        .await;
    editor_list.assert_ok().assert_json_path("items", json!([]));

    let cancelled = app
        .post(format!("/api/v1/operation-jobs/email/{pending_job}/cancel"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await;
    cancelled.assert_ok();
    assert_no_secrets(&cancelled.text());
    let cancelled_json = cancelled.json();
    assert_eq!(cancelled_json["status"], "cancelled");
    assert_eq!(cancelled_json["actions"], json!([]));
    assert_eq!(cancelled_json["steps_done"], 1);
    assert_omitted(&cancelled_json, &["code"]);
    let state = load_email_state(pending_job).await?.expect("row");
    assert_eq!(state.status, "cancelled");
    assert!(state.updated_at > updated_at);

    app.job(SendOutboxEmailJob { outbox_id: pending_job })
        .await
        .assert_succeeded();
    let state = load_email_state(pending_job).await?.expect("row");
    assert_eq!(state.status, "cancelled");
    assert_eq!(state.attempts, 0);
    assert!(state.sent_at.is_none());

    app.post(format!("/api/v1/operation-jobs/email/{sent_job}/cancel"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let stale_retry = app
        .post(format!("/api/v1/operation-jobs/email/{failed_job}/retry"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": "2026-01-01T00:00:00Z" }))
        .await;
    stale_retry
        .assert_status(409)
        .assert_json_path("code", "JOB_CONFLICT")
        .assert_json_path("message", "Job changed. Reload and try again.");
    assert_eq!(load_email_state(failed_job).await?.expect("row").status, "failed");

    let retried = app
        .post(format!("/api/v1/operation-jobs/email/{failed_job}/retry"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await;
    retried.assert_ok();
    assert_no_secrets(&retried.text());
    let retried_json = retried.json();
    assert_eq!(retried_json["status"], "pending");
    assert_eq!(retried_json["actions"], json!(["cancel"]));
    assert_eq!(retried_json["attempts"], 0);
    assert_omitted(&retried_json, &["code"]);
    let state = load_email_state(failed_job).await?.expect("row");
    assert_eq!(state.status, "pending");
    assert_eq!(state.attempts, 0);
    assert!(state.last_error.is_none());
    assert!(state.sent_at.is_none());
    assert!(state.updated_at > updated_at);
    let payloads = queue_payloads().await?;
    assert_eq!(payloads.len(), 1);
    assert!(
        payloads[0].contains("SendOutboxEmailJob"),
        "payload names job: {}",
        payloads[0]
    );
    assert!(
        payloads[0].contains(&failed_job.to_string()),
        "payload carries outbox id: {}",
        payloads[0]
    );

    let duplicate_risk = app
        .post(format!("/api/v1/operation-jobs/email/{unknown_job}/retry"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": "2026-01-02T00:00:00Z",
            "confirm_duplicate_delivery": false,
        }))
        .await;
    duplicate_risk
        .assert_unprocessable()
        .assert_json_path("code", "DUPLICATE_DELIVERY_RISK")
        .assert_json_path(
            "message",
            "Retry may deliver the email twice. Confirm duplicate delivery to continue.",
        );
    assert_eq!(
        load_email_state(unknown_job).await?.expect("row").status,
        "delivery_unknown"
    );
    assert_eq!(queue_payloads().await?.len(), 1);

    let confirmed = app
        .post(format!("/api/v1/operation-jobs/email/{unknown_job}/retry"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": "2026-01-02T00:00:00Z",
            "confirm_duplicate_delivery": true,
        }))
        .await;
    confirmed.assert_ok();
    assert_eq!(confirmed.json()["status"], "pending");
    assert_eq!(confirmed.json()["actions"], json!(["cancel"]));
    let state = load_email_state(unknown_job).await?.expect("row");
    assert_eq!(state.status, "pending");
    assert_eq!(state.attempts, 0);
    assert!(state.last_error.is_none());
    let payloads = queue_payloads().await?;
    assert_eq!(payloads.len(), 2);
    assert!(
        payloads
            .iter()
            .any(|payload| payload.contains("SendOutboxEmailJob") && payload.contains(&unknown_job.to_string()))
    );

    let audits = audit_rows().await?;
    let cancelled_audits: Vec<&AuditRow> = audits.iter().filter(|row| row.action == "job_cancelled").collect();
    let retried_audits: Vec<&AuditRow> = audits.iter().filter(|row| row.action == "job_retried").collect();
    assert_eq!(cancelled_audits.len(), 1);
    assert_eq!(cancelled_audits[0].target_id, pending_job.to_string());
    assert_eq!(retried_audits.len(), 2);

    Ok(())
}

#[laravel::test]
async fn web_operations_page_and_actions_render_inertia_flash_and_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let admin_id = demo_id(DEMO_ADMIN_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let staff = create_member(
        workspace_id,
        "jc.web.staff@nuralink.test",
        "JC Web Staff",
        "field_staff",
        &[],
    )
    .await?;
    let other_admin = create_member(
        workspace_id,
        "jc.web.other.admin@nuralink.test",
        "JC Web Other Admin",
        "admin",
        &[],
    )
    .await?;

    let asset = insert_asset(workspace_id, Some(prodi), admin_id, false, "Web Actions Page").await?;
    let updated_at = ts("2026-01-02T00:00:00Z");

    let mut queued_fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        admin_id,
        "queued",
        ts("2026-01-02T00:00:02Z"),
    );
    queued_fixture.updated_at = updated_at;
    let queued_job = insert_export_job(queued_fixture).await?;

    let mut failed_fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        admin_id,
        "failed",
        ts("2026-01-01T00:00:00Z"),
    );
    failed_fixture.updated_at = updated_at;
    let failed_job = insert_export_job(failed_fixture).await?;

    let mut second_queued_fixture = export_fixture(
        workspace_id,
        Some(prodi),
        asset,
        admin_id,
        "queued",
        ts("2026-01-01T00:00:01Z"),
    );
    second_queued_fixture.updated_at = updated_at;
    let second_queued_job = insert_export_job(second_queued_fixture).await?;

    let mut pending_email_fixture = email_fixture(workspace_id, Some(admin_id), "pending", ts("2026-01-01T00:00:02Z"));
    pending_email_fixture.updated_at = updated_at;
    let email_job = insert_email_job(pending_email_fixture).await?;

    let mut unknown_email_fixture = email_fixture(
        workspace_id,
        Some(admin_id),
        "delivery_unknown",
        ts("2026-01-01T00:00:03Z"),
    );
    unknown_email_fixture.updated_at = updated_at;
    let unknown_email_job = insert_email_job(unknown_email_fixture).await?;

    app.get("/operations").await.assert_redirect_to("/login");
    app.post(format!("/operations/jobs/export/{queued_job}/cancel"))
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get("/operations")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("jobs.sheets_jobs_available", false)
        .has_count("jobs.items", 5)
        .equals("filters.limit", 25)
        .equals("filters.kind", Value::Null)
        .equals("filters.status", Value::Null)
        .equals("filters.project_id", Value::Null)
        .equals("filters.from", Value::Null)
        .equals("filters.until", Value::Null)
        .equals("error", Value::Null);

    app.get("/operations?kind=export&status=queued&limit=10")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("filters.kind", "export")
        .equals("filters.status", "queued")
        .equals("filters.limit", 10)
        .has_count("jobs.items", 2);

    app.get("/operations?limit=51")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("jobs.sheets_jobs_available", false)
        .equals("jobs.items", json!([]))
        .equals("filters.limit", 25)
        .satisfies("error", |error: Option<String>| {
            error.is_some_and(|message| !message.is_empty())
        });
    app.get("/operations?kind=bogus")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("jobs.items", json!([]))
        .satisfies("error", |error: Option<String>| {
            error.is_some_and(|message| !message.is_empty())
        });

    app.get("/operations")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("jobs.items", json!([]))
        .equals("error", Value::Null);
    app.get("/operations").acting_as(&staff).await.assert_forbidden();

    let cancel_response = app
        .post(format!("/operations/jobs/export/{queued_job}/cancel"))
        .acting_as(&admin)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await;
    cancel_response.assert_redirect_to("/operations");
    assert_eq!(load_export_state(queued_job).await?.expect("row").status, "cancelled");

    app.get("/operations")
        .acting_as(&admin)
        .with_cookies_from(&cancel_response)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Operations/Index")
        .equals("jobs.items.0.id", queued_job.to_string())
        .equals("jobs.items.0.status", "cancelled")
        .equals("jobs.items.0.actions", json!([]))
        .flash("toast", "Job dibatalkan.");

    app.post(format!("/operations/jobs/export/{failed_job}/retry"))
        .acting_as(&admin)
        .json(json!({ "expected_updated_at": "2026-01-01T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "Job berubah. Muat ulang halaman lalu coba lagi.",
        );
    assert_eq!(load_export_state(failed_job).await?.expect("row").status, "failed");

    app.post(format!("/operations/jobs/export/{failed_job}/retry"))
        .acting_as(&admin)
        .from("/operations")
        .header("content-type", "application/json")
        .body(r#"{"expected_updated_at":"2026-01-01T00:00:00Z"}"#)
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post(format!("/operations/jobs/export/{second_queued_job}/cancel"))
        .acting_as(&other_admin)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Anda tidak dapat menjalankan tindakan ini.");
    assert_eq!(
        load_export_state(second_queued_job).await?.expect("row").status,
        "queued"
    );

    let missing_job = laravel::str::uuid7();
    app.post(format!("/operations/jobs/export/{missing_job}/cancel"))
        .acting_as(&admin)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Job tidak ditemukan.");

    app.post(format!("/operations/jobs/export/{failed_job}/retry"))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Invalid input.");
    app.post("/operations/jobs/export/not-a-uuid/cancel")
        .acting_as(&admin)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Invalid input.");
    app.post(format!("/operations/jobs/export/{failed_job}/retry"))
        .acting_as(&admin)
        .from("/operations")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post(format!("/operations/jobs/email/{unknown_email_job}/retry"))
        .acting_as(&admin)
        .json(json!({ "expected_updated_at": "2026-01-02T00:00:00Z" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.general",
            "Status pengiriman belum pasti. Centang konfirmasi kemungkinan pengiriman ganda untuk mencoba lagi.",
        );
    assert_eq!(
        load_email_state(unknown_email_job).await?.expect("row").status,
        "delivery_unknown"
    );
    app.post(format!("/operations/jobs/email/{unknown_email_job}/retry"))
        .acting_as(&admin)
        .json(json!({
            "expected_updated_at": "2026-01-02T00:00:00Z",
            "confirm_duplicate_delivery": true,
        }))
        .await
        .assert_redirect_to("/operations");
    assert_eq!(load_email_state(unknown_email_job).await?.expect("row").status, "sent");

    app.get(format!("/api/v1/operation-jobs/email/{email_job}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("status", "pending")
        .assert_json_path("actions", json!(["cancel"]));

    Ok(())
}
