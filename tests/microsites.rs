mod support;

use app::seeders::{
    DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_EDITOR_ID, DEMO_PROJECT_KEMAHASISWAAN_ID, DEMO_PROJECT_PRODI_ID,
    DEMO_WORKSPACE_ID,
};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use support::{
    create_api_token, create_member, create_role, create_workspace, demo_id, principal, seed_demo, set_feature_enabled,
};

async fn create_microsite(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/microsites").token(token).json(body).await;
    response.assert_created();
    response.json()
}

fn microsite_id(detail: &serde_json::Value) -> String {
    detail["microsite"]["id"].as_str().expect("microsite id").to_owned()
}

fn assert_field_error(response: &laravel::testing::TestResponse, field: &str) {
    let body = response.json();
    let message = body["field_errors"][field]
        .as_str()
        .unwrap_or_else(|| panic!("expected field_errors[{field}] in {body}"));
    assert!(!message.is_empty(), "empty error message for {field}");
}

async fn create_published(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let created = create_microsite(app, token, body).await;
    let id = microsite_id(&created);
    let published = app.post(format!("/api/v1/microsites/{id}/publish")).token(token).await;
    published.assert_ok();
    published.json()
}

#[laravel::test]
async fn api_microsites_endpoints_require_a_bearer_token(app: Application) {
    let microsite_id = laravel::str::uuid7();
    let cases: Vec<(&str, String)> = vec![
        ("GET", "/api/v1/microsites".to_owned()),
        ("POST", "/api/v1/microsites".to_owned()),
        ("GET", format!("/api/v1/microsites/{microsite_id}")),
        ("PUT", format!("/api/v1/microsites/{microsite_id}/draft")),
        ("POST", format!("/api/v1/microsites/{microsite_id}/publish")),
        ("POST", format!("/api/v1/microsites/{microsite_id}/deactivate")),
    ];

    for (method, path) in cases {
        let response = match method {
            "GET" => app.get(&path).await,
            "POST" => app.post(&path).json(json!({})).await,
            _ => app.put(&path).json(json!({})).await,
        };
        response
            .assert_unauthorized()
            .assert_json_path("code", "UNAUTHORIZED")
            .assert_json_path("message", "Unauthenticated.");
    }
}

#[laravel::test]
async fn api_creates_microsite_with_defaults_canonical_content_and_stored_draft(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "  Portal Prodi  ",
            "description": "  Deskripsi  ",
            "slug": " Portal Prodi! "
        }),
    )
    .await;
    let id = microsite_id(&created);
    let microsite = &created["microsite"];
    assert_eq!(microsite["id"], id.as_str());
    assert_eq!(microsite["workspace_id"], DEMO_WORKSPACE_ID);
    assert_eq!(microsite["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(microsite["owner_id"], DEMO_ADMIN_ID);
    assert_eq!(microsite["owner_name"], "Admin Nuralink");
    assert_eq!(microsite["title"], "Portal Prodi");
    assert_eq!(microsite["description"], "Deskripsi");
    assert_eq!(microsite["slug"], "portal-prodi");
    assert_eq!(microsite["status"], "Draft");
    assert_eq!(microsite["color"], "#0f7a4f");
    assert_eq!(microsite["revision"], 1);
    assert!(microsite["updated_at"].is_string());
    assert!(microsite["published_version"].is_null());
    assert!(microsite["published_at"].is_null());
    assert!(created["published"].is_null());
    assert!(created["published_slug"].is_null());

    let content = &created["content"];
    assert_eq!(content["profile"]["display_name"], "Portal Prodi");
    assert_eq!(content["profile"]["headline"], "");
    assert_eq!(content["profile"]["bio"], "");
    assert_eq!(content["profile"]["avatar_url"], "");
    assert_eq!(content["profile"]["email"], "");
    assert_eq!(content["profile"]["phone"], "");
    assert_eq!(content["profile"]["location"], "");
    assert_eq!(content["theme"]["accent"], "#0f7a4f");
    assert_eq!(content["theme"]["style"], "minimal");
    assert_eq!(content["blocks"].as_array().expect("blocks").len(), 0);

    let stored: Option<String> =
        db::query!("SELECT content::text AS content FROM microsite_drafts WHERE microsite_id = {id}")
            .select_one_as::<String>()
            .await?;
    let stored_content: serde_json::Value =
        serde_json::from_str(&stored.expect("stored content")).expect("valid content json");
    assert_eq!(stored_content, *content);

    let derived = create_microsite(&app, DEMO_API_TOKEN, json!({ "title": "Acara Kampus" })).await;
    assert_eq!(derived["microsite"]["slug"], "acara-kampus");
    assert_eq!(derived["microsite"]["project_id"], DEMO_PROJECT_PRODI_ID);
    assert_eq!(derived["microsite"]["color"], "#0f7a4f");
    assert_eq!(derived["content"]["profile"]["display_name"], "Acara Kampus");
    assert_eq!(derived["content"]["theme"]["accent"], "#0f7a4f");
    assert_eq!(derived["content"]["theme"]["style"], "minimal");

    let custom = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Warna Kustom",
            "color": " #AaBbCc ",
            "slug": "warna-kustom"
        }),
    )
    .await;
    assert_eq!(custom["microsite"]["color"], "#AaBbCc");

    let detailed = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Konten Lengkap",
            "slug": "konten-lengkap",
            "content": {
                "profile": {
                    "display_name": "  Nama  ",
                    "headline": "  Headline  ",
                    "bio": "  Baris 1\nBaris 2  ",
                    "avatar_url": " https://example.test/avatar.png ",
                    "email": " info@example.test ",
                    "phone": " +62 812 ",
                    "location": " Bandung "
                },
                "theme": { "accent": " #112233 ", "style": " WARM " },
                "blocks": [
                    {
                        "id": " b1 ",
                        "type": " hero ",
                        "title": " Halo ",
                        "subtitle": " Sub ",
                        "cta_label": " Klik ",
                        "cta_url": " https://example.test/cta "
                    },
                    {
                        "id": "b2",
                        "type": "text",
                        "body": "  Baris 1\nBaris 2  "
                    },
                    {
                        "id": "b3",
                        "type": "links",
                        "title": " Tautan ",
                        "items": [
                            { "label": " Situs ", "url": " https://example.test " },
                            { "label": "WA", "url": "https://wa.me/62812", "description": " Chat " }
                        ]
                    },
                    {
                        "id": "b4",
                        "type": "contact",
                        "title": "Kontak",
                        "email": " hi@example.test ",
                        "website": " https://example.test "
                    },
                    {
                        "id": "b5",
                        "type": "stats",
                        "items": [{ "label": " Mahasiswa ", "value": " 1200 " }]
                    },
                    {
                        "id": "b6",
                        "type": "faq",
                        "title": "FAQ",
                        "items": [{ "question": " Apa? ", "answer": " Ya.\nTidak. " }]
                    }
                ]
            }
        }),
    )
    .await;
    let content = &detailed["content"];
    assert_eq!(content["profile"]["display_name"], "Nama");
    assert_eq!(content["profile"]["headline"], "Headline");
    assert_eq!(content["profile"]["bio"], "Baris 1\nBaris 2");
    assert_eq!(content["profile"]["avatar_url"], "https://example.test/avatar.png");
    assert_eq!(content["profile"]["email"], "info@example.test");
    assert_eq!(content["profile"]["phone"], "+62 812");
    assert_eq!(content["profile"]["location"], "Bandung");
    assert_eq!(content["theme"]["accent"], "#112233");
    assert_eq!(content["theme"]["style"], "warm");

    let blocks = content["blocks"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 6);
    assert_eq!(blocks[0]["id"], "b1");
    assert_eq!(blocks[0]["type"], "hero");
    assert_eq!(blocks[0]["title"], "Halo");
    assert_eq!(blocks[0]["subtitle"], "Sub");
    assert_eq!(blocks[0]["image_url"], "");
    assert_eq!(blocks[0]["cta_label"], "Klik");
    assert_eq!(blocks[0]["cta_url"], "https://example.test/cta");
    assert_eq!(blocks[1]["id"], "b2");
    assert_eq!(blocks[1]["title"], "");
    assert_eq!(blocks[1]["body"], "Baris 1\nBaris 2");
    assert_eq!(blocks[2]["id"], "b3");
    assert_eq!(blocks[2]["title"], "Tautan");
    assert_eq!(blocks[2]["items"][0]["label"], "Situs");
    assert_eq!(blocks[2]["items"][0]["url"], "https://example.test");
    assert_eq!(blocks[2]["items"][0]["description"], "");
    assert_eq!(blocks[2]["items"][1]["description"], "Chat");
    assert_eq!(blocks[3]["id"], "b4");
    assert_eq!(blocks[3]["title"], "Kontak");
    assert_eq!(blocks[3]["email"], "hi@example.test");
    assert_eq!(blocks[3]["phone"], "");
    assert_eq!(blocks[3]["address"], "");
    assert_eq!(blocks[3]["website"], "https://example.test");
    assert_eq!(blocks[3]["instagram"], "");
    assert_eq!(blocks[3]["whatsapp"], "");
    assert_eq!(blocks[4]["id"], "b5");
    assert_eq!(blocks[4]["title"], "");
    assert_eq!(blocks[4]["items"][0]["label"], "Mahasiswa");
    assert_eq!(blocks[4]["items"][0]["value"], "1200");
    assert_eq!(blocks[5]["id"], "b6");
    assert_eq!(blocks[5]["items"][0]["question"], "Apa?");
    assert_eq!(blocks[5]["items"][0]["answer"], "Ya.\nTidak.");

    let detailed_id = microsite_id(&detailed);
    let stored: Option<String> =
        db::query!("SELECT content::text AS content FROM microsite_drafts WHERE microsite_id = {detailed_id}")
            .select_one_as::<String>()
            .await?;
    let stored_content: serde_json::Value =
        serde_json::from_str(&stored.expect("stored content")).expect("valid content json");
    assert_eq!(stored_content, *content);

    Ok(())
}

