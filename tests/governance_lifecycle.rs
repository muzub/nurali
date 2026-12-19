mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID,
    DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_submission, create_role, create_workspace, demo_id, principal,
    seed_demo, set_feature_enabled,
};

fn inertia_page_json(response: &laravel::testing::TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

fn master_rows(count: usize) -> Vec<Vec<String>> {
    let mut rows = vec![vec!["Key".to_owned(), "Title".to_owned()]];
    for index in 0..count {
        rows.push(vec![format!("row-{index:03}"), format!("Title {index}")]);
    }
    rows
}

#[laravel::test]
async fn governance_sample_csv_templates_and_aliases(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/governance/samples/users")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    let users = app.get("/api/v1/governance/samples/users").token(DEMO_API_TOKEN).await;
    users
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header(
            "content-disposition",
            "attachment; filename=\"sample_users_template.csv\"",
        )
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    assert_eq!(
        String::from_utf8(users.bytes().to_vec())?,
        "name,email,role_id,project_slugs,color\n"
    );

    for (raw, expected_filename, expected_body) in [
        (
            "Staf",
            "sample_staf_template.csv",
            "name,email,role_id,project_slugs,color\n",
        ),
        (
            "MASTER",
            "sample_master_template.csv",
            "nim_nik,nama_lengkap,program_studi,status_aktif\n",
        ),
        (
            "lookup",
            "sample_lookup_template.csv",
            "nim_nik,nama_lengkap,program_studi,status_aktif\n",
        ),
        (
            "responses",
            "sample_responses_template.csv",
            "serial,submitted_at,status,nama_lengkap,nomor_telepon,catatan\n",
        ),
    ] {
        let response = app
            .get(format!("/api/v1/governance/samples/{raw}"))
            .token(DEMO_API_TOKEN)
            .await;
        response.assert_ok().assert_header(
            "content-disposition",
            &format!("attachment; filename=\"{expected_filename}\""),
        );
        assert_eq!(String::from_utf8(response.bytes().to_vec())?, expected_body);
    }

    app.get("/api/v1/governance/samples/unknown")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ENTITY");

    Ok(())
}

#[laravel::test]
async fn governance_staging_preview_parses_csv_and_reports_errors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    // GOVERNANCE-LIFECYCLE-008: missing authenticated principal -> 401.
    app.post("/api/v1/governance/staging/preview")
        .json(json!({ "entity": "masters", "rows": [["Key", "Title"], ["a", "A"]] }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // GOVERNANCE-LIFECYCLE-001: mixed-case headers, 101 rows, preview capped at 100.
    let rows: Vec<Vec<String>> = master_rows(101);
    let response = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": " Masters ", "rows": rows }))
        .await;
    response
        .assert_ok()
        .assert_json_path("entity", "masters")
        .assert_json_path("total_rows", 101)
        .assert_json_path("valid_rows", 101)
        .assert_json_path("invalid_rows", 0)
        .assert_json_path("warnings", 0)
        .assert_json_path("headers", json!(["key", "title"]));
    let report = response.json();
    assert_eq!(report["preview_data"].as_array().map(Vec::len), Some(100));
    assert_eq!(report["preview_data"][0]["key"], "row-000");
    assert_eq!(report["preview_data"][0]["title"], "Title 0");

    // CSV parsing: BOM, semicolon delimiter, quoted newlines, escaped quotes, comments, trimming.
    let csv = "\u{feff}Name;Email;Role_ID\n \"Doe; Jane\" ; JANE@Example.test ; content_editor\n# comment row\n\"Line\nBreak\";\"line@example.test\"\nCarol;carol@example.test\n";
    let csv_preview = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "users", "raw_csv": csv }))
        .await;
    csv_preview
        .assert_ok()
        .assert_json_path("total_rows", 3)
        .assert_json_path("valid_rows", 3)
        .assert_json_path("invalid_rows", 0)
        .assert_json_path("headers", json!(["name", "email", "role_id"]));
    let csv_json = csv_preview.json();
    assert_eq!(csv_json["preview_data"][0]["name"], "Doe; Jane");
    assert_eq!(csv_json["preview_data"][0]["email"], "JANE@Example.test");
    assert_eq!(csv_json["preview_data"][1]["name"], "Line\nBreak");
    assert_eq!(csv_json["preview_data"][2]["role_id"], "");

    // Tab delimiter wins when tabs outnumber commas and semicolons.
    let tab_preview = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "raw_csv": "Key\tTitle\nk1\tA, B; C\nk2\tD\n" }))
        .await;
    tab_preview
        .assert_ok()
        .assert_json_path("headers", json!(["key", "title"]))
        .assert_json_path("valid_rows", 2);
    assert_eq!(tab_preview.json()["preview_data"][0]["title"], "A, B; C");

    // Row errors: invalid rows counted once, row numbers start at 2, duplicate batch keys.
    let users_errors = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "users",
            "rows": [
                ["Name", "Email", "Role_ID"],
                ["", "not-an-email", "super_admin"],
                ["Ok", "dup@example.test", "content_editor"],
                ["Dup", "DUP@example.test", ""],
                ["Boss", "boss@example.test", "super"]
            ]
        }))
        .await;
    users_errors
        .assert_ok()
        .assert_json_path("total_rows", 4)
        .assert_json_path("valid_rows", 1)
        .assert_json_path("invalid_rows", 3);
    let users_json = users_errors.json();
    let errors = users_json["errors"].as_array().expect("errors");
    assert!(
        errors
            .iter()
            .any(|error| { error["row"] == 2 && error["column"] == "name" && error["message"] == "name is required" })
    );
    assert!(
        errors
            .iter()
            .any(|error| { error["row"] == 2 && error["column"] == "email" && error["message"] == "email is invalid" })
    );
    assert!(errors.iter().any(|error| {
        error["row"] == 2 && error["column"] == "role_id" && error["message"] == "role is not allowed"
    }));
    assert!(errors.iter().any(|error| {
        error["row"] == 4 && error["column"] == "email" && error["message"] == "email is duplicated in batch"
    }));
    assert!(errors.iter().any(|error| {
        error["row"] == 5 && error["column"] == "role_id" && error["message"] == "role is not allowed"
    }));

    let master_errors = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "rows": [["Code", "Label"], ["", "Blank"], ["A", "First"], ["A", "Second"]]
        }))
        .await;
    master_errors
        .assert_ok()
        .assert_json_path("total_rows", 3)
        .assert_json_path("valid_rows", 1)
        .assert_json_path("invalid_rows", 2)
        .assert_json_path("headers", json!(["code", "label"]));
    let master_errors_json = master_errors.json();
    let master_errors_list = master_errors_json["errors"].as_array().expect("errors");
    assert!(
        master_errors_list
            .iter()
            .any(|error| { error["row"] == 2 && error["column"] == "code" && error["message"] == "key is required" })
    );
    assert!(master_errors_list.iter().any(|error| {
        error["row"] == 4 && error["column"] == "code" && error["message"] == "key is duplicated in batch"
    }));

    // Preview accepts a display-name address that commit later rejects (legacy quirk).
    let parsed_address = app
        .post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "users",
            "rows": [["name", "email"], ["Named", "Named User <named@example.test>"]]
        }))
        .await;
    parsed_address
        .assert_ok()
        .assert_json_path("valid_rows", 1)
        .assert_json_path("invalid_rows", 0);

    // Structural validation errors.
    for rows in [
        json!([["OnlyOneColumn"], ["a"]]),
        json!([["Key", "Key"], ["a", "b"]]),
        json!([["Key", ""], ["a", "b"]]),
        json!([["Key", "Title"]]),
    ] {
        app.post("/api/v1/governance/staging/preview")
            .token(DEMO_API_TOKEN)
            .json(json!({ "entity": "masters", "rows": rows }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "VALIDATION_ERROR");
    }
    let mut too_many = vec![json!(["Key", "Title"])];
    for index in 0..5001 {
        too_many.push(json!([format!("k{index}"), "v"]));
    }
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "rows": too_many }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "VALIDATION_ERROR");

    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "unknown", "rows": [["a"], ["b"]] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "VALIDATION_ERROR");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "   ", "rows": [["a"], ["b"]] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FORM");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "rows": [] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "DATA_REQUIRED");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "raw_csv": "   " }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "DATA_REQUIRED");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "rows": [["Key", "Title"], ["a", "b"]], "raw_csv": "unterminated \"quote" }))
        .await
        .assert_ok()
        .assert_json_path("valid_rows", 1);
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "masters", "raw_csv": "Key,Title\n\"unterminated" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "PARSE_ERROR");

    // Multipart upload path.
    let boundary = "----nuralinkBoundary";
    let multipart = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"entity\"\r\n\r\nmasters\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"master.csv\"\r\nContent-Type: text/csv\r\n\r\nKey,Title\r\nk1,One\r\n--{boundary}--\r\n"
    );
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(multipart.into_bytes())
        .await
        .assert_ok()
        .assert_json_path("valid_rows", 1)
        .assert_json_path("headers", json!(["key", "title"]));
    let missing_file =
        format!("--{boundary}\r\nContent-Disposition: form-data; name=\"entity\"\r\n\r\nmasters\r\n--{boundary}--\r\n");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(missing_file.into_bytes())
        .await
        .assert_bad_request()
        .assert_json_path("code", "FILE_REQUIRED");
    let missing_entity = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"master.csv\"\r\n\r\nKey,Title\r\nk1,One\r\n--{boundary}--\r\n"
    );
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(missing_entity.into_bytes())
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FORM");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", "multipart/form-data")
        .body("not multipart".as_bytes().to_vec())
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FORM");
    app.post("/api/v1/governance/staging/preview")
        .token(DEMO_API_TOKEN)
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(vec![b'a'; 15 * 1024 * 1024 + 1])
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_FORM");

    // Permissions: admin or create/edit; editor has create+edit, custom role without fails.
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-governance-token").await?;
    app.post("/api/v1/governance/staging/preview")
        .token("editor-governance-token")
        .json(json!({ "entity": "masters", "rows": [["Key", "Title"], ["k1", "One"]] }))
        .await
        .assert_ok()
        .assert_json_path("valid_rows", 1);
    create_role(workspace_id, "preview_denied", "Preview Denied", &["publish"]).await?;
    let denied = create_member(
        workspace_id,
        "denied.preview@nuralink.test",
        "Denied Preview",
        "preview_denied",
        &[prodi],
    )
    .await?;
    create_api_token(denied.user.id, workspace_id, "denied-preview-token").await?;
    app.post("/api/v1/governance/staging/preview")
        .token("denied-preview-token")
        .json(json!({ "entity": "masters", "rows": [["Key", "Title"], ["k1", "One"]] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn governance_staging_commit_users_and_masters_are_atomic(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    app.post("/api/v1/governance/staging/commit")
        .json(json!({ "entity": "users", "rows": [] }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // GOVERNANCE-LIFECYCLE-003: too many records -> 400 COMMIT_FAILED.
    let rows: Vec<Value> = (0..5001)
        .map(|index| json!({ "name": format!("User {index}"), "email": format!("u{index}@example.test") }))
        .collect();
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({ "entity": "users", "rows": rows }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");

    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");

    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "users",
            "auto_account": true,
            "rows": [{ "name": "Auto", "email": "auto@example.test" }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");

    // GOVERNANCE-LIFECYCLE-004: privileged role rejected even for super_admin.
    let super_admin = create_member(
        workspace_id,
        "super.commit@example.test",
        "Super Commit",
        "super_admin",
        &[prodi],
    )
    .await?;
    create_api_token(super_admin.user.id, workspace_id, "super-commit-token").await?;
    app.post("/api/v1/governance/staging/commit")
        .token("super-commit-token")
        .json(json!({
            "entity": "users",
            "rows": [{ "name": "Example", "email": "tester@example.invalid", "role_id": "super_admin" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/governance/staging/commit")
        .token("super-commit-token")
        .json(json!({
            "entity": "users",
            "rows": [{ "name": "Example", "email": "tester2@example.invalid", "role_id": "super" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Legacy quirk: preview accepted display-name address, commit rejects it.
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "users",
            "rows": [{ "name": "Named", "email": "Named User <named@example.test>" }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");

    // Content editor and other non-admin roles cannot commit.
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-commit-token").await?;
    app.post("/api/v1/governance/staging/commit")
        .token("editor-commit-token")
        .json(json!({
            "entity": "users",
            "rows": [{ "name": "Editor Attempt", "email": "editor.attempt@example.test" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // GOVERNANCE-LIFECYCLE-005: conflicting existing account rolls back the whole batch.
    let users_before: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .scalar::<i64>()
        .await?;
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "users",
            "rows": [
                { "name": "Fresh One", "email": "fresh.one@example.test" },
                { "name": "Existing", "email": "ADMIN@nuralink.test" }
            ]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");
    let users_after: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .scalar::<i64>()
        .await?;
    assert_eq!(users_after.unwrap_or(0), users_before.unwrap_or(0));
    let fresh_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM users WHERE email = 'fresh.one@example.test'")
            .scalar::<i64>()
            .await?;
    assert_eq!(fresh_count.unwrap_or(0), 0);

    // Batch-internal duplicate and invalid role/email/name failures.
    for rows in [
        json!([
            { "name": "Dup A", "email": "dup.batch@example.test" },
            { "name": "Dup B", "email": "DUP.BATCH@example.test" }
        ]),
        json!([{ "name": "Bad Email", "email": "bad-email" }]),
        json!([{ "name": "   ", "email": "blank.name@example.test" }]),
        json!([{ "name": "Bad Role", "email": "bad.role@example.test", "role_id": "does_not_exist" }]),
        json!([{ "name": "Bad Type", "email": 123 }]),
        json!([{ "name": "Missing Email" }]),
    ] {
        app.post("/api/v1/governance/staging/commit")
            .token(DEMO_API_TOKEN)
            .json(json!({ "entity": "users", "rows": rows }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "COMMIT_FAILED");
    }

    // Successful users import: default role, explicit role, audit event, memberships.
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": " Users ",
            "rows": [
                { "name": "  Imported One  ", "email": " IMPORTED.ONE@Example.Test " },
                { "name": "Imported Two", "email": "imported.two@example.test", "role_id": " admin " }
            ]
        }))
        .await
        .assert_ok()
        .assert_json_path("entity", "users")
        .assert_json_path("imported", 2)
        .assert_json_path("created", 2)
        .assert_json_path("updated", 0)
        .assert_json_path("skipped", 0);
    #[derive(db::FromRow)]
    struct ImportedUser {
        name: String,
        role_id: String,
        is_active: bool,
    }
    let one = db::query!(
        "SELECT u.name, m.role_id, m.is_active
         FROM users u JOIN memberships m ON m.user_id = u.id
         WHERE u.email = 'imported.one@example.test' AND m.workspace_id = {workspace_id}"
    )
    .select_one_as::<ImportedUser>()
    .await?
    .expect("imported row");
    assert_eq!(one.name, "Imported One");
    assert_eq!(one.role_id, "content_editor");
    assert!(one.is_active);
    let two = db::query!(
        "SELECT u.name, m.role_id, m.is_active
         FROM users u JOIN memberships m ON m.user_id = u.id
         WHERE u.email = 'imported.two@example.test' AND m.workspace_id = {workspace_id}"
    )
    .select_one_as::<ImportedUser>()
    .await?
    .expect("imported row");
    assert_eq!(two.name, "Imported Two");
    assert_eq!(two.role_id, "admin");
    let audit_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'bulk_import_committed'
           AND metadata->>'entity' = 'users'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(audit_count.unwrap_or(0), 1);

    // GOVERNANCE-LIFECYCLE-002: masters import creates one dataset from all 101 rows.
    let mut dataset_rows: Vec<Value> = Vec::new();
    for index in 0..101 {
        dataset_rows.push(json!({
            "key": format!("m{index:03}"),
            "title": format!("Catalog Item {index}")
        }));
    }
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Catalog",
            "key_column": "key",
            "columns": ["key", "title"],
            "rows": dataset_rows
        }))
        .await
        .assert_ok()
        .assert_json_path("entity", "masters")
        .assert_json_path("imported", 101)
        .assert_json_path("created", 1)
        .assert_json_path("updated", 0)
        .assert_json_path("skipped", 0);
    #[derive(db::FromRow)]
    struct DatasetRow {
        id: Uuid,
        project_id: Uuid,
        description: String,
        row_count: i32,
        key_column: String,
    }
    let dataset = db::query!(
        "SELECT id, project_id, description, row_count, key_column
         FROM datasets WHERE workspace_id = {workspace_id} AND title = 'Catalog'"
    )
    .select_one_as::<DatasetRow>()
    .await?
    .expect("dataset created");
    assert_eq!(dataset.project_id, prodi);
    assert_eq!(dataset.description, "");
    assert_eq!(dataset.row_count, 101);
    assert_eq!(dataset.key_column, "key");
    let dataset_id = dataset.id;
    let stored_rows: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM dataset_rows r
         JOIN dataset_versions v ON v.id = r.version_id
         WHERE v.dataset_id = {dataset_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(stored_rows.unwrap_or(0), 101);
    let masters_audit: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'bulk_import_committed'
           AND metadata->>'entity' = 'masters'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(masters_audit.unwrap_or(0), 1);

    // columns/key_column defaults come from sorted first-row keys.
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masterdata",
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Default Columns",
            "rows": [{ "zeta": "z1", "alpha": "a1" }]
        }))
        .await
        .assert_ok()
        .assert_json_path("imported", 1)
        .assert_json_path("created", 1);
    let default_key: Option<String> =
        db::query!("SELECT key_column FROM datasets WHERE workspace_id = {workspace_id} AND title = 'Default Columns'")
            .select_one_as::<String>()
            .await?;
    assert_eq!(default_key.as_deref(), Some("alpha"));

    // Master import failures: archived project, nonexistent project, missing title/columns/cells,
    // disabled feature, and missing master permission.
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_ARSIP_ID,
            "title": "Archived",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": Uuid::nil(),
            "title": "Missing Project",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "   ",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Missing Cell",
            "columns": ["a", "b"],
            "rows": [{ "a": "only-a" }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Bad Key",
            "columns": ["a"],
            "rows": [{ "a": 1 }]
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "COMMIT_FAILED");
    app.post("/api/v1/governance/staging/commit")
        .token("editor-commit-token")
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Editor Master",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    set_feature_enabled(workspace_id, "master", false).await?;
    app.post("/api/v1/governance/staging/commit")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Feature Off",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    set_feature_enabled(workspace_id, "master", true).await?;
    create_role(workspace_id, "no_master", "No Master", &["create", "edit"]).await?;
    let no_master = create_member(
        workspace_id,
        "no.master@nuralink.test",
        "No Master",
        "no_master",
        &[prodi],
    )
    .await?;
    create_api_token(no_master.user.id, workspace_id, "no-master-token").await?;
    app.post("/api/v1/governance/staging/commit")
        .token("no-master-token")
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "No Permission",
            "rows": [{ "k": "v" }]
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let dataset_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM datasets WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(dataset_count.unwrap_or(0), 2);
    let _ = DEMO_ADMIN_ID;

    Ok(())
}

#[laravel::test]
async fn governance_factory_reset_validation_and_workspace_scope(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let super_admin = create_member(
        workspace_id,
        "super.reset@example.test",
        "Super Reset",
        "super_admin",
        &[prodi],
    )
    .await?;
    let super_admin_id = super_admin.user.id;
    create_api_token(super_admin_id, workspace_id, "super-reset-token").await?;

    // Invalid token / missing auth.
    app.post("/api/v1/governance/factory-reset")
        .json(json!({ "password": "password", "phrase": "FACTORY RESET" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // Invalid JSON payload.
    app.post("/api/v1/governance/factory-reset")
        .token("super-reset-token")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");

    // Admin (non super) is forbidden regardless of credentials.
    app.post("/api/v1/governance/factory-reset")
        .token(DEMO_API_TOKEN)
        .json(json!({ "password": "password", "phrase": "FACTORY RESET" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // GOVERNANCE-LIFECYCLE-006: wrong phrase -> 400 PHRASE_MISMATCH.
    app.post("/api/v1/governance/factory-reset")
        .token("super-reset-token")
        .json(json!({ "password": "password", "phrase": "DELETE PERMANENTLY" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "PHRASE_MISMATCH");

    // GOVERNANCE-LIFECYCLE-007: unverified password -> 401 INVALID_PASSWORD.
    app.post("/api/v1/governance/factory-reset")
        .token("super-reset-token")
        .json(json!({ "phrase": "FACTORY RESET" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD");
    app.post("/api/v1/governance/factory-reset")
        .token("super-reset-token")
        .json(json!({ "password": "wrong-password", "phrase": "FACTORY RESET" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "INVALID_PASSWORD");

    // Nothing was deleted by failed validation attempts.
    let project_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM projects WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(project_count.unwrap_or(0), 3);
    let seeded_users: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .scalar::<i64>()
        .await?;
    assert_eq!(seeded_users.unwrap_or(0), 3);

    // Populate workspace data across the main lifecycle tables.
    let page = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Reset Page",
        "initial_draft": { "fields": [{ "id": "x", "type": "short", "label": "Kode" }] }
    });
    create_published_submission(&app, page, json!({ "x": "GO" })).await;
    app.post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Reset Dataset",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "007" }]
        }))
        .await
        .assert_created();
    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Reset Options", "options": ["A", "B"] }))
        .await
        .assert_created();
    app.post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Reset Microsite",
            "slug": "reset-microsite"
        }))
        .await
        .assert_created();
    app.post("/api/v1/governance/snapshots/trigger")
        .token("super-reset-token")
        .json(json!({ "kind": "json" }))
        .await
        .assert_ok();

    // Seed workspace-scoped rows that have no dedicated API shortcut.
    let session_id = "reset-session-row";
    let admin_id = demo_id(DEMO_ADMIN_ID);
    db::query!(
        "INSERT INTO sessions (id, user_id, ip_address, payload, last_activity)
         VALUES ({session_id}, {admin_id}, '127.0.0.1', 'payload', now())"
    )
    .insert()
    .await?;
    let library_id = laravel::str::uuid7();
    let library_name = "reset.bin";
    let library_sha = "0".repeat(64);
    db::query!(
        "INSERT INTO library_assets (id, workspace_id, project_id, uploaded_by, name, original_name,
             mime_type, size_bytes, sha256, storage_path)
         VALUES ({library_id}, {workspace_id}, {prodi}, {admin_id}, {library_name}, {library_name},
             'application/octet-stream', 1, {library_sha}, 'uploads/reset.bin')"
    )
    .insert()
    .await?;
    let invitation_id = laravel::str::uuid7();
    let invitation_token_hash = "1".repeat(64);
    let invitation_email = "invitee@example.test";
    db::query!(
        "INSERT INTO workspace_invitations (id, workspace_id, email, role_id, token_hash, expires_at, created_at, updated_at)
         VALUES ({invitation_id}, {workspace_id}, {invitation_email}, 'content_editor', {invitation_token_hash},
                 now() + interval '7 days', now(), now())"
    )
    .insert()
    .await?;
    let snapshot_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM governance_snapshots WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(snapshot_count.unwrap_or(0), 1);

    // Other workspace data must survive.
    let other_workspace = create_workspace("Other Reset Workspace", "other-reset").await?;
    let other_admin = create_member(other_workspace, "other.reset@example.test", "Other Reset", "admin", &[]).await?;
    let other_admin_id = other_admin.user.id;
    create_api_token(other_admin_id, other_workspace, "other-reset-token").await?;
    let other_project = laravel::str::uuid7();
    let other_project_name = "Other Project";
    db::query!(
        "INSERT INTO projects (id, workspace_id, name, description, color, is_archived, created_at, updated_at)
         VALUES ({other_project}, {other_workspace}, {other_project_name}, '', '#10b981', false, now(), now())"
    )
    .insert()
    .await?;
    let other_asset = laravel::str::uuid7();
    let other_title = "Other Asset";
    db::query!(
        "INSERT INTO assets (id, workspace_id, project_id, owner_id, type, title, slug, status, created_at, updated_at)
         VALUES ({other_asset}, {other_workspace}, {other_project}, {other_admin_id}, 'page', {other_title}, 'other-asset', 'Draft', now(), now())"
    )
    .insert()
    .await?;

    app.post("/api/v1/governance/factory-reset")
        .token("super-reset-token")
        .json(json!({ "password": "password", "phrase": "  FACTORY RESET  " }))
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("message", "Workspace successfully reset to pristine factory state");

    // Old workspace tokens and sessions are revoked.
    app.get("/api/v1/governance/snapshots/status")
        .token("super-reset-token")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/api/v1/governance/snapshots/status")
        .token(DEMO_API_TOKEN)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    let remaining_sessions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM sessions WHERE user_id = {admin_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(remaining_sessions.unwrap_or(0), 0);

    // General project recreated and assigned only to the acting super admin.
    #[derive(db::FromRow)]
    struct GeneralProject {
        id: Uuid,
        name: String,
        is_archived: bool,
    }
    let projects: Vec<GeneralProject> =
        db::query!("SELECT id, name, is_archived FROM projects WHERE workspace_id = {workspace_id}")
            .select_as::<GeneralProject>()
            .await?;
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "General");
    assert!(!projects[0].is_archived);
    let general_project_id = projects[0].id;
    let members: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM project_memberships
         WHERE project_id = {general_project_id} AND user_id = {super_admin_id} AND workspace_id = {workspace_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(members.unwrap_or(0), 1);
    let total_project_members: Option<i64> =
        db::query!("SELECT count(*) AS count FROM project_memberships WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(total_project_members.unwrap_or(0), 1);
    let memberships: Option<i64> =
        db::query!("SELECT count(*) AS count FROM memberships WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(memberships.unwrap_or(0), 1);
    let actor_membership: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {super_admin_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(actor_membership.unwrap_or(0), 1);
    // Users themselves remain; other members only lost workspace membership.
    let users_after: Option<i64> = db::query!("SELECT count(*) AS count FROM users")
        .scalar::<i64>()
        .await?;
    assert_eq!(users_after.unwrap_or(0), 4);
    let admin_membership: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM memberships WHERE workspace_id = {workspace_id} AND user_id = {admin_id}"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(admin_membership.unwrap_or(0), 0);

    let assets: Option<i64> = db::query!("SELECT count(*) AS count FROM assets WHERE workspace_id = {workspace_id}")
        .scalar::<i64>()
        .await?;
    assert_eq!(assets.unwrap_or(0), 0);
    let submissions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM submissions WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(submissions.unwrap_or(0), 0);
    let datasets: Option<i64> =
        db::query!("SELECT count(*) AS count FROM datasets WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(datasets.unwrap_or(0), 0);
    let option_lists: Option<i64> =
        db::query!("SELECT count(*) AS count FROM option_lists WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(option_lists.unwrap_or(0), 0);
    let library_assets: Option<i64> =
        db::query!("SELECT count(*) AS count FROM library_assets WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(library_assets.unwrap_or(0), 0);
    let document_templates: Option<i64> =
        db::query!("SELECT count(*) AS count FROM document_templates WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(document_templates.unwrap_or(0), 0);
    let issued_documents: Option<i64> =
        db::query!("SELECT count(*) AS count FROM issued_documents WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(issued_documents.unwrap_or(0), 0);
    let report_grants: Option<i64> =
        db::query!("SELECT count(*) AS count FROM report_grants WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(report_grants.unwrap_or(0), 0);
    let sample_data_items: Option<i64> =
        db::query!("SELECT count(*) AS count FROM sample_data_items WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(sample_data_items.unwrap_or(0), 0);
    let email_outbox: Option<i64> =
        db::query!("SELECT count(*) AS count FROM email_outbox WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(email_outbox.unwrap_or(0), 0);
    let governance_snapshots: Option<i64> =
        db::query!("SELECT count(*) AS count FROM governance_snapshots WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(governance_snapshots.unwrap_or(0), 0);
    let workspace_invitations: Option<i64> =
        db::query!("SELECT count(*) AS count FROM workspace_invitations WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(workspace_invitations.unwrap_or(0), 0);
    let workspace_notification_settings: Option<i64> =
        db::query!("SELECT count(*) AS count FROM workspace_notification_settings WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(workspace_notification_settings.unwrap_or(0), 0);
    let workspace_features: Option<i64> =
        db::query!("SELECT count(*) AS count FROM workspace_features WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(workspace_features.unwrap_or(0), 0);
    let microsites: Option<i64> =
        db::query!("SELECT count(*) AS count FROM microsites WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(microsites.unwrap_or(0), 0);
    let visitor_sessions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM visitor_sessions WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(visitor_sessions.unwrap_or(0), 0);
    let maintenance_states: Option<i64> =
        db::query!("SELECT count(*) AS count FROM maintenance_states WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(maintenance_states.unwrap_or(0), 0);
    let api_tokens: Option<i64> =
        db::query!("SELECT count(*) AS count FROM api_tokens WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(api_tokens.unwrap_or(0), 0);
    let audit_event: Option<String> = db::query!(
        "SELECT metadata::text FROM audit_events
         WHERE workspace_id = {workspace_id} AND action = 'factory_reset_executed'
         ORDER BY created_at DESC LIMIT 1"
    )
    .select_one_as::<String>()
    .await?;
    let audit_metadata: Value = serde_json::from_str(&audit_event.expect("factory reset audit")).unwrap_or(Value::Null);
    assert_eq!(audit_metadata["general_project_id"], general_project_id.to_string());
    assert_eq!(audit_metadata["general_project_name"], "General");

    // Other workspace data untouched.
    let other_projects: Option<i64> =
        db::query!("SELECT count(*) AS count FROM projects WHERE workspace_id = {other_workspace}")
            .scalar::<i64>()
            .await?;
    assert_eq!(other_projects.unwrap_or(0), 1);
    let other_assets: Option<i64> =
        db::query!("SELECT count(*) AS count FROM assets WHERE workspace_id = {other_workspace}")
            .scalar::<i64>()
            .await?;
    assert_eq!(other_assets.unwrap_or(0), 1);
    app.get("/api/v1/projects").token("other-reset-token").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn governance_web_page_actions_and_role_gates(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;
    let super_admin = create_member(
        workspace_id,
        "super.web@example.test",
        "Super Web",
        "super_admin",
        &[prodi],
    )
    .await?;

    app.get("/governance").await.assert_redirect_to("/login");

    // Admin: can import + view snapshots, cannot manage snapshots or factory reset.
    app.get("/governance")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Governance/Index")
        .equals("can_import", true)
        .equals("can_view_snapshots", true)
        .equals("can_manage_snapshots", false)
        .equals("can_factory_reset", false)
        .equals("snapshot_status.database_engine", "PostgreSQL 16")
        .has_count("snapshot_status.recent_snapshots", 0)
        .has_count("projects", 2)
        .missing("projects.2");

    // Editor: import only (create/edit permission), no snapshot status.
    app.get("/governance")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Governance/Index")
        .equals("can_import", true)
        .equals("can_view_snapshots", false)
        .equals("can_manage_snapshots", false)
        .equals("can_factory_reset", false)
        .equals("snapshot_status", json!(null))
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID);

    // Role without import/snapshot permissions cannot open the page.
    create_role(workspace_id, "governance_viewer", "Governance Viewer", &["responses"]).await?;
    let viewer = create_member(
        workspace_id,
        "viewer.governance@nuralink.test",
        "Governance Viewer",
        "governance_viewer",
        &[prodi],
    )
    .await?;
    app.get("/governance").acting_as(&viewer).await.assert_forbidden();

    // Super admin: snapshot management + factory reset visible.
    app.get("/governance")
        .acting_as(&super_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Governance/Index")
        .equals("can_import", true)
        .equals("can_view_snapshots", true)
        .equals("can_manage_snapshots", true)
        .equals("can_factory_reset", true);

    // Sample CSV downloads via web session.
    let sample = app.get("/governance/samples/users").acting_as(&editor).await;
    sample
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header(
            "content-disposition",
            "attachment; filename=\"sample_users_template.csv\"",
        );
    app.get("/governance/samples/users")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.get("/governance/samples/unknown")
        .acting_as(&admin)
        .await
        .assert_bad_request();

    // Staging preview returns JSON report directly (fetch endpoint).
    let preview = app
        .post("/governance/staging/preview")
        .acting_as(&admin)
        .json(json!({ "entity": "masters", "raw_csv": "Key,Title\nk1,Satu\nk2,Dua\n" }))
        .await;
    preview
        .assert_ok()
        .assert_header("cache-control", "private, no-store")
        .assert_json_path("valid_rows", 2)
        .assert_json_path("headers", json!(["key", "title"]));
    let bad_preview = app
        .post("/governance/staging/preview")
        .acting_as(&admin)
        .json(json!({ "entity": "masters", "raw_csv": "Key,Title\n,\n" }))
        .await;
    bad_preview
        .assert_ok()
        .assert_json_path("valid_rows", 0)
        .assert_json_path("invalid_rows", 1);
    app.post("/governance/staging/preview")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");
    app.post("/governance/staging/preview")
        .acting_as(&editor)
        .json(json!({ "entity": "masters", "raw_csv": "Key\n" }))
        .await
        .assert_unprocessable();

    // Staging commit redirects back with flash and creates the dataset + audit.
    let committed = app
        .post("/governance/staging/commit")
        .acting_as(&admin)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Governance Dataset",
            "columns": ["key", "title"],
            "key_column": "key",
            "rows": [
                { "key": "k1", "title": "Satu" },
                { "key": "k2", "title": "Dua" }
            ]
        }))
        .await;
    committed.assert_redirect_to("/governance");
    let dataset_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM datasets WHERE workspace_id = {workspace_id} AND title = 'Web Governance Dataset'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(dataset_count.unwrap_or(0), 1);
    app.post("/governance/staging/commit")
        .acting_as(&editor)
        .json(json!({
            "entity": "masters",
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Editor Forbidden",
            "rows": [{ "key": "k1" }]
        }))
        .await
        .assert_forbidden();

    // Super admin triggers a snapshot via web, then downloads it + direct exports.
    app.post("/governance/snapshots/trigger")
        .acting_as(&super_admin)
        .json(json!({ "kind": "json" }))
        .await
        .assert_redirect_to("/governance");
    let page = app.get("/governance").acting_as(&super_admin).await;
    page.assert_ok()
        .assert_inertia()
        .component("Governance/Index")
        .has_count("snapshot_status.recent_snapshots", 1)
        .equals("snapshot_status.recent_snapshots.0.format", "json")
        .equals("snapshot_status.recent_snapshots.0.status", "completed");
    let page_json = inertia_page_json(&page);
    let snapshot_id = page_json["props"]["snapshot_status"]["recent_snapshots"][0]["id"]
        .as_str()
        .expect("snapshot id")
        .to_owned();
    let download = app
        .get(format!("/governance/snapshots/{snapshot_id}/download"))
        .acting_as(&super_admin)
        .await;
    download
        .assert_ok()
        .assert_header("content-type", "application/json")
        .assert_header("cache-control", "private, no-store");
    app.get(format!("/governance/snapshots/{snapshot_id}/download"))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    let export_sql = app
        .get("/governance/snapshots/export-sql")
        .acting_as(&super_admin)
        .await;
    export_sql
        .assert_ok()
        .assert_header("content-type", "application/sql")
        .assert_header("cache-control", "private, no-store");
    let export_json = app
        .get("/governance/snapshots/export-json")
        .acting_as(&super_admin)
        .await;
    export_json
        .assert_ok()
        .assert_header("content-type", "application/json");
    app.post("/governance/snapshots/trigger")
        .acting_as(&admin)
        .json(json!({ "kind": "json" }))
        .await
        .assert_forbidden();

    // Factory reset web validation returns field errors, then resets and redirects to login.
    let wrong_phrase = app
        .post("/governance/factory-reset")
        .acting_as(&super_admin)
        .json(json!({ "password": "password", "phrase": "DELETE PERMANENTLY" }))
        .await;
    wrong_phrase
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.phrase", "Frasa konfirmasi tidak cocok.");
    let wrong_password = app
        .post("/governance/factory-reset")
        .acting_as(&super_admin)
        .json(json!({ "password": "wrong", "phrase": "FACTORY RESET" }))
        .await;
    wrong_password
        .assert_unprocessable()
        .assert_json_path("field_errors.password", "Password tidak sesuai.");
    app.post("/governance/factory-reset")
        .acting_as(&admin)
        .json(json!({ "password": "password", "phrase": "FACTORY RESET" }))
        .await
        .assert_forbidden();
    app.post("/governance/factory-reset")
        .acting_as(&super_admin)
        .json(json!({ "password": "password", "phrase": "RESET MY WORKSPACE DATA" }))
        .await
        .assert_redirect_to("/login");
    let general_count: Option<i64> =
        db::query!("SELECT count(*) AS count FROM projects WHERE workspace_id = {workspace_id} AND name = 'General'")
            .scalar::<i64>()
            .await?;
    assert_eq!(general_count.unwrap_or(0), 1);

    Ok(())
}
