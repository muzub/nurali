mod support;

use app::models::Project;
use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{
    create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo, set_feature_enabled,
};

const ZERO_UUID: &str = "00000000-0000-0000-0000-000000000000";

fn uuid(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid uuid")
}

async fn create_dataset(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/datasets").token(token).json(body).await;
    response.assert_created();
    response.json()
}

async fn other_workspace(_app: &Application) -> laravel::Result<(Uuid, Uuid, String)> {
    let workspace = create_workspace("Other Master", "other-master").await?;
    let admin = create_member(workspace, "other.master@nuralink.test", "Other Admin", "admin", &[]).await?;
    let token = "other-master-token";
    create_api_token(admin.user.id, workspace, token).await?;
    let project = Project::factory().for_workspace(workspace).create().await?;
    Ok((workspace, project.id, token.to_owned()))
}

fn timestamp(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

#[laravel::test]
async fn api_dataset_endpoints_require_a_bearer_token(app: Application) {
    let dataset_id = Uuid::nil();
    let cases = [
        ("GET", "/api/v1/datasets".to_owned()),
        ("GET", "/api/v1/datasets/page-links".to_owned()),
        ("POST", "/api/v1/datasets".to_owned()),
        ("GET", format!("/api/v1/datasets/{dataset_id}")),
        ("PUT", format!("/api/v1/datasets/{dataset_id}")),
        ("DELETE", format!("/api/v1/datasets/{dataset_id}")),
        ("GET", format!("/api/v1/datasets/{dataset_id}/lookup")),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            "POST" => app.post(&path).json(json!({})).await,
            "PUT" => app.put(&path).json(json!({})).await,
            _ => app.delete(&path).await,
        };
        response.assert_unauthorized().assert_json(json!({
            "code": "UNAUTHORIZED",
            "message": "Unauthenticated.",
        }));
    }
}

