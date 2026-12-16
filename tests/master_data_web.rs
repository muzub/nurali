mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use support::{create_member, create_role, demo_id, principal, seed_demo, set_feature_enabled};

async fn create_dataset_api(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/datasets").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn create_option_list_api(app: &Application, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/option-lists").token(DEMO_API_TOKEN).json(body).await;
    response.assert_created();
    response.json()
}

async fn last_option_list_updated_at(app: &Application, id: &str) -> String {
    let response = app.get("/api/v1/option-lists").token(DEMO_API_TOKEN).await;
    response.assert_ok();
    let body = response.json();
    body["option_lists"]
        .as_array()
        .expect("option_lists array")
        .iter()
        .find(|list| list["id"] == id)
        .expect("option list present")["updated_at"]
        .as_str()
        .expect("updated_at string")
        .to_owned()
}

#[laravel::test]
async fn web_master_data_guest_is_redirected_to_login(app: Application) {
    app.get("/master-data").await.assert_redirect_to("/login");
    app.get("/master-data?tab=options").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn web_admin_master_data_page_renders_inertia_props_tabs_and_selected_dataset(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let dataset = create_dataset_api(
        &app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Dataset",
            "description": "Web description",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "001", "Name": "Alpha" }],
        }),
    )
    .await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("dataset id").to_owned();
    let option_list = create_option_list_api(&app, json!({ "name": "Web Groups", "options": ["A", "B"] })).await;
    let option_list_id = option_list["id"].as_str().expect("option list id").to_owned();

    app.get("/master-data")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .has_count("datasets", 1)
        .equals("datasets.0.id", dataset_id.as_str())
        .equals("datasets.0.title", "Web Dataset")
        .equals("selected", json!(null))
        .has_count("option_lists", 1)
        .equals("option_lists.0.id", option_list_id.as_str())
        .equals("option_lists.0.name", "Web Groups")
        .has_count("projects", 3)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("tab", "datasets")
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.delete", true)
        .equals("abilities.publish", true);

    app.get("/master-data?tab=options")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("tab", "options");

    app.get(format!("/master-data?dataset={dataset_id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("tab", "datasets")
        .equals("selected.dataset.id", dataset_id.as_str())
        .equals("selected.dataset.title", "Web Dataset")
        .equals("selected.dataset.version", 1)
        .equals("selected.version.version", 1)
        .equals("selected.version.row_count", 1)
        .equals("selected.version.rows.0.ID", "001")
        .equals("selected.version.rows.0.Name", "Alpha");

    app.get("/master-data?tab=unknown")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("tab", "datasets");

    Ok(())
}

#[laravel::test]
async fn web_master_data_access_and_abilities_follow_permissions_and_feature(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.get("/master-data").acting_as(&editor).await.assert_forbidden();
    app.get("/master-data?tab=options")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    let master_only = create_member(
        workspace_id,
        "master.web@nuralink.test",
        "Master Web",
        "master_only",
        &[prodi],
    )
    .await?;

    app.get("/master-data")
        .acting_as(&master_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .has_count("projects", 1)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("tab", "datasets")
        .equals("abilities.create", true)
        .equals("abilities.edit", false)
        .equals("abilities.delete", false)
        .equals("abilities.publish", false);

    create_role(
        workspace_id,
        "master_settings",
        "Master Settings",
        &["master", "settings"],
    )
    .await?;
    let master_settings = create_member(
        workspace_id,
        "master.settings.web@nuralink.test",
        "Master Settings Web",
        "master_settings",
        &[prodi],
    )
    .await?;
    app.get("/master-data")
        .acting_as(&master_settings)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("abilities.create", true)
        .equals("abilities.edit", false)
        .equals("abilities.delete", false)
        .equals("abilities.publish", true);

    set_feature_enabled(workspace_id, "master", false).await?;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.get("/master-data").acting_as(&admin).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn web_admin_dataset_mutations_redirect_flash_and_persist(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let created = app
        .post("/master-data/datasets")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "  Web Dataset  ",
            "description": "  Desc  ",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [{ "ID": "001", "Name": "Alpha" }],
        }))
        .await;
    let dataset_id: Option<Uuid> = db::query!("SELECT id FROM datasets WHERE title = 'Web Dataset'")
        .select_one_as::<Uuid>()
        .await?;
    let dataset_id = dataset_id.expect("web dataset stored");
    let dataset_path = format!("/master-data?dataset={dataset_id}");
    created.assert_redirect_to(&dataset_path);
    app.get(&dataset_path)
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("selected.dataset.id", dataset_id.to_string())
        .flash("toast", "Dataset created.");

    app.assert_database_has(
        "datasets",
        json!({
            "id": dataset_id.to_string(),
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Dataset",
            "description": "Desc",
            "version": 1,
            "archived": false,
            "row_count": 1,
        }),
    )
    .await;
    let row_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM dataset_rows
         WHERE version_id = (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_id} AND version = 1)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(row_count, Some(1));

    let updated = app
        .put(format!("/master-data/datasets/{dataset_id}"))
        .acting_as(&admin)
        .json(json!({
            "expected_version": 1,
            "title": "Web Dataset Updated",
            "description": "Updated desc",
            "columns": ["ID", "Name"],
            "key_column": "ID",
            "rows": [
                { "ID": "002", "Name": "Beta" },
                { "ID": "001", "Name": "Alpha V2" },
            ],
        }))
        .await;
    updated.assert_redirect_to(&dataset_path);
    app.get(&dataset_path)
        .acting_as(&admin)
        .with_cookies_from(&updated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("selected.dataset.title", "Web Dataset Updated")
        .equals("selected.version.version", 2)
        .flash("toast", "Dataset updated.");
    app.assert_database_has(
        "datasets",
        json!({
            "id": dataset_id.to_string(),
            "title": "Web Dataset Updated",
            "description": "Updated desc",
            "version": 2,
            "row_count": 2,
        }),
    )
    .await;
    let version_two_rows: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM dataset_rows
         WHERE version_id = (SELECT id FROM dataset_versions WHERE dataset_id = {dataset_id} AND version = 2)"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(version_two_rows, Some(2));

    let archived = app
        .delete(format!("/master-data/datasets/{dataset_id}"))
        .acting_as(&admin)
        .await;
    archived.assert_redirect_to("/master-data");
    app.get("/master-data")
        .acting_as(&admin)
        .with_cookies_from(&archived)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .has_count("datasets", 0)
        .flash("toast", "Dataset archived.");
    let archived_flag: Option<bool> = db::query!("SELECT archived FROM datasets WHERE id = {dataset_id}")
        .select_one_as::<bool>()
        .await?;
    assert_eq!(archived_flag, Some(true));

    Ok(())
}