#[laravel::test]
async fn api_create_validates_metadata_project_and_content_without_writing_rows(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY")
        .assert_json_path("message", "Failed to parse JSON body");

    let title_cases = [
        json!({}),
        json!({ "title": "   " }),
        json!({ "title": "a".repeat(161) }),
    ];
    for body in title_cases {
        let response = app.post("/api/v1/microsites").token(DEMO_API_TOKEN).json(body).await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        assert_field_error(&response, "title");
    }

    let response = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "Desc", "description": "a".repeat(1001) }))
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "description");

    for color in ["red", "#fff", "#12345g", "#1234567", ""] {
        let response = app
            .post("/api/v1/microsites")
            .token(DEMO_API_TOKEN)
            .json(json!({ "title": "Color", "color": color }))
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        assert_field_error(&response, "color");
    }

    let invalid_contents = [
        (json!("not an object"), "content"),
        (json!([]), "content"),
        (json!({ "unexpected": true }), "content"),
        (json!({ "profile": "nope" }), "content.profile"),
        (json!({ "profile": { "unknown": 1 } }), "content.profile"),
        (
            json!({ "profile": { "display_name": "a".repeat(121) } }),
            "content.profile.display_name",
        ),
        (
            json!({ "profile": { "headline": "a".repeat(161) } }),
            "content.profile.headline",
        ),
        (
            json!({ "profile": { "headline": "line\nbreak" } }),
            "content.profile.headline",
        ),
        (json!({ "profile": { "bio": "a".repeat(2001) } }), "content.profile.bio"),
        (
            json!({ "profile": { "avatar_url": "javascript:alert(1)" } }),
            "content.profile.avatar_url",
        ),
        (
            json!({ "profile": { "avatar_url": "data:image/png;base64,AAAA" } }),
            "content.profile.avatar_url",
        ),
        (
            json!({ "profile": { "avatar_url": "ftp://example.test/a.png" } }),
            "content.profile.avatar_url",
        ),
        (
            json!({ "profile": { "email": "not-an-email" } }),
            "content.profile.email",
        ),
        (
            json!({ "profile": { "email": "a b@example.test" } }),
            "content.profile.email",
        ),
        (
            json!({ "profile": { "email": "a@b@example.test" } }),
            "content.profile.email",
        ),
        (
            json!({ "profile": { "phone": "a".repeat(51) } }),
            "content.profile.phone",
        ),
        (
            json!({ "profile": { "location": "a".repeat(161) } }),
            "content.profile.location",
        ),
        (json!({ "theme": "dark" }), "content.theme"),
        (json!({ "theme": { "accent": "#fff" } }), "content.theme.accent"),
        (json!({ "theme": { "accent": "red" } }), "content.theme.accent"),
        (json!({ "theme": { "style": "neon" } }), "content.theme.style"),
        (json!({ "blocks": "none" }), "content.blocks"),
        (
            json!({ "blocks": [{ "id": "a", "type": "unknown" }] }),
            "content.blocks",
        ),
        (json!({ "blocks": [{ "id": "a", "type": "hero" }] }), "content.blocks"),
        (
            json!({ "blocks": [{ "id": "", "type": "hero", "title": "T" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a".repeat(65), "type": "hero", "title": "T" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [
                { "id": "dup", "type": "hero", "title": "A" },
                { "id": "dup", "type": "hero", "title": "B" }
            ] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": (0..21).map(|index| json!({ "id": format!("b{index}"), "type": "hero", "title": "T" })).collect::<Vec<_>>() }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "hero", "title": "T", "cta_url": "javascript:alert(1)" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "hero", "title": "T", "image_url": "data:image/png;base64,AAAA" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "text", "body": "  " }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "text", "body": "a".repeat(5001) }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "links", "items": [{ "label": "X", "url": "ftp://example.test" }] }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "links", "items": [{ "label": "X", "url": "javascript:alert(1)" }] }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "links", "items": [{ "label": "", "url": "https://example.test" }] }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "links", "items": (0..21).map(|index| json!({ "label": format!("L{index}"), "url": "https://example.test" })).collect::<Vec<_>>() }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "contact", "website": "javascript:alert(1)" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "contact", "email": "bad" }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "contact", "instagram": "a".repeat(201) }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "stats", "items": [{ "label": "L" }] }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "stats", "items": (0..13).map(|index| json!({ "label": format!("L{index}"), "value": "1" })).collect::<Vec<_>>() }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "faq", "items": [{ "question": "Q", "answer": "" }] }] }),
            "content.blocks",
        ),
        (
            json!({ "blocks": [{ "id": "a", "type": "faq", "items": [{ "question": "Q", "answer": "A", "extra": 1 }] }] }),
            "content.blocks",
        ),
    ];

    for (content, field) in invalid_contents {
        let response = app
            .post("/api/v1/microsites")
            .token(DEMO_API_TOKEN)
            .json(json!({ "title": "Invalid Content", "content": content }))
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        assert_field_error(&response, field);
    }

    app.post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "Missing Project", "project_id": laravel::str::uuid7() }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.assert_database_count("microsites", 0).await;
    app.assert_database_count("microsite_drafts", 0).await;

    Ok(())
}

#[laravel::test]
async fn api_list_and_get_microsites_enforce_visibility_filters_ordering_and_workspace_isolation(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let prodi_created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Prodi Microsite", "slug": "prodi-microsite" }),
    )
    .await;
    let prodi_id = microsite_id(&prodi_created);
    let kem_created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID, "title": "Kem Microsite", "slug": "kem-microsite" }),
    )
    .await;
    let kem_id = microsite_id(&kem_created);
    let deleted_created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Deleted Microsite", "slug": "deleted-microsite" }),
    )
    .await;
    let deleted_id = Uuid::parse_str(&microsite_id(&deleted_created)).expect("uuid");
    db::query!("UPDATE microsites SET deleted_at = now() WHERE id = {deleted_id}")
        .update()
        .await?;

    let global_admin = create_member(
        workspace_id,
        "global.microsites@nuralink.test",
        "Global Micro Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(global_admin.user.id, workspace_id, "global-microsites-token").await?;
    let global_created = create_microsite(
        &app,
        "global-microsites-token",
        json!({ "title": "Global Microsite", "slug": "global-microsite" }),
    )
    .await;
    assert!(global_created["microsite"]["project_id"].is_null());
    let global_id = microsite_id(&global_created);

    app.put(format!("/api/v1/microsites/{prodi_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Prodi Updated" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 2);

    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "editor-microsites-token").await?;
    let editor_list = app.get("/api/v1/microsites").token("editor-microsites-token").await;
    editor_list
        .assert_ok()
        .assert_json_count_at("microsites", 2)
        .assert_json_path("microsites.0.id", prodi_id.as_str())
        .assert_json_path("abilities.create", true)
        .assert_json_path("abilities.edit", true)
        .assert_json_path("abilities.publish", true);
    let editor_ids: Vec<String> = editor_list.json()["microsites"]
        .as_array()
        .expect("microsites")
        .iter()
        .map(|microsite| microsite["id"].as_str().expect("id").to_owned())
        .collect();
    assert!(editor_ids.contains(&global_id));
    assert!(!editor_ids.contains(&kem_id));
    assert!(!editor_ids.contains(&deleted_id.to_string()));

    let analyst = create_member(
        workspace_id,
        "analyst.microsites@nuralink.test",
        "Analyst Microsites",
        "data_analyst",
        &[],
    )
    .await?;
    create_api_token(analyst.user.id, workspace_id, "analyst-microsites-token").await?;
    app.get("/api/v1/microsites")
        .token("analyst-microsites-token")
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.id", global_id.as_str())
        .assert_json_path("abilities.create", false)
        .assert_json_path("abilities.edit", false)
        .assert_json_path("abilities.publish", false);

    app.get(format!("/api/v1/microsites/{global_id}"))
        .token("analyst-microsites-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.id", global_id.as_str())
        .assert_json_path("content.profile.display_name", "Global Microsite");
    app.get(format!("/api/v1/microsites/{prodi_id}"))
        .token("analyst-microsites-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let admin_list = app.get("/api/v1/microsites").token(DEMO_API_TOKEN).await;
    admin_list
        .assert_ok()
        .assert_json_count_at("microsites", 3)
        .assert_json_path("microsites.0.id", prodi_id.as_str())
        .assert_json_path("microsites.0.title", "Prodi Updated")
        .assert_json_path("microsites.0.owner_name", "Admin Nuralink")
        .assert_json_path("microsites.0.published_version", serde_json::Value::Null)
        .assert_json_path("abilities.create", true)
        .assert_json_path("abilities.edit", true)
        .assert_json_path("abilities.publish", true);
    for microsite in admin_list.json()["microsites"].as_array().expect("microsites") {
        assert_eq!(microsite["workspace_id"], DEMO_WORKSPACE_ID);
    }

    app.get(format!("/api/v1/microsites?project_id={DEMO_PROJECT_PRODI_ID}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.id", prodi_id.as_str());
    app.get("/api/v1/microsites?q=global")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.id", global_id.as_str());
    app.get("/api/v1/microsites?q=prodi")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.slug", "prodi-microsite");
    app.get("/api/v1/microsites?status=Published")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 0);
    app.get("/api/v1/microsites?status=Draft")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 3);

    app.post(format!("/api/v1/microsites/{prodi_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("microsite.published_version", 1);
    let published_list = app
        .get("/api/v1/microsites?status=Published")
        .token(DEMO_API_TOKEN)
        .await;
    published_list
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.id", prodi_id.as_str())
        .assert_json_path("microsites.0.published_version", 1);
    assert!(published_list.json()["microsites"][0]["published_at"].is_string());

    app.get(format!("/api/v1/microsites/{prodi_id}"))
        .token("editor-microsites-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.id", prodi_id.as_str())
        .assert_json_path("content.profile.display_name", "Prodi Microsite")
        .assert_json_path("published.version", 1)
        .assert_json_path("published_slug", "prodi-microsite");
    app.get(format!("/api/v1/microsites/{kem_id}"))
        .token("editor-microsites-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/microsites/not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/microsites/{missing}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND")
        .assert_json_path("message", "Published microsite not found.");

    let other_workspace = create_workspace("Other Microsites", "other-microsites").await?;
    let other_project = app::models::Project::factory()
        .for_workspace(other_workspace)
        .create()
        .await?;
    let other_admin = create_member(
        other_workspace,
        "other.microsites@nuralink.test",
        "Other Micro Admin",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-microsites-token").await?;
    let other_created = create_microsite(
        &app,
        "other-microsites-token",
        json!({ "project_id": other_project.id.to_string(), "title": "Other Microsite", "slug": "other-microsite" }),
    )
    .await;
    let other_id = microsite_id(&other_created);

    app.post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "project_id": other_project.id.to_string(), "title": "Foreign Project" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/microsites")
        .token("other-microsites-token")
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Foreign Project" }))
        .await
        .assert_forbidden();
    app.post("/api/v1/microsites")
        .token("editor-microsites-token")
        .json(json!({ "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID, "title": "Denied Project" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.get(format!("/api/v1/microsites/{other_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    app.get(format!("/api/v1/microsites/{prodi_id}"))
        .token("other-microsites-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    app.get("/api/v1/microsites")
        .token("other-microsites-token")
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 1)
        .assert_json_path("microsites.0.id", other_id.as_str());

    Ok(())
}

#[laravel::test]
async fn api_microsite_permission_matrix_content_editor_ownership_and_feature_gate(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(
        workspace_id,
        "microsites_create_only",
        "Microsites Create Only",
        &["create"],
    )
    .await?;
    create_role(workspace_id, "microsites_edit_only", "Microsites Edit Only", &["edit"]).await?;
    create_role(
        workspace_id,
        "microsites_publish_only",
        "Microsites Publish Only",
        &["publish"],
    )
    .await?;
    create_role(
        workspace_id,
        "microsites_responses_only",
        "Microsites Responses Only",
        &["responses"],
    )
    .await?;
    create_role(workspace_id, "microsites_none", "Microsites None", &[]).await?;

    let create_only = create_member(
        workspace_id,
        "microsites.create.only@nuralink.test",
        "Microsites Create Only",
        "microsites_create_only",
        &[prodi],
    )
    .await?;
    let edit_only = create_member(
        workspace_id,
        "microsites.edit.only@nuralink.test",
        "Microsites Edit Only",
        "microsites_edit_only",
        &[prodi],
    )
    .await?;
    let publish_only = create_member(
        workspace_id,
        "microsites.publish.only@nuralink.test",
        "Microsites Publish Only",
        "microsites_publish_only",
        &[prodi],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "microsites.responses.only@nuralink.test",
        "Microsites Responses Only",
        "microsites_responses_only",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "microsites.none@nuralink.test",
        "Microsites None",
        "microsites_none",
        &[prodi],
    )
    .await?;

    create_api_token(create_only.user.id, workspace_id, "microsites-create-only-token").await?;
    create_api_token(edit_only.user.id, workspace_id, "microsites-edit-only-token").await?;
    create_api_token(publish_only.user.id, workspace_id, "microsites-publish-only-token").await?;
    create_api_token(responses_only.user.id, workspace_id, "microsites-responses-only-token").await?;
    create_api_token(no_permissions.user.id, workspace_id, "microsites-none-token").await?;
    create_api_token(demo_id(DEMO_EDITOR_ID), workspace_id, "microsites-editor-token").await?;

    let admin_prodi = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Admin Prodi Microsite", "slug": "admin-prodi-microsite" }),
    )
    .await;
    let admin_prodi_id = microsite_id(&admin_prodi);
    let admin_kem = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_KEMAHASISWAAN_ID, "title": "Admin Kem Microsite", "slug": "admin-kem-microsite" }),
    )
    .await;
    let admin_kem_id = microsite_id(&admin_kem);

    let created = create_microsite(
        &app,
        "microsites-create-only-token",
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Create Only Microsite", "slug": "create-only-microsite" }),
    )
    .await;
    assert_eq!(created["microsite"]["owner_id"], create_only.user.id.to_string());
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-create-only-token")
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token("microsites-create-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token("microsites-create-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/microsites")
        .token("microsites-edit-only-token")
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-edit-only-token")
        .json(json!({ "expected_revision": 1, "title": "Edited By Custom Role" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 2)
        .assert_json_path("microsite.title", "Edited By Custom Role");
    app.put(format!("/api/v1/microsites/{admin_kem_id}/draft"))
        .token("microsites-edit-only-token")
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token("microsites-edit-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token("microsites-edit-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/microsites")
        .token("microsites-publish-only-token")
        .json(json!({ "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-publish-only-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token("microsites-publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published");
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token("microsites-publish-only-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Inactive");
    app.post(format!("/api/v1/microsites/{admin_kem_id}/publish"))
        .token("microsites-publish-only-token")
        .await
        .assert_forbidden();

    app.post("/api/v1/microsites")
        .token("microsites-responses-only-token")
        .json(json!({ "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-responses-only-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token("microsites-responses-only-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token("microsites-responses-only-token")
        .await
        .assert_forbidden();
    app.get("/api/v1/microsites")
        .token("microsites-responses-only-token")
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 2)
        .assert_json_path("abilities.create", false)
        .assert_json_path("abilities.edit", false)
        .assert_json_path("abilities.publish", false);
    app.get(format!("/api/v1/microsites/{admin_prodi_id}"))
        .token("microsites-responses-only-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.id", admin_prodi_id.as_str());

    app.get("/api/v1/microsites")
        .token("microsites-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post("/api/v1/microsites")
        .token("microsites-none-token")
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-none-token")
        .json(json!({ "expected_revision": 2, "title": "Denied" }))
        .await
        .assert_forbidden();
    app.get(format!("/api/v1/microsites/{admin_prodi_id}"))
        .token("microsites-none-token")
        .await
        .assert_forbidden();

    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token("microsites-editor-token")
        .json(json!({ "expected_revision": 2, "title": "Editor Hijack" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token("microsites-editor-token")
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token("microsites-editor-token")
        .await
        .assert_forbidden();

    let editor_created = create_microsite(
        &app,
        "microsites-editor-token",
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Editor Microsite", "slug": "editor-microsite" }),
    )
    .await;
    let editor_id = microsite_id(&editor_created);
    assert_eq!(editor_created["microsite"]["owner_id"], DEMO_EDITOR_ID);
    app.put(format!("/api/v1/microsites/{editor_id}/draft"))
        .token("microsites-editor-token")
        .json(json!({ "expected_revision": 1, "title": "Editor Own Edit" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 2);
    app.post(format!("/api/v1/microsites/{editor_id}/publish"))
        .token("microsites-editor-token")
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published");
    app.put(format!("/api/v1/microsites/{editor_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "title": "Admin Edited Editor Microsite" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 3);

    set_feature_enabled(workspace_id, "microsites", false).await?;

    app.get("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_count_at("microsites", 0)
        .assert_json_path("abilities.create", false)
        .assert_json_path("abilities.edit", false)
        .assert_json_path("abilities.publish", false);
    app.post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({ "title": "Disabled" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/microsites/{admin_prodi_id}"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.put(format!("/api/v1/microsites/{admin_prodi_id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "title": "Disabled" }))
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();
    app.post(format!("/api/v1/microsites/{admin_prodi_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "microsites", true).await?;
    app.get("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("abilities.create", true)
        .assert_json_path("abilities.edit", true)
        .assert_json_path("abilities.publish", true);

    Ok(())
}

#[laravel::test]
async fn api_update_draft_enforces_revision_validates_metadata_and_roundtrips_content(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Start", "slug": "draft-microsite" }),
    )
    .await;
    let id = microsite_id(&created);
    let id_uuid = Uuid::parse_str(&id).expect("uuid");

    let updated = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "  Updated Microsite  ",
            "description": "  New Desc  ",
            "slug": "  New Slug!  ",
            "color": " #A1B2C3 ",
            "content": {
                "profile": {
                    "display_name": "  Nama Baru  ",
                    "headline": "  Judul  ",
                    "bio": "  Bio  ",
                    "avatar_url": "https://example.test/a.png",
                    "email": "hello@example.test",
                    "phone": "+62 811",
                    "location": "  Jakarta  "
                },
                "theme": { "accent": "#223344", "style": "bold" },
                "blocks": [
                    { "id": "b1", "type": "hero", "title": "  Hero  ", "subtitle": "Sub" },
                    { "id": "b2", "type": "text", "title": "Teks", "body": "Isi\nbaris dua" }
                ]
            }
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("microsite.title", "Updated Microsite")
        .assert_json_path("microsite.description", "New Desc")
        .assert_json_path("microsite.slug", "new-slug")
        .assert_json_path("microsite.color", "#A1B2C3")
        .assert_json_path("microsite.revision", 2)
        .assert_json_path("content.profile.display_name", "Nama Baru")
        .assert_json_path("content.profile.headline", "Judul")
        .assert_json_path("content.profile.bio", "Bio")
        .assert_json_path("content.profile.avatar_url", "https://example.test/a.png")
        .assert_json_path("content.profile.email", "hello@example.test")
        .assert_json_path("content.profile.phone", "+62 811")
        .assert_json_path("content.profile.location", "Jakarta")
        .assert_json_path("content.theme.accent", "#223344")
        .assert_json_path("content.theme.style", "bold")
        .assert_json_count_at("content.blocks", 2)
        .assert_json_path("content.blocks.0.id", "b1")
        .assert_json_path("content.blocks.0.title", "Hero")
        .assert_json_path("content.blocks.0.subtitle", "Sub")
        .assert_json_path("content.blocks.0.image_url", "")
        .assert_json_path("content.blocks.1.body", "Isi\nbaris dua");

    let updated_by: Option<Uuid> = db::query!("SELECT updated_by FROM microsite_drafts WHERE microsite_id = {id_uuid}")
        .select_one_as::<Uuid>()
        .await?;
    assert_eq!(updated_by, Some(demo_id(DEMO_ADMIN_ID)));

    let metadata_only = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "title": "Only Title" }))
        .await;
    metadata_only
        .assert_ok()
        .assert_json_path("microsite.title", "Only Title")
        .assert_json_path("microsite.revision", 3)
        .assert_json_path("content.profile.display_name", "Nama Baru")
        .assert_json_count_at("content.blocks", 2);

    for body in [
        json!({ "expected_revision": 1, "title": "Stale" }),
        json!({ "expected_revision": 2, "title": "Stale" }),
        json!({ "title": "Missing Revision" }),
    ] {
        app.put(format!("/api/v1/microsites/{id}/draft"))
            .token(DEMO_API_TOKEN)
            .json(body)
            .await
            .assert_status(409)
            .assert_json_path("code", "REVISION_CONFLICT");
    }

    let response = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 3,
            "content": { "blocks": [{ "id": "x", "type": "unknown" }] }
        }))
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "content.blocks");

    let response = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "title": "   " }))
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "title");

    let response = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "description": "a".repeat(1001) }))
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "description");

    let response = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "color": "blue" }))
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "color");

    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    let title: Option<String> = db::query!("SELECT title FROM microsites WHERE id = {id_uuid}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(title.as_deref(), Some("Only Title"));
    let revision: Option<i32> = db::query!("SELECT revision FROM microsites WHERE id = {id_uuid}")
        .select_one_as::<i32>()
        .await?;
    assert_eq!(revision, Some(3));

    let empty_slug = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 3, "slug": "!!!" }))
        .await;
    empty_slug
        .assert_ok()
        .assert_json_path("microsite.slug", "")
        .assert_json_path("microsite.revision", 4);

    app.put("/api/v1/microsites/not-a-uuid/draft")
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.put(format!("/api/v1/microsites/{missing}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Nope" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn api_publish_versions_slug_snapshots_deactivation_and_public_api(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    app.get("/api/v1/public/microsites/does-not-exist")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND")
        .assert_json_path("message", "Published microsite not found.");

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Published Title",
            "description": "Published Desc",
            "slug": "good-slug",
            "content": {
                "profile": { "display_name": "Profile V1", "headline": "Halo" },
                "theme": { "accent": "#0f7a4f", "style": "minimal" },
                "blocks": [
                    { "id": "h1", "type": "hero", "title": "Hero V1" },
                    { "id": "t1", "type": "text", "body": "Body V1" }
                ]
            }
        }),
    )
    .await;
    let id = microsite_id(&created);
    let id_uuid = Uuid::parse_str(&id).expect("uuid");

    app.get("/api/v1/public/microsites/good-slug")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("microsite.revision", 1)
        .assert_json_path("microsite.slug", "good-slug")
        .assert_json_path("microsite.published_version", 1)
        .assert_json_path("published.version", 1)
        .assert_json_path("published.title", "Published Title")
        .assert_json_path("published.description", "Published Desc")
        .assert_json_path("published.slug", "good-slug")
        .assert_json_path("published.content.profile.display_name", "Profile V1")
        .assert_json_path("published.content.blocks.0.title", "Hero V1")
        .assert_json_path("published_slug", "good-slug");

    let active_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM microsite_published_versions
         WHERE microsite_id = {id_uuid} AND status = 'active'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(active_count, Some(1));
    let snapshot: Option<String> = db::query!(
        "SELECT content_snapshot::text AS snapshot FROM microsite_published_versions
         WHERE microsite_id = {id_uuid} AND status = 'active'"
    )
    .select_one_as::<String>()
    .await?;
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot.expect("snapshot")).expect("valid json");
    assert_eq!(snapshot["blocks"][0]["title"], "Hero V1");

    let public = app.get("/api/v1/public/microsites/good-slug").await;
    public
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("microsite_id", id.as_str())
        .assert_json_path("title", "Published Title")
        .assert_json_path("description", "Published Desc")
        .assert_json_path("slug", "good-slug")
        .assert_json_path("version", 1)
        .assert_json_path("color", "#0f7a4f")
        .assert_json_path("content.profile.display_name", "Profile V1")
        .assert_json_path("content.profile.headline", "Halo")
        .assert_json_path("content.theme.accent", "#0f7a4f")
        .assert_json_path("content.theme.style", "minimal")
        .assert_json_path("content.blocks.0.id", "h1")
        .assert_json_path("content.blocks.0.title", "Hero V1")
        .assert_json_path("content.blocks.1.body", "Body V1")
        .assert_json_missing_path("workspace_id")
        .assert_json_missing_path("project_id")
        .assert_json_missing_path("owner_id")
        .assert_json_missing_path("owner_name");
    assert!(public.json()["published_at"].is_string());
    let mut leaked_public = public.json();
    if let Some(object) = leaked_public.as_object_mut() {
        object.remove("content");
    }
    let leaked_text = leaked_public.to_string();
    assert!(!leaked_text.contains(DEMO_WORKSPACE_ID));
    assert!(!leaked_text.contains(DEMO_ADMIN_ID));

    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "title": "Draft Title V2",
            "description": "Draft Desc V2",
            "slug": "snapshot-v2",
            "color": "#123456",
            "content": {
                "profile": { "display_name": "Profile V2" },
                "theme": { "accent": "#123456", "style": "bold" },
                "blocks": [{ "id": "h2", "type": "hero", "title": "Hero V2" }]
            }
        }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 2)
        .assert_json_path("microsite.status", "Published");

    let unchanged = app.get("/api/v1/public/microsites/good-slug").await;
    unchanged
        .assert_ok()
        .assert_json_path("title", "Published Title")
        .assert_json_path("slug", "good-slug")
        .assert_json_path("version", 1)
        .assert_json_path("content.profile.display_name", "Profile V1")
        .assert_json_path("content.blocks.0.title", "Hero V1");
    app.get("/api/v1/public/microsites/snapshot-v2")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("microsite.revision", 2)
        .assert_json_path("published.version", 2)
        .assert_json_path("published.slug", "snapshot-v2");
    let versions: Vec<i32> = db::query!(
        "SELECT version FROM microsite_published_versions WHERE microsite_id = {id_uuid} ORDER BY version ASC"
    )
    .select_as::<i32>()
    .await?;
    assert_eq!(versions, vec![1, 2]);
    let statuses: Vec<String> = db::query!(
        "SELECT status FROM microsite_published_versions WHERE microsite_id = {id_uuid} ORDER BY version ASC"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(statuses, vec!["superseded".to_owned(), "active".to_owned()]);

    app.get("/api/v1/public/microsites/good-slug")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    app.get("/api/v1/public/microsites/snapshot-v2")
        .await
        .assert_ok()
        .assert_json_path("title", "Draft Title V2")
        .assert_json_path("description", "Draft Desc V2")
        .assert_json_path("slug", "snapshot-v2")
        .assert_json_path("version", 2)
        .assert_json_path("color", "#123456")
        .assert_json_path("content.profile.display_name", "Profile V2")
        .assert_json_path("content.theme.style", "bold")
        .assert_json_path("content.blocks.0.title", "Hero V2");

    let collision = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Collision", "slug": "snapshot-v2" }),
    )
    .await;
    let collision_id = microsite_id(&collision);
    let collision_uuid = Uuid::parse_str(&collision_id).expect("uuid");
    app.post(format!("/api/v1/microsites/{collision_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED")
        .assert_json_path("field_errors.slug", "slug is already in use");
    let collision_status: Option<String> = db::query!("SELECT status FROM microsites WHERE id = {collision_uuid}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(collision_status.as_deref(), Some("Draft"));
    let collision_versions: Option<i64> =
        db::query!("SELECT count(*) AS count FROM microsite_published_versions WHERE microsite_id = {collision_uuid}")
            .scalar::<i64>()
            .await?;
    assert_eq!(collision_versions, Some(0));

    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 2, "slug": "renamed-slug" }))
        .await
        .assert_ok()
        .assert_json_path("microsite.revision", 3);
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("published.version", 3);
    app.post(format!("/api/v1/microsites/{collision_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("published.version", 1);

    for (slug, title) in [("ab", "Short Slug"), ("abc", "Empty Slug")] {
        let invalid = create_microsite(&app, DEMO_API_TOKEN, json!({ "title": title, "slug": slug })).await;
        let invalid_id = microsite_id(&invalid);
        if slug == "abc" {
            app.put(format!("/api/v1/microsites/{invalid_id}/draft"))
                .token(DEMO_API_TOKEN)
                .json(json!({ "expected_revision": 1, "slug": "!!!" }))
                .await
                .assert_ok()
                .assert_json_path("microsite.slug", "");
        }
        let response = app
            .post(format!("/api/v1/microsites/{invalid_id}/publish"))
            .token(DEMO_API_TOKEN)
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        assert_field_error(&response, "slug");
    }

    let repeated = create_microsite(&app, DEMO_API_TOKEN, json!({ "title": "Repeated", "slug": "ab-cd" })).await;
    let repeated_id = microsite_id(&repeated);
    let repeated_uuid = Uuid::parse_str(&repeated_id).expect("uuid");
    db::query!("UPDATE microsites SET slug = 'ab--cd' WHERE id = {repeated_uuid}")
        .update()
        .await?;
    let response = app
        .post(format!("/api/v1/microsites/{repeated_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await;
    response
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&response, "slug");

    let deactivated = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Inactive Microsite", "slug": "inactive-microsite" }),
    )
    .await;
    let inactive_id = microsite_id(&deactivated);
    let inactive_uuid = Uuid::parse_str(&inactive_id).expect("uuid");
    app.get("/api/v1/public/microsites/inactive-microsite")
        .await
        .assert_ok()
        .assert_json_path("version", 1);
    app.post(format!("/api/v1/microsites/{inactive_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Inactive");
    app.get("/api/v1/public/microsites/inactive-microsite")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    app.post(format!("/api/v1/microsites/{inactive_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("microsite.status", "Published")
        .assert_json_path("published.version", 2);
    let statuses: Vec<String> = db::query!(
        "SELECT status FROM microsite_published_versions WHERE microsite_id = {inactive_uuid} ORDER BY version ASC"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(statuses, vec!["superseded".to_owned(), "active".to_owned()]);
    app.get("/api/v1/public/microsites/inactive-microsite")
        .await
        .assert_ok()
        .assert_json_path("version", 2);

    let deleted = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Deleted Public", "slug": "deleted-public" }),
    )
    .await;
    let deleted_id = Uuid::parse_str(&microsite_id(&deleted)).expect("uuid");
    db::query!("UPDATE microsites SET deleted_at = now() WHERE id = {deleted_id}")
        .update()
        .await?;
    app.get("/api/v1/public/microsites/deleted-public")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    Ok(())
}

#[laravel::test]
async fn public_microsite_is_rate_limited_per_ip_and_slug(app: Application) {
    app.travel_to(
        "2026-06-01T00:00:00Z"
            .parse::<laravel::time::Timestamp>()
            .expect("timestamp"),
    );
    for _ in 0..120 {
        app.get("/api/v1/public/microsites/rate-limited-microsite")
            .with_ip([203, 0, 113, 91])
            .await
            .assert_not_found()
            .assert_json_path("code", "MICROSITE_NOT_FOUND");
    }

    app.get("/api/v1/public/microsites/rate-limited-microsite")
        .with_ip([203, 0, 113, 91])
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.get("/api/v1/public/microsites/rate-limited-microsite")
        .with_ip([203, 0, 113, 92])
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
}

#[laravel::test]
async fn web_microsites_guests_props_abilities_redirects_and_public_page(app: Application) -> laravel::Result<()> {
    let missing = laravel::str::uuid7();
    app.get("/microsites").await.assert_redirect_to("/login");
    app.get(format!("/microsites/{missing}"))
        .await
        .assert_redirect_to("/login");
    app.post("/microsites").await.assert_redirect_to("/login");
    app.put(format!("/microsites/{missing}/draft"))
        .await
        .assert_redirect_to("/login");
    app.post(format!("/microsites/{missing}/publish"))
        .await
        .assert_redirect_to("/login");
    app.post(format!("/microsites/{missing}/deactivate"))
        .await
        .assert_redirect_to("/login");

    app.get("/m/public-microsite")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Public")
        .equals("slug", "public-microsite");

    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Web Microsite",
            "slug": "web-microsite"
        }),
    )
    .await;
    let id = microsite_id(&created);

    app.get("/microsites")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .has_count("microsites", 1)
        .equals("microsites.0.id", id.as_str())
        .equals("microsites.0.title", "Web Microsite")
        .equals("microsites.0.published_version", json!(null))
        .equals("selected", json!(null))
        .has_count("projects", 3)
        .equals("projects.0.id", DEMO_PROJECT_PRODI_ID)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    app.get(format!("/microsites/{id}"))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .has_count("microsites", 1)
        .equals("selected.microsite.id", id.as_str())
        .equals("selected.microsite.title", "Web Microsite")
        .equals("selected.microsite.revision", 1)
        .equals("selected.content.profile.display_name", "Web Microsite")
        .equals("selected.content.theme.style", "minimal")
        .has_count("selected.content.blocks", 0)
        .equals("selected.published", json!(null))
        .equals("selected.published_slug", json!(null))
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    app.get("/microsites")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .has_count("microsites", 1)
        .equals("abilities.create", true)
        .equals("abilities.edit", true)
        .equals("abilities.publish", true);

    create_role(
        workspace_id,
        "web_microsites_create",
        "Web Microsites Create",
        &["create"],
    )
    .await?;
    create_role(workspace_id, "web_microsites_none", "Web Microsites None", &[]).await?;
    create_role(
        workspace_id,
        "web_microsites_responses",
        "Web Microsites Responses",
        &["responses"],
    )
    .await?;
    let create_only = create_member(
        workspace_id,
        "web.microsites.create@nuralink.test",
        "Web Microsites Create",
        "web_microsites_create",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "web.microsites.none@nuralink.test",
        "Web Microsites None",
        "web_microsites_none",
        &[prodi],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "web.microsites.responses@nuralink.test",
        "Web Microsites Responses",
        "web_microsites_responses",
        &[prodi],
    )
    .await?;

    app.get("/microsites")
        .acting_as(&create_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("abilities.create", true)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);
    app.get(format!("/microsites/{id}"))
        .acting_as(&create_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("selected.microsite.id", id.as_str());
    app.get("/microsites")
        .acting_as(&responses_only)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("abilities.create", false)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);
    app.get("/microsites")
        .acting_as(&no_permissions)
        .await
        .assert_forbidden();
    app.get(format!("/microsites/{id}"))
        .acting_as(&no_permissions)
        .await
        .assert_forbidden();

    let web_created = app
        .post("/microsites")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "  Web Created  ",
            "description": " desc ",
            "slug": "web-created",
            "color": "#112233",
            "content": {
                "profile": { "display_name": "Web Profile" },
                "theme": { "accent": "#112233", "style": "warm" },
                "blocks": [{ "id": "h1", "type": "hero", "title": "Halo Web" }]
            }
        }))
        .await;
    let created_id: Option<Uuid> = db::query!("SELECT id FROM microsites WHERE title = 'Web Created'")
        .select_one_as::<Uuid>()
        .await?;
    let created_id = created_id.expect("web created microsite");
    let created_path = format!("/microsites/{created_id}");
    web_created.assert_redirect_to(&created_path);
    app.get(&created_path)
        .acting_as(&admin)
        .with_cookies_from(&web_created)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("selected.microsite.id", created_id.to_string())
        .equals("selected.microsite.title", "Web Created")
        .equals("selected.microsite.description", "desc")
        .equals("selected.microsite.color", "#112233")
        .equals("selected.microsite.revision", 1)
        .equals("selected.content.profile.display_name", "Web Profile")
        .equals("selected.content.blocks.0.title", "Halo Web")
        .flash("toast", "Microsite created.");

    let updated = app
        .put(format!("/microsites/{created_id}/draft"))
        .acting_as(&admin)
        .json(json!({
            "expected_revision": 1,
            "title": "  Web Updated  ",
            "slug": "web-updated",
            "content": {
                "profile": { "display_name": "Web Profile Updated" },
                "theme": { "accent": "#445566", "style": "bold" },
                "blocks": [{ "id": "t1", "type": "text", "body": "Isi web" }]
            }
        }))
        .await;
    updated.assert_redirect_to(&created_path);
    app.get(&created_path)
        .acting_as(&admin)
        .with_cookies_from(&updated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("selected.microsite.title", "Web Updated")
        .equals("selected.microsite.slug", "web-updated")
        .equals("selected.microsite.revision", 2)
        .equals("selected.content.profile.display_name", "Web Profile Updated")
        .equals("selected.content.blocks.0.body", "Isi web")
        .flash("toast", "Draft saved.");
    app.assert_database_has(
        "microsites",
        json!({
            "id": created_id.to_string(),
            "title": "Web Updated",
            "revision": 2,
        }),
    )
    .await;

    let published = app
        .post(format!("/microsites/{created_id}/publish"))
        .acting_as(&admin)
        .await;
    published.assert_redirect_to(&created_path);
    app.get(&created_path)
        .acting_as(&admin)
        .with_cookies_from(&published)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("selected.microsite.status", "Published")
        .equals("selected.microsite.published_version", 1)
        .equals("selected.published.version", 1)
        .equals("selected.published_slug", "web-updated")
        .flash("toast", "Microsite published.");
    let status: Option<String> = db::query!("SELECT status FROM microsites WHERE id = {created_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(status.as_deref(), Some("Published"));

    let deactivated = app
        .post(format!("/microsites/{created_id}/deactivate"))
        .acting_as(&admin)
        .await;
    deactivated.assert_redirect_to(&created_path);
    app.get(&created_path)
        .acting_as(&admin)
        .with_cookies_from(&deactivated)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .equals("selected.microsite.status", "Inactive")
        .flash("toast", "Microsite deactivated.");
    let status: Option<String> = db::query!("SELECT status FROM microsites WHERE id = {created_id}")
        .select_one_as::<String>()
        .await?;
    assert_eq!(status.as_deref(), Some("Inactive"));

    Ok(())
}

#[laravel::test]
async fn web_microsites_validate_json_and_enforce_permissions_and_feature_gate(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let editor = principal(DEMO_EDITOR_ID, DEMO_WORKSPACE_ID).await;

    app.post("/microsites")
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    app.post("/microsites")
        .acting_as(&admin)
        .from("/microsites")
        .form([("title", "Form Body")])
        .await
        .assert_redirect_back_with_errors(&["general"]);

    let invalid_web = app
        .post("/microsites")
        .acting_as(&admin)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Invalid Web Content",
            "content": { "blocks": [{ "id": "x", "type": "hero" }] }
        }))
        .await;
    invalid_web
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR");
    assert_field_error(&invalid_web, "content.blocks");

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Admin Protected Microsite", "slug": "admin-protected-microsite" }),
    )
    .await;
    let id = microsite_id(&created);

    app.put(format!("/microsites/{id}/draft"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.general", "Failed to parse JSON body");

    create_role(
        workspace_id,
        "web_microsites_perm_create",
        "Web Microsites Perm Create",
        &["create"],
    )
    .await?;
    create_role(
        workspace_id,
        "web_microsites_perm_none",
        "Web Microsites Perm None",
        &[],
    )
    .await?;
    let create_only = create_member(
        workspace_id,
        "web.microsites.perm.create@nuralink.test",
        "Web Microsites Perm Create",
        "web_microsites_perm_create",
        &[prodi],
    )
    .await?;
    let no_permissions = create_member(
        workspace_id,
        "web.microsites.perm.none@nuralink.test",
        "Web Microsites Perm None",
        "web_microsites_perm_none",
        &[prodi],
    )
    .await?;

    let created_by_custom = app
        .post("/microsites")
        .acting_as(&create_only)
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Custom Web Create" }))
        .await;
    created_by_custom.assert_redirect_contains("/microsites/");

    app.post("/microsites")
        .acting_as(&no_permissions)
        .json(json!({ "project_id": DEMO_PROJECT_PRODI_ID, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.put(format!("/microsites/{id}/draft"))
        .acting_as(&create_only)
        .json(json!({ "expected_revision": 1, "title": "Denied" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    app.put(format!("/microsites/{id}/draft"))
        .acting_as(&editor)
        .json(json!({ "expected_revision": 1, "title": "Editor Hijack" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.post(format!("/microsites/{id}/publish"))
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post(format!("/microsites/{id}/deactivate"))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    set_feature_enabled(workspace_id, "microsites", false).await?;
    app.get("/microsites")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Microsites/Index")
        .has_count("microsites", 0)
        .equals("abilities.create", false)
        .equals("abilities.edit", false)
        .equals("abilities.publish", false);

    Ok(())
}

#[laravel::test]
async fn web_microsite_frontend_assets_exist_and_reference_expected_routes(app: Application) {
    let _ = app;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for path in [
        "resources/js/pages/Microsites/Index.tsx",
        "resources/js/pages/Microsites/Public.tsx",
        "resources/js/types/microsites.ts",
    ] {
        assert!(root.join(path).exists(), "missing frontend asset: {path}");
    }

    let index = std::fs::read_to_string(root.join("resources/js/pages/Microsites/Index.tsx")).expect("index page");
    assert!(index.contains("MicrositesIndexProps"));
    assert!(index.contains("Microsites"));

    let public = std::fs::read_to_string(root.join("resources/js/pages/Microsites/Public.tsx")).expect("public page");
    assert!(public.contains("/api/v1/public/microsites/"));

    let types = std::fs::read_to_string(root.join("resources/js/types/microsites.ts")).expect("types");
    assert!(types.contains("MicrositesIndexProps"));
    assert!(types.contains("PublicMicrositeDto"));
    assert!(types.contains("MicrositeDetailDto"));
}

#[laravel::test]
async fn microsite_lifecycle_records_audit_events(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Audit Microsite",
            "slug": "audit-microsite"
        }),
    )
    .await;
    let id = microsite_id(&created);

    app.put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({ "expected_revision": 1, "title": "Audit Microsite Updated" }))
        .await
        .assert_ok();
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.post(format!("/api/v1/microsites/{id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let audit = app.get("/api/v1/workspace/audit").token(DEMO_API_TOKEN).await;
    audit.assert_ok();
    let events = audit.json()["events"].clone();
    let events = events.as_array().expect("events array");
    let for_target = |action: &str| {
        events
            .iter()
            .find(|event| event["action"] == action && event["target_id"] == id.as_str())
            .unwrap_or_else(|| panic!("missing audit event {action}"))
            .clone()
    };

    let created_event = for_target("microsite_created");
    assert_eq!(created_event["target_type"], "microsite");
    assert_eq!(created_event["user_id"], DEMO_ADMIN_ID);
    assert_eq!(
        created_event["metadata"],
        json!({
            "title": "Audit Microsite",
            "slug": "audit-microsite",
            "project_id": DEMO_PROJECT_PRODI_ID,
        })
    );

    let updated_event = for_target("microsite_updated");
    assert_eq!(updated_event["target_type"], "microsite");
    assert_eq!(updated_event["metadata"]["title"], "Audit Microsite Updated");
    assert_eq!(updated_event["metadata"]["slug"], "audit-microsite");
    assert_eq!(updated_event["metadata"]["revision"], 2);

    let published_event = for_target("microsite_published");
    assert_eq!(published_event["target_type"], "microsite");
    assert_eq!(
        published_event["metadata"],
        json!({ "version": 1, "slug": "audit-microsite" })
    );

    let deactivated_event = for_target("microsite_deactivated");
    assert_eq!(deactivated_event["target_type"], "microsite");
    assert_eq!(deactivated_event["metadata"], json!({ "slug": "audit-microsite" }));

    Ok(())
}

#[laravel::test]
async fn api_microsite_profile_normalizes_visibility_and_social_items(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let created = create_microsite(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Profil Sosial",
            "slug": "profil-sosial",
            "content": {
                "profile": {
                    "display_name": "Rani",
                    "bio": "Konsultan UX",
                    "show_avatar": false,
                    "show_bio": true,
                    "social_items": [
                        { "id": "ig", "platform": "Instagram", "label": " Instagram ", "url": " https://instagram.com/rani ", "active": true },
                        { "id": "mail", "platform": "Email", "url": " rani@example.test ", "active": false },
                        { "id": "wa", "platform": "WhatsApp", "url": "https://wa.me/62812", "icon": "MessageCircle" },
                        { "id": "tel", "platform": "Telepon", "url": "tel:+62812" }
                    ]
                }
            }
        }),
    )
    .await;
    let content = &created["content"];
    assert_eq!(content["profile"]["show_avatar"], false);
    assert_eq!(content["profile"]["show_title"], true);
    assert_eq!(content["profile"]["show_bio"], true);
    assert_eq!(content["profile"]["show_socials"], true);
    assert_eq!(content["profile"]["show_branding"], true);
    let items = content["profile"]["social_items"].as_array().expect("social items");
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["id"], "ig");
    assert_eq!(items[0]["label"], "Instagram");
    assert_eq!(items[0]["url"], "https://instagram.com/rani");
    assert_eq!(items[0]["active"], true);
    assert_eq!(items[1]["url"], "rani@example.test");
    assert_eq!(items[1]["active"], false);
    assert_eq!(items[2]["icon"], "MessageCircle");
    assert_eq!(items[3]["url"], "tel:+62812");

    // Updating to an empty social list and hidden branding persists through publish.
    let id = microsite_id(&created);
    let updated = app
        .put(format!("/api/v1/microsites/{id}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "content": {
                "profile": {
                    "display_name": "Rani",
                    "show_socials": false,
                    "show_branding": false,
                    "social_items": []
                }
            }
        }))
        .await;
    updated.assert_ok();
    let updated_content = &updated.json()["content"];
    assert_eq!(updated_content["profile"]["show_socials"], false);
    assert_eq!(updated_content["profile"]["show_branding"], false);
    assert_eq!(updated_content["profile"]["social_items"], json!([]));

    // Validation: malformed URL, duplicate id, wrong flag/item types and unknown keys are rejected.
    for profile in [
        json!({ "social_items": [{ "id": "a", "platform": "Web", "url": "javascript:alert(1)" }] }),
        json!({ "social_items": [{ "id": "a", "platform": "Web", "url": "https://example.test" }, { "id": "a", "platform": "X", "url": "" }] }),
        json!({ "social_items": [{ "id": "a", "platform": "Web", "url": "", "active": "yes" }] }),
        json!({ "social_items": [{ "id": "a", "platform": "Web", "url": "", "extra": 1 }] }),
        json!({ "social_items": "not-an-array" }),
    ] {
        let response = app
            .post("/api/v1/microsites")
            .token(DEMO_API_TOKEN)
            .json(json!({
                "title": "Invalid Social",
                "slug": "invalid-social",
                "content": { "profile": profile }
            }))
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        assert_field_error(&response, "content.profile.social_items");
    }
    let bad_flag = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "title": "Invalid Flag",
            "slug": "invalid-flag",
            "content": { "profile": { "show_avatar": "false" } }
        }))
        .await;
    bad_flag
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_FAILED");
    assert_field_error(&bad_flag, "content.profile.show_avatar");

    Ok(())
}