#[laravel::test]
async fn api_creates_first_immutable_snapshot_and_reads_detail(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Codes",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "007" }],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("dataset id").to_owned();
    assert_eq!(created["dataset"]["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(created["dataset"]["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(created["dataset"]["title"], "Codes");
    assert_eq!(created["dataset"]["description"], "");
    assert_eq!(created["dataset"]["key_column"], "ID");
    assert_eq!(created["dataset"]["columns"], json!(["ID"]));
    assert_eq!(created["dataset"]["version"], 1);
    assert_eq!(created["dataset"]["archived"], false);
    assert_eq!(created["dataset"]["row_count"], 1);
    assert!(created["dataset"]["created_at"].is_string());
    assert!(created["dataset"]["updated_at"].is_string());

    assert_eq!(created["version"]["dataset_id"], dataset_id.as_str());
    assert_eq!(created["version"]["version"], 1);
    assert_eq!(created["version"]["key_column"], "ID");
    assert_eq!(created["version"]["columns"], json!(["ID"]));
    assert_eq!(created["version"]["row_count"], 1);
    assert_eq!(created["version"]["rows"], json!([{ "ID": "007" }]));
    assert_eq!(created["version"]["created_by"], DEMO_ADMIN_ID);
    assert!(created["version"]["created_at"].is_string());

    app.assert_database_count("datasets", 1).await;
    app.assert_database_count("dataset_versions", 1).await;
    app.assert_database_count("dataset_rows", 1).await;
    let dataset_uuid = uuid(&dataset_id);
    let key_value: Option<String> =
        db::query!("SELECT key_value FROM dataset_rows WHERE version_id = (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_uuid} AND version = 1)")
            .select_one_as::<String>()
            .await?;
    assert_eq!(key_value.as_deref(), Some("007"));

    let second = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "  People  ",
            "description": "  Description  ",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "002", "Name": "Beta", "Ignored": "x" },
                { "ID": "001", "Name": "Alpha" },
            ],
        }),
    )
    .await;
    let second_id = second["dataset"]["id"].as_str().expect("second id").to_owned();
    assert_eq!(second["dataset"]["project_id"], DEMO_PROJECT_KEMAHASISWAAN_ID);
    assert_eq!(second["dataset"]["title"], "People");
    assert_eq!(second["dataset"]["description"], "Description");
    assert_eq!(second["dataset"]["key_column"], "ID");
    assert_eq!(second["dataset"]["row_count"], 2);
    assert_eq!(second["version"]["rows"][0]["ID"], "001");
    assert_eq!(second["version"]["rows"][1]["ID"], "002");
    assert_eq!(second["version"]["rows"][0]["Name"], "Alpha");
    assert_eq!(second["version"]["rows"][1]["Name"], "Beta");
    assert!(second["version"]["rows"][0].get("Ignored").is_none());

    app.get(format!("/api/v1/datasets/{second_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.id", second_id.as_str())
        .assert_json_path("dataset.title", "People")
        .assert_json_path("version.rows.0.ID", "001")
        .assert_json_path("version.rows.1.ID", "002");

    app.get("/api/v1/datasets/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = Uuid::nil();
    app.get(format!("/api/v1/datasets/{missing}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_dataset_project_scoping_defaults_and_cross_workspace_isolation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let other = other_workspace(&app).await?;
    let (_, other_project, other_token) = other;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-dataset-token").await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    let master_prodi = create_member(
        workspace_id,
        "master.prodi@nuralink.test",
        "Master Prodi",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_prodi.user.id, workspace_id, "master-prodi-token").await?;
    let master_none = create_member(
        workspace_id,
        "master.none@nuralink.test",
        "Master None",
        "master_only",
        &[],
    )
    .await?;
    create_api_token(master_none.user.id, workspace_id, "master-none-token").await?;

    let body = |project_id: Option<&str>| {
        let mut value = json!({
            "title": "Scoped",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        });
        if let Some(project_id) = project_id {
            value["project_id"] = json!(project_id);
        }
        value
    };

    app.post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(body(Some(&other_project.to_string())))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let missing_project = laravel::str::uuid7();
    app.post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(body(Some(&missing_project.to_string())))
        .await
        .assert_forbidden();

    app.post("/api/v1/datasets")
        .token("editor-dataset-token")
        .json(body(None))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let prodi_created = create_dataset(&app, "master-prodi-token", body(None)).await;
    assert_eq!(prodi_created["dataset"]["project_id"], DEMO_PROJECT_PRODI_ID);
    let prodi_dataset_id = prodi_created["dataset"]["id"].as_str().expect("id").to_owned();

    app.post("/api/v1/datasets")
        .token("master-prodi-token")
        .json(body(Some(DEMO_PROJECT_KEMAHASISWAAN_ID)))
        .await
        .assert_forbidden();

    let zero_created = create_dataset(&app, "master-none-token", body(None)).await;
    assert_eq!(zero_created["dataset"]["project_id"], ZERO_UUID);
    let zero_dataset_id = zero_created["dataset"]["id"].as_str().expect("id").to_owned();
    assert_eq!(zero_created["dataset"]["project_id"], ZERO_UUID);
    app.post("/api/v1/datasets")
        .token("master-none-token")
        .json(body(Some(DEMO_PROJECT_PRODI_ID)))
        .await
        .assert_forbidden();

    let other_created = create_dataset(
        &app,
        &other_token,
        json!({
            "project_id": other_project.to_string(),
            "title": "Other Dataset",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let other_dataset_id = other_created["dataset"]["id"].as_str().expect("id").to_owned();

    app.get(format!("/api/v1/datasets/{other_dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/datasets/{prodi_dataset_id}"))
        .token(&other_token)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.get(format!("/api/v1/datasets/{prodi_dataset_id}"))
        .token("master-prodi-token")
        .await
        .assert_ok()
        .assert_json_path("dataset.project_id", DEMO_PROJECT_PRODI_ID);
    app.get(format!("/api/v1/datasets/{zero_dataset_id}"))
        .token("master-prodi-token")
        .await
        .assert_ok()
        .assert_json_path("dataset.project_id", ZERO_UUID);
    app.get(format!("/api/v1/datasets/{zero_dataset_id}"))
        .token("master-none-token")
        .await
        .assert_ok();
    app.get(format!("/api/v1/datasets/{prodi_dataset_id}"))
        .token("master-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/datasets/{prodi_dataset_id}"))
        .token("editor-dataset-token")
        .await
        .assert_forbidden();

    let kemahasiswaan = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Kemahasiswaan Data",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["dataset"]["id"].as_str().expect("id").to_owned();
    app.get(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token("master-prodi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn api_dataset_create_validation_rejects_invalid_payloads(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Failed to parse JSON body");

    let base = |title: &str, key: &str, columns: serde_json::Value, rows: serde_json::Value| {
        json!({
            "title": title,
            "key_column": key,
            "columns": columns,
            "rows": rows,
        })
    };

    let cases = [
        (base("   ", "ID", json!(["ID"]), json!([{ "ID": "1" }])), "title"),
        (
            base("Empty Columns", "ID", json!([]), json!([{ "ID": "1" }])),
            "columns",
        ),
        (
            base("Duplicate Columns", "ID", json!(["ID", "ID"]), json!([{ "ID": "1" }])),
            "columns",
        ),
        (
            base(
                "Too Many Columns",
                "C0",
                json!((0..101).map(|index| format!("C{index}")).collect::<Vec<_>>()),
                json!([{ "C0": "1" }]),
            ),
            "columns",
        ),
        (
            base("Missing Key", "Nope", json!(["ID"]), json!([{ "ID": "1" }])),
            "key_column",
        ),
        (base("No Rows", "ID", json!(["ID"]), json!([])), "rows"),
        (base("Blank Key", "ID", json!(["ID"]), json!([{ "ID": " " }])), "rows"),
        (
            base(
                "Duplicate Key",
                "ID",
                json!(["ID"]),
                json!([{ "ID": "A" }, { "ID": " A " }]),
            ),
            "rows",
        ),
        (
            base(
                "Too Many Rows",
                "ID",
                json!(["ID"]),
                json!(
                    (0..10_001)
                        .map(|index| json!({ "ID": index.to_string() }))
                        .collect::<Vec<_>>()
                ),
            ),
            "rows",
        ),
        (
            base(
                "Too Large",
                "ID",
                json!(["ID", "Name"]),
                json!([{ "ID": "1", "Name": "a".repeat(5 * 1024 * 1024) }]),
            ),
            "rows",
        ),
    ];

    for (body, field) in cases {
        let response = app.post("/api/v1/datasets").token(DEMO_API_TOKEN).json(body).await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where(&format!("field_errors.{field}"), |message: String| !message.is_empty());
    }

    app.assert_database_count("datasets", 0).await;
    app.assert_database_count("dataset_versions", 0).await;
    app.assert_database_count("dataset_rows", 0).await;

    Ok(())
}

#[laravel::test]
async fn api_dataset_list_filters_visibility_ordering_permissions_and_feature(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let other = other_workspace(&app).await?;
    let (_, other_project, other_token) = other;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-list-datasets-token").await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(
        workspace_id,
        "create_edit_only",
        "Create Edit Only",
        &["create", "edit"],
    )
    .await?;
    create_role(workspace_id, "no_permissions", "No Permissions", &[]).await?;
    let master_prodi = create_member(
        workspace_id,
        "master.list@nuralink.test",
        "Master List",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_prodi.user.id, workspace_id, "master-list-token").await?;
    let master_none = create_member(
        workspace_id,
        "master.none.list@nuralink.test",
        "Master None List",
        "master_only",
        &[],
    )
    .await?;
    create_api_token(master_none.user.id, workspace_id, "master-none-list-token").await?;
    let create_edit = create_member(
        workspace_id,
        "create.edit.list@nuralink.test",
        "Create Edit",
        "create_edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(create_edit.user.id, workspace_id, "create-edit-list-token").await?;
    let no_permissions = create_member(
        workspace_id,
        "none.list@nuralink.test",
        "None List",
        "no_permissions",
        &[prodi],
    )
    .await?;
    create_api_token(no_permissions.user.id, workspace_id, "none-list-token").await?;

    create_dataset(
        &app,
        &other_token,
        json!({
            "project_id": other_project.to_string(),
            "title": "Foreign",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;

    let alpha = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Alpha",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let alpha_id = alpha["dataset"]["id"].as_str().expect("alpha id").to_owned();
    let beta = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Beta",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let beta_id = beta["dataset"]["id"].as_str().expect("beta id").to_owned();
    let global = create_dataset(
        &app,
        "master-none-list-token",
        json!({
            "title": "Global",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    assert_eq!(global["dataset"]["project_id"], ZERO_UUID);
    let global_id = global["dataset"]["id"].as_str().expect("global id").to_owned();

    app.put(format!("/api/v1/datasets/{alpha_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Alpha Updated",
            "description": "Updated",
            "expected_version": 1,
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_ok();

    let admin_list = app.get("/api/v1/datasets").token(DEMO_API_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_count_at("datasets", 3)
        .assert_json_path("datasets.0.id", alpha_id.as_str())
        .assert_json_path("datasets.0.title", "Alpha Updated");
    let admin_ids: Vec<String> = admin_list.json()["datasets"]
        .as_array()
        .expect("array")
        .iter()
        .map(|dataset| dataset["id"].as_str().expect("id").to_owned())
        .collect();
    assert!(admin_ids.contains(&beta_id));
    assert!(admin_ids.contains(&global_id));

    app.get("/api/v1/datasets?project_id=all")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 3);
    app.get("/api/v1/datasets?project_id=")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 3);
    app.get(format!("/api/v1/datasets?project_id={}", DEMO_PROJECT_PRODI_ID))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 1)
        .assert_json_path("datasets.0.id", alpha_id.as_str());
    app.get(format!("/api/v1/datasets?project_id={}", DEMO_PROJECT_KEMAHASISWAAN_ID))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 1)
        .assert_json_path("datasets.0.id", beta_id.as_str());
    app.get(format!("/api/v1/datasets?project_id={ZERO_UUID}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 1)
        .assert_json_path("datasets.0.id", global_id.as_str());

    app.get("/api/v1/datasets")
        .token("master-list-token")
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 2)
        .assert_json_path("datasets.0.id", alpha_id.as_str())
        .assert_json_path("datasets.1.id", global_id.as_str());
    app.get(format!("/api/v1/datasets?project_id={}", DEMO_PROJECT_PRODI_ID))
        .token("master-list-token")
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 1)
        .assert_json_path("datasets.0.id", alpha_id.as_str());
    app.get(format!("/api/v1/datasets?project_id={}", DEMO_PROJECT_KEMAHASISWAAN_ID))
        .token("master-list-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/datasets?project_id={ZERO_UUID}"))
        .token("master-list-token")
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 1)
        .assert_json_path("datasets.0.id", global_id.as_str());
    let unassigned = laravel::str::uuid7();
    app.get(format!("/api/v1/datasets?project_id={unassigned}"))
        .token("master-list-token")
        .await
        .assert_forbidden();
    app.get("/api/v1/datasets?project_id=not-a-uuid")
        .token("master-list-token")
        .await
        .assert_forbidden();

    for token in [
        "editor-list-datasets-token",
        "create-edit-list-token",
        "none-list-token",
    ] {
        app.get("/api/v1/datasets")
            .token(token)
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    app.get("/api/v1/datasets/page-links")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json(json!({ "links": {} }));
    app.get("/api/v1/datasets/page-links")
        .token("master-list-token")
        .await
        .assert_ok()
        .assert_json(json!({ "links": {} }));
    app.get("/api/v1/datasets/page-links")
        .token("editor-list-datasets-token")
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "master", false).await?;

    app.get("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/datasets/page-links")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.get("/api/v1/datasets")
        .token("master-list-token")
        .await
        .assert_forbidden();
    app.post("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Disabled",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn api_dataset_update_versions_preserves_description_and_exposes_immutable_snapshots(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Original",
            "description": "Original description",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "001", "Name": "Alpha" },
                { "ID": "002", "Name": "Beta" },
            ],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let created_at = timestamp(created["dataset"]["updated_at"].as_str().expect("updated_at"));

    let updated = app
        .put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": 1,
            "title": "  Updated  ",
            "description": null,
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "003", "Name": "Gamma" },
                { "ID": "001", "Name": "Alpha V2" },
            ],
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("dataset.version", 2)
        .assert_json_path("dataset.title", "Updated")
        .assert_json_path("dataset.description", "Original description")
        .assert_json_path("dataset.row_count", 2)
        .assert_json_path("version.version", 2)
        .assert_json_path("version.rows.0.ID", "001")
        .assert_json_path("version.rows.0.Name", "Alpha V2")
        .assert_json_path("version.rows.1.ID", "003")
        .assert_json_path("version.created_by", DEMO_ADMIN_ID);
    let updated_at = timestamp(updated.json()["dataset"]["updated_at"].as_str().expect("updated_at"));
    assert!(updated_at > created_at, "dataset update must advance updated_at");

    let dataset_uuid = uuid(&dataset_id);
    let versions: Vec<i32> =
        db::query!("SELECT version FROM dataset_versions WHERE dataset_id = {dataset_uuid} ORDER BY version ASC")
            .select_as::<i32>()
            .await?;
    assert_eq!(versions, vec![1, 2]);
    let version_one_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM dataset_rows
         WHERE version_id = (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_uuid} AND version = 1)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(version_one_count, Some(2));
    let version_one_name: Option<String> = db::query!(
        "SELECT data->>'Name' AS name FROM dataset_rows
         WHERE version_id = (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_uuid} AND version = 1)
           AND key_value = '001'"
    )
    .select_one_as::<String>()
    .await?;
    assert_eq!(version_one_name.as_deref(), Some("Alpha"));

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": 1,
            "title": "Stale",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "009", "Name": "Stale" }],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "VERSION_CONFLICT");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "V3",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "001", "Name": "Alpha V3" }],
        }))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 3)
        .assert_json_path("dataset.description", "Original description");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": 0,
            "title": "V4",
            "description": "   ",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "001", "Name": "Alpha V4" }],
        }))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 4)
        .assert_json_path("dataset.description", "");
    let stored_description: Option<String> = db::query!("SELECT description FROM datasets WHERE id = {dataset_uuid}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(stored_description.as_deref(), Some(""));

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": -5,
            "title": "V5",
            "description": null,
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "001", "Name": "Alpha V5" }],
        }))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 5)
        .assert_json_path("dataset.description", "");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": 5,
            "title": "Invalid",
            "columns": ["ID"],
            "key_column": "Missing",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.key_column", |message: String| !message.is_empty());

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.put("/api/v1/datasets/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Nope",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.put(format!("/api/v1/datasets/{missing}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Nope",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let version: Option<i32> = db::query!("SELECT version FROM datasets WHERE id = {dataset_uuid}")
        .select_one_as::<i32>()
        .await?;
    assert_eq!(version, Some(5));

    Ok(())
}

#[laravel::test]
async fn api_dataset_update_permissions_and_feature_gate(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-update-token").await?;
    create_role(workspace_id, "edit_only", "Edit Only", &["edit"]).await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "master_edit", "Master Edit", &["master", "edit"]).await?;
    let edit_prodi = create_member(
        workspace_id,
        "edit.prodi@nuralink.test",
        "Edit Prodi",
        "edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(edit_prodi.user.id, workspace_id, "edit-prodi-token").await?;
    let master_edit = create_member(
        workspace_id,
        "master.edit@nuralink.test",
        "Master Edit",
        "master_edit",
        &[prodi],
    )
    .await?;
    create_api_token(master_edit.user.id, workspace_id, "master-edit-token").await?;
    let edit_none = create_member(workspace_id, "edit.none@nuralink.test", "Edit None", "edit_only", &[]).await?;
    create_api_token(edit_none.user.id, workspace_id, "edit-none-token").await?;
    let master_only = create_member(
        workspace_id,
        "master.update@nuralink.test",
        "Master Update",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_only.user.id, workspace_id, "master-update-token").await?;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Shared",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("id").to_owned();

    let update_body = |title: &str, expected: i64| {
        json!({
            "title": title,
            "expected_version": expected,
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        })
    };

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token("master-update-token")
        .json(update_body("Denied", 1))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token("edit-none-token")
        .json(update_body("Denied", 1))
        .await
        .assert_forbidden();

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token("edit-prodi-token")
        .json(update_body("Denied", 1))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token("master-edit-token")
        .json(update_body("Edited", 1))
        .await
        .assert_ok()
        .assert_json_path("dataset.title", "Edited")
        .assert_json_path("dataset.version", 2);

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token("editor-update-token")
        .json(update_body("Editor Edited", 2))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(update_body("Admin Edited", 2))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 3)
        .assert_json_path("dataset.title", "Admin Edited");

    let kemahasiswaan = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Kemahasiswaan",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["dataset"]["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token("master-edit-token")
        .json(update_body("Denied", 1))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token("edit-prodi-token")
        .json(update_body("Denied", 1))
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "master", false).await?;
    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(update_body("Disabled", 3))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_dataset_archive_hides_list_updates_timestamp_and_enforces_permissions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (_, other_project, other_token) = other_workspace(&app).await?;

    create_role(workspace_id, "delete_only", "Delete Only", &["deleteOwn"]).await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "master_delete", "Master Delete", &["master", "deleteOwn"]).await?;
    let delete_prodi = create_member(
        workspace_id,
        "delete.prodi@nuralink.test",
        "Delete Prodi",
        "delete_only",
        &[prodi],
    )
    .await?;
    create_api_token(delete_prodi.user.id, workspace_id, "delete-prodi-token").await?;
    let master_delete = create_member(
        workspace_id,
        "master.delete@nuralink.test",
        "Master Delete",
        "master_delete",
        &[prodi],
    )
    .await?;
    create_api_token(master_delete.user.id, workspace_id, "master-delete-prodi-token").await?;
    let master_only = create_member(
        workspace_id,
        "master.archive@nuralink.test",
        "Master Archive",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_only.user.id, workspace_id, "master-archive-token").await?;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Archive Me",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("id").to_owned();
    let before = timestamp(created["dataset"]["updated_at"].as_str().expect("updated_at"));
    let dataset_uuid = uuid(&dataset_id);

    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token("master-archive-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token("delete-prodi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let response = app
        .delete(format!("/api/v1/datasets/{dataset_id}"))
        .token("master-delete-prodi-token")
        .await;
    response.assert_no_content();

    let archived: Option<bool> = db::query!("SELECT archived FROM datasets WHERE id = {dataset_uuid}")
        .select_one_as::<bool>()
        .await?;
    assert_eq!(archived, Some(true));
    let after: Option<Timestamp> = db::query!("SELECT updated_at FROM datasets WHERE id = {dataset_uuid}")
        .select_one_as::<Timestamp>()
        .await?;
    assert!(after.expect("updated_at") > before, "archive must advance updated_at");

    app.get("/api/v1/datasets")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("datasets", 0);

    app.get(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("dataset.archived", true);

    app.delete(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let kemahasiswaan = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Other Project",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["dataset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token("master-delete-prodi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token("delete-prodi-token")
        .await
        .assert_forbidden();
    app.delete(format!("/api/v1/datasets/{kemahasiswaan_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();

    let other_created = create_dataset(
        &app,
        &other_token,
        json!({
            "project_id": other_project.to_string(),
            "title": "Foreign Archive",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let other_id = other_created["dataset"]["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/datasets/{other_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let feature_created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Feature Archive",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let feature_id = feature_created["dataset"]["id"].as_str().expect("id").to_owned();
    set_feature_enabled(workspace_id, "master", false).await?;
    app.delete(format!("/api/v1/datasets/{feature_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_dataset_lookup_requires_auth_master_permission_feature_and_project_access(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (_, other_project, other_token) = other_workspace(&app).await?;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-lookup-token").await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    let master_prodi = create_member(
        workspace_id,
        "master.lookup@nuralink.test",
        "Master Lookup",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_prodi.user.id, workspace_id, "master-lookup-token").await?;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Lookup Codes",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "AB7", "Name": "Blue" }],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("id").to_owned();

    app.get(format!("/api/v1/datasets/{dataset_id}/lookup?key=ab7"))
        .token("editor-lookup-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get(format!("/api/v1/datasets/{dataset_id}/lookup?key=ab7"))
        .token("master-lookup-token")
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("key", "ab7")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 1)
        .assert_json_path("data.ID", "AB7")
        .assert_json_path("data.Name", "Blue");

    let kemahasiswaan = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "title": "Restricted",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "X" }],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["dataset"]["id"].as_str().expect("id").to_owned();
    app.get(format!("/api/v1/datasets/{kemahasiswaan_id}/lookup?key=X"))
        .token("master-lookup-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/datasets/{missing}/lookup?key=X"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_created = create_dataset(
        &app,
        &other_token,
        json!({
            "project_id": other_project.to_string(),
            "title": "Foreign Lookup",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "X" }],
        }),
    )
    .await;
    let other_id = other_created["dataset"]["id"].as_str().expect("id").to_owned();
    app.get(format!("/api/v1/datasets/{other_id}/lookup?key=X"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.get("/api/v1/datasets/not-a-uuid/lookup?key=X")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    set_feature_enabled(workspace_id, "master", false).await?;
    app.get(format!("/api/v1/datasets/{dataset_id}/lookup?key=ab7"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_dataset_lookup_matches_casefolded_trimmed_keys_and_pins_versions(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_dataset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Lookup",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "AB7", "Name": "Blue" },
                { "ID": "001", "Name": "Leading" },
            ],
        }),
    )
    .await;
    let dataset_id = created["dataset"]["id"].as_str().expect("id").to_owned();
    let base = format!("/api/v1/datasets/{dataset_id}/lookup");

    app.get(format!("{base}?key=ab7"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("key", "ab7")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 1)
        .assert_json_path("data.ID", "AB7")
        .assert_json_path("data.Name", "Blue");

    app.get(format!("{base}?key=%20ab7%20&version=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("key", " ab7 ")
        .assert_json_path("version", 1)
        .assert_json_path("data.Name", "Blue");

    app.get(format!("{base}?key=ab7&key_column=Name"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("data.Name", "Blue");

    app.get(format!("{base}?key=001"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("data.Name", "Leading");
    app.get(format!("{base}?key=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "1")
        .assert_json_path("version", 1)
        .assert_json_missing_path("data");

    app.get(format!("{base}?key=%20%20"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "  ")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 1)
        .assert_json_missing_path("data");

    app.get(format!("{base}?key="))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "")
        .assert_json_path("version", 1)
        .assert_json_missing_path("data");

    app.get(format!("{base}?key=missing"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "missing")
        .assert_json_path("version", 1)
        .assert_json_missing_path("data");

    for query in ["version=0", "version=-3", "version=abc", "version="] {
        app.get(format!("{base}?key=ab7&{query}"))
            .token(DEMO_API_TOKEN)
            .await
            .assert_ok()
            .assert_json_path("found", true)
            .assert_json_path("version", 1)
            .assert_json_path("data.Name", "Blue");
    }

    app.get(format!("{base}?key=ab7&version=99"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("key", "ab7")
        .assert_json_path("dataset_id", dataset_id.as_str())
        .assert_json_path("version", 99)
        .assert_json_missing_path("data");

    app.put(format!("/api/v1/datasets/{dataset_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_version": 1,
            "title": "Lookup",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "AB7", "Name": "Blue V2" },
                { "ID": "NEW", "Name": "New" },
            ],
        }))
        .await
        .assert_ok()
        .assert_json_path("dataset.version", 2);

    app.get(format!("{base}?key=ab7&version=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("version", 1)
        .assert_json_path("data.Name", "Blue");
    app.get(format!("{base}?key=ab7&version=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("version", 2)
        .assert_json_path("data.Name", "Blue V2");
    app.get(format!("{base}?key=ab7"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("version", 1)
        .assert_json_path("data.Name", "Blue");
    app.get(format!("{base}?key=NEW&version=1"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", false)
        .assert_json_path("version", 1)
        .assert_json_missing_path("data");
    app.get(format!("{base}?key=new&version=2"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("found", true)
        .assert_json_path("key", "new")
        .assert_json_path("version", 2)
        .assert_json_path("data.ID", "NEW")
        .assert_json_path("data.Name", "New");

    Ok(())
}