#[laravel::test]
async fn web_admin_option_list_mutations_redirect_flash_and_persist(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let created = app
        .post("/master-data/option-lists")
        .acting_as(&admin)
        .json(json!({ "name": " Web Groups ", "options": [" A ", "", "B"] }))
        .await;
    created.assert_redirect_to("/master-data?tab=options");
    app.get("/master-data?tab=options")
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("tab", "options")
        .has_count("option_lists", 1)
        .equals("option_lists.0.name", "Web Groups")
        .flash("toast", "Option list created.");

    let option_list_id: Option<Uuid> = db::query!("SELECT id FROM option_lists WHERE name = 'Web Groups'")
        .select_one_as::<Uuid>()
        .await?;
    let option_list_id = option_list_id.expect("web option list stored");
    let id_text = option_list_id.to_string();
    app.assert_database_has(
        "option_lists",
        json!({
            "id": id_text,
            "project_id": DEMO_PROJECT_PRODI_ID,
            "name": "Web Groups",
            "options": ["A", "B"],
        }),
    )
    .await;

    let t1 = last_option_list_updated_at(&app, &id_text).await;
    let updated = app
        .put(format!("/master-data/option-lists/{id_text}"))
        .acting_as(&admin)
        .json(json!({
            "expected_updated_at": t1,
            "name": "Web Renamed",
            "options": ["C", "D"],
        }))
        .await;
    updated.assert_redirect_to("/master-data?tab=options");
    app.get("/master-data?tab=options")
        .acting_as(&admin)
        .with_cookies_from(&updated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("option_lists.0.name", "Web Renamed")
        .flash("toast", "Option list updated.");
    app.assert_database_has(
        "option_lists",
        json!({
            "id": id_text,
            "name": "Web Renamed",
            "options": ["C", "D"],
        }),
    )
    .await;
    let stored_updated_at: Option<Timestamp> =
        db::query!("SELECT updated_at FROM option_lists WHERE id = {option_list_id}")
            .select_one_as::<Timestamp>()
            .await?;
    assert!(
        stored_updated_at.expect("updated_at") > t1.parse::<Timestamp>().expect("t1"),
        "web option list update must advance updated_at"
    );

    let t2 = last_option_list_updated_at(&app, &id_text).await;
    let published = app
        .put(format!("/master-data/option-lists/{id_text}/publication"))
        .acting_as(&admin)
        .json(json!({
            "expected_updated_at": t2,
            "official": true,
            "aliases": ["web"],
            "projects": [DEMO_PROJECT_PRODI_ID],
            "parents": { "C": "Parent C" },
        }))
        .await;
    published.assert_redirect_to("/master-data?tab=options");
    app.get("/master-data?tab=options")
        .acting_as(&admin)
        .with_cookies_from(&published)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .equals("option_lists.0.publication.official", true)
        .flash("toast", "Publication updated.");

    app.get("/api/v1/option-lists")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("option_lists.0.id", id_text.as_str())
        .assert_json_path("option_lists.0.publication.official", true)
        .assert_json_path("option_lists.0.publication.aliases", json!(["web"]))
        .assert_json_path("option_lists.0.publication.projects", json!([DEMO_PROJECT_PRODI_ID]))
        .assert_json_path("option_lists.0.publication.parents.C", "Parent C");

    let deleted = app
        .delete(format!("/master-data/option-lists/{id_text}"))
        .acting_as(&admin)
        .await;
    deleted.assert_redirect_to("/master-data?tab=options");
    app.get("/master-data?tab=options")
        .acting_as(&admin)
        .with_cookies_from(&deleted)
        .await
        .assert_ok()
        .assert_inertia()
        .component("MasterData/Index")
        .has_count("option_lists", 0)
        .flash("toast", "Option list deleted.");
    let remaining: Option<i64> = db::query!("SELECT count(*) AS count FROM option_lists WHERE id = {option_list_id}")
        .scalar::<i64>()
        .await?;
    assert_eq!(remaining, Some(0));

    Ok(())
}

#[laravel::test]
async fn web_master_data_mutations_enforce_unauthorized_and_validate_input(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let dataset_body = json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": "Dataset",
        "columns": ["ID"],
        "key_column": "ID",
        "rows": [{ "ID": "1" }],
    });
    let option_body = json!({ "name": "Groups", "options": ["A"] });

    app.post("/master-data/datasets")
        .acting_as(&editor)
        .json(dataset_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/master-data/option-lists")
        .acting_as(&editor)
        .json(option_body.clone())
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let list = create_option_list_api(&app, option_body).await;
    let list_id = list["id"].as_str().expect("list id").to_owned();
    app.put(format!("/master-data/option-lists/{list_id}/publication"))
        .acting_as(&editor)
        .json(json!({
            "expected_updated_at": list["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "master_only", "Master Only", &["master"]).await?;
    let master_only = create_member(
        workspace_id,
        "master.mutate.web@nuralink.test",
        "Master Mutate Web",
        "master_only",
        &[prodi],
    )
    .await?;
    app.post("/master-data/datasets")
        .acting_as(&master_only)
        .json(dataset_body.clone())
        .await
        .assert_redirect_contains("/master-data?dataset=");
    let dataset_id: Option<Uuid> = db::query!("SELECT id FROM datasets WHERE title = 'Dataset'")
        .select_one_as::<Uuid>()
        .await?;
    let dataset_id = dataset_id.expect("master only dataset");
    app.put(format!("/master-data/datasets/{dataset_id}"))
        .acting_as(&master_only)
        .json(json!({
            "expected_version": 1,
            "title": "Denied",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.delete(format!("/master-data/datasets/{dataset_id}"))
        .acting_as(&master_only)
        .header("accept", "application/json")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/master-data/option-lists/{list_id}/publication"))
        .acting_as(&master_only)
        .json(json!({
            "expected_updated_at": list["updated_at"],
            "official": true,
            "aliases": [],
            "projects": [],
            "parents": {},
        }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.post("/master-data/datasets")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Blank Key",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": " " }],
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path_where("field_errors.rows", |message: String| !message.is_empty());

    app.post("/master-data/datasets")
        .acting_as(&admin)
        .from("/master-data")
        .form([("title", "Not JSON")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    app.post("/master-data/datasets")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    app.put(format!("/master-data/option-lists/{list_id}"))
        .acting_as(&admin)
        .json(json!({ "name": "Renamed", "options": ["A"] }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path(
            "field_errors.expected_updated_at",
            "Reload the option list before editing.",
        );

    app.put(format!("/master-data/option-lists/{list_id}/publication"))
        .acting_as(&admin)
        .json(json!({
            "expected_updated_at": list["updated_at"],
            "official": true,
            "aliases": (0..21).map(|index| format!("alias{index}")).collect::<Vec<_>>(),
        }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.publication", "invalid publication");

    set_feature_enabled(workspace_id, "master", false).await?;
    app.post("/master-data/datasets")
        .acting_as(&admin)
        .json(dataset_body)
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let dataset_count: Option<i64> = db::query!("SELECT count(*) AS count FROM datasets")
        .scalar::<i64>()
        .await?;
    assert_eq!(dataset_count, Some(1));

    Ok(())
}

#[laravel::test]
async fn web_admin_dataset_mutation_invalid_json_redirects_general_error_and_stays_on_page(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    app.post("/master-data/datasets")
        .acting_as(&admin)
        .from("/master-data")
        .form([("title", "Form Body")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let dataset = create_dataset_api(
        &app,
        json!({
            "title": "Web Form Reject",
            "columns": ["ID"],
            "key_column": "ID",
            "rows": [{ "ID": "1" }],
        }),
    )
    .await;
    let dataset_id = dataset["dataset"]["id"].as_str().expect("id").to_owned();
    app.put(format!("/master-data/datasets/{dataset_id}"))
        .acting_as(&admin)
        .from("/master-data")
        .form([("title", "Invalid Body")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    Ok(())
}
