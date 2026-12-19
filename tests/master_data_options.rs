mod support;

use app::models::Project;
use app::seeders::{
    DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_ARSIP_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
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

fn timestamp(raw: &str) -> Timestamp {
    raw.parse().expect("valid timestamp")
}

async fn create_option_list(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/option-lists").token(token).json(body).await;
    response.assert_created();
    response.json()
}

async fn foreign_workspace(_app: &Application) -> laravel::Result<(Uuid, String)> {
    let workspace = create_workspace("Foreign Options", "foreign-options").await?;
    let admin = create_member(
        workspace,
        "foreign.options@nuralink.test",
        "Foreign Admin",
        "admin",
        &[],
    )
    .await?;
    let token = "foreign-options-token";
    create_api_token(admin.user.id, workspace, token).await?;
    let project = Project::factory().for_workspace(workspace).create().await?;
    Ok((project.id, token.to_owned()))
}

#[laravel::test]
async fn api_option_list_endpoints_require_a_bearer_token(app: Application) {
    let option_list_id = Uuid::nil();
    let cases = [
        ("GET", "/api/v1/option-lists".to_owned()),
        ("POST", "/api/v1/option-lists".to_owned()),
        ("PUT", format!("/api/v1/option-lists/{option_list_id}")),
        ("PUT", format!("/api/v1/option-lists/{option_list_id}/publication")),
        ("DELETE", format!("/api/v1/option-lists/{option_list_id}")),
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
async fn api_creates_option_list_with_normalization_defaults_conflict_and_permissions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (foreign_project, foreign_token) = foreign_workspace(&app).await?;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-options-token").await?;
    create_role(
        workspace_id,
        "create_edit_only",
        "Create Edit Only",
        &["create", "edit"],
    )
    .await?;
    let create_edit = create_member(
        workspace_id,
        "create.edit.options@nuralink.test",
        "Create Edit Options",
        "create_edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(create_edit.user.id, workspace_id, "create-edit-options-token").await?;

    let created = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "name": " Groups ", "options": [" A ", "", "B", "  "] }),
    )
    .await;
    let option_list_id = created["id"].as_str().expect("id").to_owned();
    assert!(Uuid::parse_str(&option_list_id).is_ok());
    assert_eq!(created["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(created["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(created["name"], "Groups");
    assert_eq!(created["options"], json!(["A", "B"]));
    assert!(created["created_at"].is_string());
    assert!(created["updated_at"].is_string());
    assert_eq!(
        created["publication"],
        json!({ "official": false, "aliases": [], "projects": [], "parents": {} })
    );

    let explicit = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Jurusan",
            "options": ["X"],
        }),
    )
    .await;
    assert_eq!(explicit["project_id"], DEMO_PROJECT_KEMAHASISWAAN_ID);

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "   ", "options": ["A"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.name", "name is required");

    for options in [json!([]), json!([" ", ""]), json!(["   "])] {
        app.post("/api/v1/option-lists")
            .token(DEMO_API_TOKEN)
            .json(json!({ "name": "Empty", "options": options }))
            .await
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED")
            .assert_json_path_where("field_errors.options", |message: String| !message.is_empty());
    }

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "No Options" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.options", |message: String| !message.is_empty());

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "options": ["A"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.name", "name is required");

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    let missing_project = laravel::str::uuid7();
    for project in [foreign_project.to_string(), missing_project.to_string()] {
        app.post("/api/v1/option-lists")
            .token(DEMO_API_TOKEN)
            .json(json!({ "project_id": project, "name": "Nope", "options": ["A"] }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    for token in ["editor-options-token", "create-edit-options-token"] {
        app.post("/api/v1/option-lists")
            .token(token)
            .json(json!({ "name": "Denied", "options": ["A"] }))
            .await
            .assert_forbidden()
            .assert_json_path("code", "FORBIDDEN");
    }

    let foreign_created =
        create_option_list(&app, &foreign_token, json!({ "name": "Foreign", "options": ["A"] })).await;
    assert!(foreign_created["id"].is_string());

    let official = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Kategori", "options": ["A"] }),
    )
    .await;
    let official_id = official["id"].as_str().expect("official id").to_owned();
    let official_updated_at = official["updated_at"].as_str().expect("updated_at").to_owned();
    app.put(format!("/api/v1/option-lists/{official_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": official_updated_at,
            "official": true,
            "aliases": ["cat"],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_ok()
        .assert_json_path("publication.official", true);

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "kategori", "options": ["A"] }))
        .await
        .assert_status(409)
        .assert_json_path("code", "OFFICIAL_LIST_EXISTS");
    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "CAT", "options": ["A"] }))
        .await
        .assert_status(409)
        .assert_json_path("code", "OFFICIAL_LIST_EXISTS");
    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "KATEGORI",
            "options": ["A"],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "OFFICIAL_LIST_EXISTS");

    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Other", "options": ["A"] }))
        .await
        .assert_created();

    set_feature_enabled(workspace_id, "master", false).await?;
    app.post("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Disabled", "options": ["A"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let stored: Option<i64> =
        db::query!("SELECT count(*) AS count FROM option_lists WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(stored, Some(4));

    Ok(())
}

#[laravel::test]
async fn api_updates_option_list_with_optimistic_timestamp_and_official_conflict(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (_, foreign_token) = foreign_workspace(&app).await?;

    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "edit_only", "Edit Only", &["edit"]).await?;
    create_role(workspace_id, "master_edit", "Master Edit", &["master", "edit"]).await?;
    let master_only = create_member(
        workspace_id,
        "master.options@nuralink.test",
        "Master Options",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_only.user.id, workspace_id, "master-options-token").await?;
    let edit_prodi = create_member(
        workspace_id,
        "edit.options@nuralink.test",
        "Edit Options",
        "edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(edit_prodi.user.id, workspace_id, "edit-options-token").await?;
    let master_edit = create_member(
        workspace_id,
        "master.edit.options@nuralink.test",
        "Master Edit Options",
        "master_edit",
        &[prodi],
    )
    .await?;
    create_api_token(master_edit.user.id, workspace_id, "master-edit-options-token").await?;
    let edit_none = create_member(
        workspace_id,
        "edit.none.options@nuralink.test",
        "Edit None Options",
        "edit_only",
        &[],
    )
    .await?;
    create_api_token(edit_none.user.id, workspace_id, "edit-none-options-token").await?;

    let created = create_option_list(&app, DEMO_API_TOKEN, json!({ "name": "Groups", "options": ["A", "B"] })).await;
    let option_list_id = created["id"].as_str().expect("id").to_owned();
    let t1 = created["updated_at"].as_str().expect("updated_at").to_owned();

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "name": "Groups", "options": ["A"] }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_VERSION");

    for expected in ["", "   ", "not-a-timestamp"] {
        app.put(format!("/api/v1/option-lists/{option_list_id}"))
            .token(DEMO_API_TOKEN)
            .json(json!({ "expected_updated_at": expected, "name": "Groups", "options": ["A"] }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_VERSION");
    }

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": "2000-01-01T00:00:00Z",
            "name": "Groups",
            "options": ["A"],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "VERSION_CONFLICT");

    let updated = app
        .put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t1,
            "name": "  Updated  ",
            "options": [" C ", "", "D"],
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("name", "Updated")
        .assert_json_path("options", json!(["C", "D"]))
        .assert_json_path("project_id", DEMO_PROJECT_PRODI_ID);
    let t2 = updated.json()["updated_at"].as_str().expect("updated_at").to_owned();
    assert!(
        timestamp(&t2) > timestamp(&t1),
        "option list edit must advance updated_at"
    );

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t1,
            "name": "Stale",
            "options": ["A"],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "VERSION_CONFLICT");

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t2, "name": "   ", "options": ["A"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.name", "name is required");

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t2, "name": "Updated", "options": ["  "] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path_where("field_errors.options", |message: String| !message.is_empty());

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token("master-options-token")
        .json(json!({ "expected_updated_at": t2, "name": "Denied", "options": ["A"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token("edit-none-options-token")
        .json(json!({ "expected_updated_at": t2, "name": "Denied", "options": ["A"] }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token("edit-options-token")
        .json(json!({ "expected_updated_at": t2, "name": "Denied", "options": ["A"] }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let edited = app
        .put(format!("/api/v1/option-lists/{option_list_id}"))
        .token("master-edit-options-token")
        .json(json!({ "expected_updated_at": t2, "name": "By Edit", "options": ["A"] }))
        .await;
    edited
        .assert_ok()
        .assert_json_path("name", "By Edit")
        .assert_json_path("options", json!(["A"]));
    let t3 = edited.json()["updated_at"].as_str().expect("updated_at").to_owned();
    assert!(timestamp(&t3) > timestamp(&t2));

    let missing = laravel::str::uuid7();
    app.put(format!("/api/v1/option-lists/{missing}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t3, "name": "Missing", "options": ["A"] }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let foreign_created =
        create_option_list(&app, &foreign_token, json!({ "name": "Foreign", "options": ["A"] })).await;
    let foreign_id = foreign_created["id"].as_str().expect("foreign id").to_owned();
    app.put(format!("/api/v1/option-lists/{foreign_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": foreign_created["updated_at"],
            "name": "Hijacked",
            "options": ["A"],
        }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let kemahasiswaan = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Kemahasiswaan",
            "options": ["A"],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{kemahasiswaan_id}"))
        .token("master-edit-options-token")
        .json(json!({
            "expected_updated_at": kemahasiswaan["updated_at"],
            "name": "Denied",
            "options": ["A"],
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let region = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Region", "options": ["X"] }),
    )
    .await;
    let region_id = region["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{region_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": region["updated_at"],
            "official": true,
            "aliases": ["reg"],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_ok();

    let zone = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Zone", "options": ["Y"] }),
    )
    .await;
    let zone_id = zone["id"].as_str().expect("id").to_owned();
    let zone_published = app
        .put(format!("/api/v1/option-lists/{zone_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": zone["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [],
            "parents": {},
        }))
        .await;
    zone_published
        .assert_ok()
        .assert_json_path("publication.official", true);
    let zone_updated_at = zone_published.json()["updated_at"]
        .as_str()
        .expect("updated_at")
        .to_owned();

    app.put(format!("/api/v1/option-lists/{zone_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": zone_updated_at,
            "name": "Region",
            "options": ["Y"],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "OFFICIAL_OPTION_LIST_EXISTS");
    app.put(format!("/api/v1/option-lists/{zone_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": zone_updated_at,
            "name": "REG",
            "options": ["Y"],
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "OFFICIAL_OPTION_LIST_EXISTS");
    app.put(format!("/api/v1/option-lists/{zone_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": zone_updated_at,
            "name": "Zone Renamed",
            "options": ["Y"],
        }))
        .await
        .assert_ok()
        .assert_json_path("name", "Zone Renamed");

    let current_time: Option<Timestamp> = db::query!("SELECT updated_at FROM option_lists WHERE id = {option_list_id}")
        .select_one_as::<Timestamp>()
        .await?;
    assert!(current_time.is_some());

    set_feature_enabled(workspace_id, "master", false).await?;
    app.put(format!("/api/v1/option-lists/{option_list_id}"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t3, "name": "Disabled", "options": ["A"] }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_option_list_publication_validates_conflicts_resets_and_permissions(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (foreign_project, foreign_token) = foreign_workspace(&app).await?;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-publish-token").await?;
    create_role(workspace_id, "settings_only", "Settings Only", &["settings"]).await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "publisher", "Publisher", &["settings", "master"]).await?;
    let settings_only = create_member(
        workspace_id,
        "settings.options@nuralink.test",
        "Settings Options",
        "settings_only",
        &[prodi],
    )
    .await?;
    create_api_token(settings_only.user.id, workspace_id, "settings-options-token").await?;
    let master_only = create_member(
        workspace_id,
        "master.publish@nuralink.test",
        "Master Publish",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_only.user.id, workspace_id, "master-publish-token").await?;
    let publisher = create_member(
        workspace_id,
        "publisher.options@nuralink.test",
        "Publisher Options",
        "publisher",
        &[prodi],
    )
    .await?;
    create_api_token(publisher.user.id, workspace_id, "publisher-options-token").await?;

    let created = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Groups", "options": ["A", "B"] }),
    )
    .await;
    let option_list_id = created["id"].as_str().expect("id").to_owned();
    let t1 = created["updated_at"].as_str().expect("updated_at").to_owned();
    let publication_url = format!("/api/v1/option-lists/{option_list_id}/publication");

    app.put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "official": true }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    for expected in ["", "not-a-timestamp"] {
        app.put(&publication_url)
            .token(DEMO_API_TOKEN)
            .json(json!({ "expected_updated_at": expected, "official": true }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
    }

    let too_many_aliases: Vec<String> = (0..21).map(|index| format!("alias{index}")).collect();
    app.put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t1,
            "official": true,
            "aliases": too_many_aliases,
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_PUBLICATION");

    let too_many_projects: Vec<String> = (0..101).map(|_| DEMO_PROJECT_PRODI_ID.to_owned()).collect();
    app.put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t1,
            "official": true,
            "projects": too_many_projects,
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "INVALID_PUBLICATION");

    for body in [
        json!({
            "expected_updated_at": t1,
            "official": true,
            "aliases": ["a".repeat(151)],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "aliases": ["Region", " region "],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "projects": [ZERO_UUID],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "projects": [laravel::str::uuid7().to_string()],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "projects": [foreign_project.to_string()],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "projects": [DEMO_PROJECT_ARSIP_ID],
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "parents": { "C": "Parent" },
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "parents": { "A": "   " },
        }),
        json!({
            "expected_updated_at": t1,
            "official": true,
            "parents": { "A": "x".repeat(256) },
        }),
        json!({
            "expected_updated_at": t1,
            "official": false,
            "aliases": (0..21).map(|index| format!("alias{index}")).collect::<Vec<_>>(),
        }),
    ] {
        app.put(&publication_url)
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_json_path("code", "INVALID_PUBLICATION");
    }

    app.get("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("option_lists.0.publication.official", false);

    let published = app
        .put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t1,
            "official": true,
            "aliases": [" Grp ", "", "Group"],
            "projects": [DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_KEMAHASISWAAN_ID],
            "parents": { "A": " Parent A " },
        }))
        .await;
    published
        .assert_ok()
        .assert_json_path("publication.official", true)
        .assert_json_path("publication.aliases", json!(["Grp", "Group"]))
        .assert_json_path("publication.projects.0", DEMO_PROJECT_PRODI_ID)
        .assert_json_path("publication.projects.1", DEMO_PROJECT_KEMAHASISWAAN_ID)
        .assert_json_path("publication.parents.A", "Parent A");
    let t2 = published.json()["updated_at"].as_str().expect("updated_at").to_owned();
    assert!(timestamp(&t2) > timestamp(&t1), "publication must advance updated_at");

    let long_alias = "a".repeat(150);
    let republished = app
        .put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t2,
            "official": true,
            "aliases": [long_alias],
            "projects": [DEMO_PROJECT_PRODI_ID],
            "parents": {},
        }))
        .await;
    republished
        .assert_ok()
        .assert_json_path("publication.aliases", json!([long_alias]));
    let t3 = republished.json()["updated_at"]
        .as_str()
        .expect("updated_at")
        .to_owned();
    assert!(timestamp(&t3) > timestamp(&t2));

    let reset = app
        .put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": t3,
            "official": false,
            "aliases": ["Ignored"],
            "projects": [DEMO_PROJECT_PRODI_ID],
            "parents": { "A": "Ignored" },
        }))
        .await;
    reset.assert_ok().assert_json_path(
        "publication",
        json!({ "official": false, "aliases": [], "projects": [], "parents": {} }),
    );
    let t4 = reset.json()["updated_at"].as_str().expect("updated_at").to_owned();
    assert!(timestamp(&t4) > timestamp(&t3));

    app.put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t1, "official": true }))
        .await
        .assert_status(409)
        .assert_json_path("code", "PUBLICATION_CONFLICT");

    app.put(&publication_url)
        .token("settings-options-token")
        .json(json!({ "expected_updated_at": t4, "official": false }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(&publication_url)
        .token("master-publish-token")
        .json(json!({ "expected_updated_at": t4, "official": false }))
        .await
        .assert_forbidden();
    app.put(&publication_url)
        .token("editor-publish-token")
        .json(json!({ "expected_updated_at": t4, "official": false }))
        .await
        .assert_forbidden();

    let region = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Region", "options": ["X"] }),
    )
    .await;
    let region_id = region["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{region_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": region["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_ok();

    let zone = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Zone", "options": ["A"] }),
    )
    .await;
    let zone_id = zone["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{zone_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": zone["updated_at"],
            "official": true,
            "aliases": ["region"],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_status(409)
        .assert_json_path("code", "PUBLICATION_CONFLICT");

    let zone_uuid = Uuid::parse_str(&zone_id).expect("zone uuid");
    let zone_unchanged: Option<bool> = db::query!(
        "SELECT COALESCE((publication->>'official')::boolean, false) AS official FROM option_lists
         WHERE id = {zone_uuid}"
    )
    .select_one_as::<bool>()
    .await?;
    assert_eq!(zone_unchanged, Some(false));

    let kemahasiswaan = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Restricted Source",
            "options": ["A"],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{kemahasiswaan_id}/publication"))
        .token("publisher-options-token")
        .json(json!({
            "expected_updated_at": kemahasiswaan["updated_at"],
            "official": false,
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let missing = laravel::str::uuid7();
    app.put(format!("/api/v1/option-lists/{missing}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t4, "official": false }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let foreign_created =
        create_option_list(&app, &foreign_token, json!({ "name": "Foreign", "options": ["A"] })).await;
    let foreign_id = foreign_created["id"].as_str().expect("id").to_owned();
    app.put(format!("/api/v1/option-lists/{foreign_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": foreign_created["updated_at"],
            "official": false,
        }))
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    set_feature_enabled(workspace_id, "master", false).await?;
    app.put(&publication_url)
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_updated_at": t4, "official": false }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_option_list_visibility_filters_ordering_permissions_and_feature(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (_, foreign_token) = foreign_workspace(&app).await?;

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-list-options-token").await?;
    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "create_only", "Create Only", &["create"]).await?;
    create_role(workspace_id, "edit_only", "Edit Only", &["edit"]).await?;
    create_role(workspace_id, "no_permissions", "No Permissions", &[]).await?;

    let master_prodi = create_member(
        workspace_id,
        "master.list.options@nuralink.test",
        "Master List Options",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_prodi.user.id, workspace_id, "master-list-options-token").await?;
    let master_none = create_member(
        workspace_id,
        "master.none.options@nuralink.test",
        "Master None Options",
        "master_only",
        &[],
    )
    .await?;
    create_api_token(master_none.user.id, workspace_id, "master-none-options-token").await?;
    let create_prodi = create_member(
        workspace_id,
        "create.list.options@nuralink.test",
        "Create List Options",
        "create_only",
        &[prodi],
    )
    .await?;
    create_api_token(create_prodi.user.id, workspace_id, "create-list-options-token").await?;
    let edit_prodi = create_member(
        workspace_id,
        "edit.list.options@nuralink.test",
        "Edit List Options",
        "edit_only",
        &[prodi],
    )
    .await?;
    create_api_token(edit_prodi.user.id, workspace_id, "edit-list-options-token").await?;
    let none = create_member(
        workspace_id,
        "none.list.options@nuralink.test",
        "None List Options",
        "no_permissions",
        &[prodi],
    )
    .await?;
    create_api_token(none.user.id, workspace_id, "none-list-options-token").await?;

    create_option_list(
        &app,
        &foreign_token,
        json!({ "name": "Foreign Local", "options": ["F"] }),
    )
    .await;

    create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Alpha Local", "options": ["A"] }),
    )
    .await;
    create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Beta Kemahasiswaan",
            "options": ["B"],
        }),
    )
    .await;
    let zero = create_option_list(
        &app,
        "master-none-options-token",
        json!({ "name": "Zero Global", "options": ["Z"] }),
    )
    .await;
    assert_eq!(zero["project_id"], ZERO_UUID);

    let shared = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Delta Shared",
            "options": ["D"],
        }),
    )
    .await;
    let shared_id = shared["id"].as_str().expect("shared id").to_owned();
    let shared_published = app
        .put(format!("/api/v1/option-lists/{shared_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": shared["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_KEMAHASISWAAN_ID],
            "parents": {},
        }))
        .await;
    shared_published.assert_ok().assert_json_path(
        "publication.projects",
        json!([DEMO_PROJECT_PRODI_ID, DEMO_PROJECT_KEMAHASISWAAN_ID]),
    );

    let unshared = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Gamma Unshared",
            "options": ["G"],
        }),
    )
    .await;
    let unshared_id = unshared["id"].as_str().expect("unshared id").to_owned();
    app.put(format!("/api/v1/option-lists/{unshared_id}/publication"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_updated_at": unshared["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_ok();

    let admin_list = app.get("/api/v1/option-lists").token(DEMO_API_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_count_at("option_lists", 5)
        .assert_json_path("option_lists.0.name", "Alpha Local")
        .assert_json_path("option_lists.1.name", "Beta Kemahasiswaan")
        .assert_json_path("option_lists.2.name", "Delta Shared")
        .assert_json_path("option_lists.3.name", "Gamma Unshared")
        .assert_json_path("option_lists.4.name", "Zero Global");

    app.get("/api/v1/option-lists?project_id=all")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 5);
    app.get("/api/v1/option-lists?project_id=")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 5);
    app.get(format!("/api/v1/option-lists?project_id={}", DEMO_PROJECT_PRODI_ID))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 2)
        .assert_json_path("option_lists.0.name", "Alpha Local")
        .assert_json_path("option_lists.1.name", "Delta Shared");
    app.get(format!(
        "/api/v1/option-lists?project_id={}",
        DEMO_PROJECT_KEMAHASISWAAN_ID
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_count_at("option_lists", 3)
    .assert_json_path("option_lists.0.name", "Beta Kemahasiswaan")
    .assert_json_path("option_lists.1.name", "Delta Shared")
    .assert_json_path("option_lists.2.name", "Gamma Unshared");
    app.get(format!("/api/v1/option-lists?project_id={ZERO_UUID}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 1)
        .assert_json_path("option_lists.0.name", "Zero Global");

    let scoped = app.get("/api/v1/option-lists").token("master-list-options-token").await;
    scoped
        .assert_ok()
        .assert_json_count_at("option_lists", 3)
        .assert_json_path("option_lists.0.name", "Alpha Local")
        .assert_json_path("option_lists.1.name", "Delta Shared")
        .assert_json_path("option_lists.1.publication.projects", json!([DEMO_PROJECT_PRODI_ID]))
        .assert_json_path("option_lists.2.name", "Zero Global");
    assert!(!scoped.text().contains("Beta Kemahasiswaan"));
    assert!(!scoped.text().contains("Gamma Unshared"));

    app.get(format!("/api/v1/option-lists?project_id={}", DEMO_PROJECT_PRODI_ID))
        .token("master-list-options-token")
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 2)
        .assert_json_path("option_lists.0.name", "Alpha Local")
        .assert_json_path("option_lists.1.name", "Delta Shared");
    app.get(format!(
        "/api/v1/option-lists?project_id={}",
        DEMO_PROJECT_KEMAHASISWAAN_ID
    ))
    .token("master-list-options-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/option-lists?project_id={ZERO_UUID}"))
        .token("master-list-options-token")
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 1)
        .assert_json_path("option_lists.0.name", "Zero Global");
    app.get("/api/v1/option-lists?project_id=not-a-uuid")
        .token("master-list-options-token")
        .await
        .assert_forbidden();

    app.get("/api/v1/option-lists")
        .token("master-none-options-token")
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 1)
        .assert_json_path("option_lists.0.name", "Zero Global");
    app.get(format!("/api/v1/option-lists?project_id={}", DEMO_PROJECT_PRODI_ID))
        .token("master-none-options-token")
        .await
        .assert_forbidden();

    for token in [
        "editor-list-options-token",
        "create-list-options-token",
        "edit-list-options-token",
    ] {
        app.get("/api/v1/option-lists").token(token).await.assert_ok();
    }
    app.get("/api/v1/option-lists")
        .token("none-list-options-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    set_feature_enabled(workspace_id, "master", false).await?;
    app.get("/api/v1/option-lists?project_id=all")
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/option-lists")
        .token("edit-list-options-token")
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn api_option_list_delete_permissions_scope_and_feature_gate(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let (_, foreign_token) = foreign_workspace(&app).await?;

    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    create_role(workspace_id, "delete_only", "Delete Only", &["deleteOwn"]).await?;
    create_role(workspace_id, "master_delete", "Master Delete", &["master", "deleteOwn"]).await?;
    let master_only = create_member(
        workspace_id,
        "master.delete.options@nuralink.test",
        "Master Delete Options",
        "master_only",
        &[prodi],
    )
    .await?;
    create_api_token(master_only.user.id, workspace_id, "master-delete-options-token").await?;
    let delete_prodi = create_member(
        workspace_id,
        "delete.options@nuralink.test",
        "Delete Options",
        "delete_only",
        &[prodi],
    )
    .await?;
    create_api_token(delete_prodi.user.id, workspace_id, "delete-options-token").await?;
    let master_delete = create_member(
        workspace_id,
        "master.delete.pair@nuralink.test",
        "Master Delete Pair",
        "master_delete",
        &[prodi],
    )
    .await?;
    create_api_token(master_delete.user.id, workspace_id, "master-delete-pair-token").await?;

    let created = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Delete Me", "options": ["A"] }),
    )
    .await;
    let option_list_id = created["id"].as_str().expect("id").to_owned();

    app.delete(format!("/api/v1/option-lists/{option_list_id}"))
        .token("master-delete-options-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.delete(format!("/api/v1/option-lists/{option_list_id}"))
        .token("delete-options-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.delete(format!("/api/v1/option-lists/{option_list_id}"))
        .token("master-delete-pair-token")
        .await
        .assert_no_content();

    app.get("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("option_lists", 0);

    app.delete(format!("/api/v1/option-lists/{option_list_id}"))
        .token("master-delete-pair-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let kemahasiswaan = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID,
            "name": "Other Project",
            "options": ["A"],
        }),
    )
    .await;
    let kemahasiswaan_id = kemahasiswaan["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/option-lists/{kemahasiswaan_id}"))
        .token("master-delete-pair-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("/api/v1/option-lists/{kemahasiswaan_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_no_content();

    let foreign = create_option_list(
        &app,
        &foreign_token,
        json!({ "name": "Foreign Delete", "options": ["A"] }),
    )
    .await;
    let foreign_id = foreign["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/option-lists/{foreign_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let demo = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Demo Delete", "options": ["A"] }),
    )
    .await;
    let demo_id_value = demo["id"].as_str().expect("id").to_owned();
    app.delete(format!("/api/v1/option-lists/{demo_id_value}"))
        .token(&foreign_token)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let feature = create_option_list(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "name": "Feature", "options": ["A"] }),
    )
    .await;
    let feature_id = feature["id"].as_str().expect("id").to_owned();
    set_feature_enabled(workspace_id, "master", false).await?;
    app.delete(format!("/api/v1/option-lists/{feature_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();

    let remaining: Option<i64> =
        db::query!("SELECT count(*) AS count FROM option_lists WHERE workspace_id = {workspace_id}")
            .scalar::<i64>()
            .await?;
    assert_eq!(remaining, Some(2));

    Ok(())
}
