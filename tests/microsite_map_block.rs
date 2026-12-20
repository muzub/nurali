mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID};
use laravel::testing::prelude::*;
use serde_json::json;
use support::seed_demo;

#[laravel::test]
async fn microsite_map_block_normalizes_aliases_validates_urls_and_publishes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let created = app
        .post("/api/v1/microsites")
        .token(DEMO_API_TOKEN)
        .json(json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": "Lokasi QA",
            "slug": "lokasi-qa"
        }))
        .await;
    created.assert_created();
    let id = created.json()["microsite"]["id"]
        .as_str()
        .expect("microsite id")
        .to_owned();
    let draft_url = format!("/api/v1/microsites/{id}/draft");

    let updated = app
        .put(&draft_url)
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "content": {
                "profile": { "display_name": "Lokasi QA" },
                "theme": { "accent": "#0f7a4f", "style": "minimal" },
                "blocks": [
                    {
                        "id": "map-1",
                        "type": "map",
                        "title": "  Kantor Pusat  ",
                        "address": "  Jl. Salemba Raya  ",
                        "url": "  https://maps.app.goo.gl/abc  ",
                        "map_query": "  FEB UI Salemba  ",
                        "map_label": "  Buka peta  "
                    },
                    {
                        "id": "map-2",
                        "type": "map",
                        "title": "Monas",
                        "mapQuery": "  Monumen Nasional  ",
                        "mapLabel": "  Petunjuk arah  "
                    }
                ]
            }
        }))
        .await;
    updated
        .assert_ok()
        .assert_json_path("content.blocks.0.id", "map-1")
        .assert_json_path("content.blocks.0.type", "map")
        .assert_json_path("content.blocks.0.title", "Kantor Pusat")
        .assert_json_path("content.blocks.0.address", "Jl. Salemba Raya")
        .assert_json_path("content.blocks.0.url", "https://maps.app.goo.gl/abc")
        .assert_json_path("content.blocks.0.map_query", "FEB UI Salemba")
        .assert_json_path("content.blocks.0.map_label", "Buka peta")
        .assert_json_path("content.blocks.1.id", "map-2")
        .assert_json_path("content.blocks.1.map_query", "Monumen Nasional")
        .assert_json_path("content.blocks.1.map_label", "Petunjuk arah");
    let updated_json = updated.json();
    let second_block = &updated_json["content"]["blocks"][1];
    assert!(second_block.get("mapQuery").is_none());
    assert!(second_block.get("mapLabel").is_none());

    // Unsafe URLs, unknown keys and overlong fields are rejected.
    let invalid_blocks = [
        json!({ "id": "bad-1", "type": "map", "title": "X", "url": "javascript:alert(1)" }),
        json!({ "id": "bad-2", "type": "map", "title": "X", "url": "https://www.google.com/maps", "extra": true }),
        json!({ "id": "bad-3", "type": "map", "title": "X", "map_query": "a".repeat(161) }),
        json!({ "id": "bad-4", "type": "map", "title": "X", "map_label": "a".repeat(61) }),
    ];
    let revision = updated.json()["microsite"]["revision"].as_i64().expect("revision");
    for block in invalid_blocks {
        let response = app
            .put(&draft_url)
            .token(DEMO_API_TOKEN)
            .json(json!({
                "expected_revision": revision,
                "content": {
                    "profile": { "display_name": "Lokasi QA" },
                    "theme": { "accent": "#0f7a4f", "style": "minimal" },
                    "blocks": [block]
                }
            }))
            .await;
        response
            .assert_unprocessable()
            .assert_json_path("code", "VALIDATION_FAILED");
        let body = response.json();
        let field_error = body["field_errors"]["content.blocks"]
            .as_str()
            .unwrap_or_else(|| panic!("expected field_errors.content.blocks in {body}"));
        assert!(!field_error.is_empty());
    }

    // Published snapshot exposes the canonical map fields publicly.
    app.post(format!("/api/v1/microsites/{id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/microsites/lokasi-qa")
        .await
        .assert_ok()
        .assert_json_path("slug", "lokasi-qa")
        .assert_json_path("content.blocks.0.type", "map")
        .assert_json_path("content.blocks.0.title", "Kantor Pusat")
        .assert_json_path("content.blocks.0.address", "Jl. Salemba Raya")
        .assert_json_path("content.blocks.0.url", "https://maps.app.goo.gl/abc")
        .assert_json_path("content.blocks.0.map_query", "FEB UI Salemba")
        .assert_json_path("content.blocks.0.map_label", "Buka peta")
        .assert_json_path("content.blocks.1.type", "map")
        .assert_json_path("content.blocks.1.map_query", "Monumen Nasional");

    Ok(())
}