#[laravel::test]
async fn public_microsite_clicks_validate_targets_increment_counters_and_rate_limit(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(
        "2026-06-01T00:00:00Z"
            .parse::<laravel::time::Timestamp>()
            .expect("timestamp"),
    );
    let published = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "title": "Klik Publik",
            "slug": "klik-publik",
            "content": {
                "profile": {
                    "social_items": [
                        { "id": "a", "platform": "Web", "url": "https://example.test", "active": true },
                        { "id": "off", "platform": "Off", "url": "https://example.test", "active": false },
                        { "id": "empty", "platform": "Kosong", "url": "", "active": true }
                    ]
                },
                "blocks": [{ "id": "b1", "type": "text", "body": "Halo" }]
            }
        }),
    )
    .await;
    let microsite_id = Uuid::parse_str(&microsite_id(&published)).expect("uuid");
    let url = "/api/v1/public/microsites/klik-publik/clicks";

    // Active block click increments once per request.
    for expected in 1..=2 {
        app.post(url)
            .json(json!({ "blockId": "b1" }))
            .await
            .assert_ok()
            .assert_json_path("success", true)
            .assert_json_path("accepted", true);
        let clicks: Option<i64> = db::query!(
            "SELECT clicks FROM microsite_block_clicks
             WHERE microsite_id = {microsite_id} AND block_id = 'b1'"
        )
        .select_one_as::<i64>()
        .await?;
        assert_eq!(clicks, Some(expected));
    }

    // Active social item with a nonblank URL is accepted (camelCase and snake_case body).
    app.post(url)
        .json(json!({ "blockId": "social:a" }))
        .await
        .assert_ok()
        .assert_json_path("accepted", true);
    app.post(url).json(json!({ "block_id": "social:a" })).await.assert_ok();
    let social_clicks: Option<i64> = db::query!(
        "SELECT clicks FROM microsite_block_clicks
         WHERE microsite_id = {microsite_id} AND block_id = 'social:a'"
    )
    .select_one_as::<i64>()
    .await?;
    assert_eq!(social_clicks, Some(2));

    // Inactive, empty-URL, unknown block and unknown social targets are rejected.
    for block_id in [
        "social:off",
        "social:empty",
        "social:missing",
        "missing-block",
        "social:",
    ] {
        app.post(url)
            .json(json!({ "blockId": block_id }))
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BLOCK_ID");
    }
    app.post(url)
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("code", "MISSING_BLOCK_ID");
    app.post(url)
        .json(json!({ "blockId": "   " }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "MISSING_BLOCK_ID");
    app.post(url)
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_JSON");
    app.post("/api/v1/public/microsites/tidak-ada/clicks")
        .json(json!({ "blockId": "b1" }))
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    // Click limiter allows 60 requests/minute per slug + block + IP, then rejects with 429.
    let ip = [203, 0, 113, 77];
    for _ in 0..60 {
        app.post(url)
            .with_ip(ip)
            .json(json!({ "blockId": "b1" }))
            .await
            .assert_ok();
    }
    app.post(url)
        .with_ip(ip)
        .json(json!({ "blockId": "b1" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMIT_EXCEEDED");
    app.post(url)
        .with_ip([203, 0, 113, 78])
        .json(json!({ "blockId": "b1" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn public_microsite_visitor_count_increments_on_views_and_hides_inactive_sites(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(
        "2026-06-01T00:00:00Z"
            .parse::<laravel::time::Timestamp>()
            .expect("timestamp"),
    );
    let published = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({ "title": "Kunjungan Publik", "slug": "kunjungan-publik" }),
    )
    .await;
    let id = microsite_id(&published);
    let show_url = "/api/v1/public/microsites/kunjungan-publik";
    let count_url = "/api/v1/public/microsites/kunjungan-publik/visitor-count";

    app.get(show_url).await.assert_ok();
    app.get(count_url)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("views", 1);
    app.get(show_url).await.assert_ok();
    app.get(show_url).await.assert_ok();
    app.get(count_url).await.assert_ok().assert_json_path("views", 3);

    // Clicks must not be counted as page views.
    app.post("/api/v1/public/microsites/kunjungan-publik/clicks")
        .json(json!({ "blockId": "social:a" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BLOCK_ID");
    app.get(count_url).await.assert_ok().assert_json_path("views", 3);

    app.get("/api/v1/public/microsites/tidak-ada/visitor-count")
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    app.post(format!("/api/v1/microsites/{id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get(count_url)
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");
    app.get(show_url)
        .await
        .assert_not_found()
        .assert_json_path("code", "MICROSITE_NOT_FOUND");

    Ok(())
}
