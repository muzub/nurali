mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, principal, seed_demo,
    set_feature_enabled, submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn linked_officer(id: &str, user_id: Uuid, email: &str, name: &str, active: bool) -> Value {
    json!({
        "id": id,
        "user_id": user_id.to_string(),
        "email": email,
        "name": name,
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": active
    })
}

fn external_officer(id: &str, email: &str, name: &str, role: Option<&str>, active: bool) -> Value {
    let mut officer = json!({
        "id": id,
        "email": email,
        "name": name,
        "start_time": "",
        "end_time": "",
        "days": [],
        "active": active
    });
    if let Some(role) = role {
        officer["role"] = json!(role);
    }
    officer
}

async fn create_access_page(app: &Application, slug: &str, approval: bool, officers: Value) -> (String, String) {
    create_published_page(
        app,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "title": format!("Access Page {slug}"),
            "slug": slug,
            "initial_draft": {
                "fields": [{ "id": "f_name", "type": "short", "label": "Nama", "required": true }],
                "settings": {
                    "approval": approval,
                    "officers": officers
                }
            }
        }),
    )
    .await
}

fn find_actor<'a>(list: &'a Value, display_name: &str, source: &str) -> &'a Value {
    list["actors"]
        .as_array()
        .expect("actors array")
        .iter()
        .find(|actor| actor["display_name"] == display_name && actor["source"] == source)
        .unwrap_or_else(|| panic!("missing actor {display_name} from {source} in {list}"))
}

fn actor_count(list: &Value, display_name: &str, source: &str) -> usize {
    list["actors"]
        .as_array()
        .expect("actors array")
        .iter()
        .filter(|actor| actor["display_name"] == display_name && actor["source"] == source)
        .count()
}

async fn issue_link(
    app: &Application,
    asset_id: &str,
    submission_id: &str,
    officer_id: &str,
) -> laravel::testing::TestResponse {
    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/discussion/links"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({ "page_officer_id": officer_id }))
    .await
}

fn token_from_link(link: &str) -> String {
    link.rsplit('/').next().expect("token segment").to_owned()
}

fn session_cookie_name(response: &laravel::testing::TestResponse) -> String {
    let set_cookie = response.header("set-cookie").unwrap_or("");
    if set_cookie.starts_with("__Host-tautan_discussion=") {
        "__Host-tautan_discussion".to_owned()
    } else {
        "tautan_discussion".to_owned()
    }
}

#[laravel::test]
async fn access_list_actor_composition_filters_pagination_and_identifier_errors(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(
        workspace_id,
        "access_approver",
        "Access Approver",
        &["responses", "approve"],
    )
    .await?;
    create_role(workspace_id, "access_viewer", "Access Viewer", &["responses"]).await?;
    create_role(workspace_id, "access_noresp", "Access No Resp", &["edit"]).await?;

    let budi = create_member(
        workspace_id,
        "budi.approver@example.test",
        "Budi Approver",
        "access_approver",
        &[prodi],
    )
    .await?;
    let ani = create_member(
        workspace_id,
        "ani.viewer@example.test",
        "Ani Viewer",
        "access_viewer",
        &[prodi],
    )
    .await?;
    let _nina = create_member(
        workspace_id,
        "nina.noresp@example.test",
        "Nina Noresp",
        "access_noresp",
        &[prodi],
    )
    .await?;
    let oki = create_member(
        workspace_id,
        "oki.outsider@example.test",
        "Oki Outsider",
        "access_viewer",
        &[],
    )
    .await?;
    let citra = create_member(
        workspace_id,
        "citra.roster@example.test",
        "Citra Roster",
        "access_viewer",
        &[],
    )
    .await?;

    create_api_token(budi.user.id, workspace_id, "access-budi-token").await?;
    create_api_token(ani.user.id, workspace_id, "access-ani-token").await?;
    create_api_token(oki.user.id, workspace_id, "access-oki-token").await?;
    create_api_token(citra.user.id, workspace_id, "access-citra-token").await?;

    let (page_a, slug_a) = create_access_page(
        &app,
        "access-page-a",
        true,
        json!([
            linked_officer(
                "o-budi",
                budi.user.id,
                "budi.approver@example.test",
                "Budi Approver",
                true
            ),
            linked_officer(
                "o-citra",
                citra.user.id,
                "citra.roster@example.test",
                "Citra Roster",
                true
            ),
            external_officer(
                "ext-1",
                "shared.ext@example.test",
                "Eka Shared",
                Some("Koordinator"),
                true
            ),
            external_officer("ext-2", "second.ext@example.test", "Fajar Second", None, true),
            external_officer("ext-off", "off.ext@example.test", "Off External", None, false)
        ]),
    )
    .await;
    let (page_b, slug_b) = create_access_page(
        &app,
        "access-page-b",
        false,
        json!([
            linked_officer("o-ani", ani.user.id, "ani.viewer@example.test", "Ani Viewer", true),
            external_officer("ext-3", "shared.ext@example.test", "Eka Shared", None, true)
        ]),
    )
    .await;
    let _ = slug_b;

    // Workspace list scoped to Prodi: internal members, linked page officers and grouped external actors.
    let workspace = app
        .get(format!(
            "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    workspace
        .assert_ok()
        .assert_json_path("scope", "workspace")
        .assert_json_path("next_cursor", Value::Null);
    let workspace_json = workspace.json();
    assert_eq!(workspace_json["total"], 8, "workspace actors: {workspace_json}");
    let budi_workspace = find_actor(&workspace_json, "Budi Approver", "workspace");
    assert_eq!(budi_workspace["kind"], "internal");
    assert_eq!(budi_workspace["role_label"], "Access Approver");
    assert_eq!(budi_workspace["access_state"], "active");
    assert_eq!(budi_workspace["capabilities"]["view_answers"], true);
    assert_eq!(budi_workspace["capabilities"]["send_message"], true);
    assert_eq!(
        budi_workspace["capabilities"]["change_status"], false,
        "workspace gate is disabled"
    );
    assert!(budi_workspace.get("page_count").is_none());
    assert_eq!(actor_count(&workspace_json, "Budi Approver", "page"), 1);
    assert_eq!(actor_count(&workspace_json, "Ani Viewer", "page"), 1);
    assert_eq!(actor_count(&workspace_json, "Citra Roster", "page"), 1);
    assert_eq!(actor_count(&workspace_json, "Nina Noresp", "workspace"), 0);
    assert_eq!(actor_count(&workspace_json, "Oki Outsider", "workspace"), 0);
    assert_eq!(actor_count(&workspace_json, "Ani Viewer", "workspace"), 1);
    assert_eq!(actor_count(&workspace_json, "Citra Roster", "workspace"), 0);
    let ani_workspace = find_actor(&workspace_json, "Ani Viewer", "workspace");
    assert_eq!(ani_workspace["capabilities"]["send_message"], false);
    assert_eq!(ani_workspace["role_label"], "Access Viewer");
    let citra_page = find_actor(&workspace_json, "Citra Roster", "page");
    assert_eq!(citra_page["role_label"], "Petugas");
    assert_eq!(citra_page["capabilities"]["send_message"], true);
    assert_eq!(citra_page["capabilities"]["change_status"], false);
    assert_eq!(actor_count(&workspace_json, "Off External", "link"), 0);
    let eka = find_actor(&workspace_json, "Eka Shared", "link");
    assert_eq!(eka["kind"], "external");
    assert_eq!(eka["role_label"], "Koordinator");
    assert_eq!(eka["access_state"], "link_required");
    assert_eq!(
        eka["capabilities"],
        json!({ "view_answers": true, "send_message": true, "change_status": false })
    );
    assert_eq!(eka["page_count"], 2);
    let fajar = find_actor(&workspace_json, "Fajar Second", "link");
    assert_eq!(fajar["role_label"], "Petugas Eksternal");
    assert_eq!(fajar["page_count"], 1);
    assert!(
        !workspace.text().contains('@'),
        "access list must not expose email addresses"
    );
    assert_eq!(workspace_json["actors"][0]["kind"], "internal");
    assert_eq!(
        workspace_json["actors"]
            .as_array()
            .expect("actors")
            .last()
            .expect("last actor")["kind"],
        "external"
    );
    // Admins are excluded from the actor rows.
    assert_eq!(actor_count(&workspace_json, "Super Admin", "workspace"), 0);

    // Filters: case-insensitive name/role substring, exact kind, capability, unknown capability ignored.
    let external_only = app
        .get(format!(
            "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&kind=external&limit=1"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    external_only
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("next_cursor", "MQ")
        .assert_json_path("actors.0.display_name", "Eka Shared");
    let external_next = app
        .get(format!(
            "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&kind=external&limit=1&after=MQ"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    external_next
        .assert_ok()
        .assert_json_path("total", 2)
        .assert_json_path("next_cursor", Value::Null)
        .assert_json_path("actors.0.display_name", "Fajar Second");
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&kind=external&q=ekA"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("actors.0.display_name", "Eka Shared");
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&q=access%20approver"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("actors.0.role_label", "Access Approver");
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&capability=status"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("total", 0)
    .assert_json_path("actors", json!([]));
    let chat_internal = app
        .get(format!(
            "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&capability=chat&kind=internal"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    chat_internal.assert_ok().assert_json_path("total", 5);
    let unknown_capability = app
        .get(format!(
            "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&capability=bogus"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    unknown_capability.assert_ok().assert_json_path("total", 8);

    // Invalid cursor -> 422 VALIDATION_FAILED (fixture 004); beyond range -> empty slice (fixture 005).
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&after=LTE"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_unprocessable()
    .assert_json_path("code", "VALIDATION_FAILED");
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&kind=external&q=fajar&after=Mw"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("total", 1)
    .assert_json_path("actors", json!([]))
    .assert_json_path("next_cursor", Value::Null);

    // Non-admin project access: assigned project allowed, unassigned project forbidden (fixture 001).
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}"
    ))
    .token("access-ani-token")
    .await
    .assert_ok()
    .assert_json_path("scope", "workspace");
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={}",
        Uuid::nil()
    ))
    .token("access-ani-token")
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/workspace/pages-responses/access")
        .token("access-oki-token")
        .await
        .assert_ok()
        .assert_json_path("total", 0)
        .assert_json_path("actors", json!([]));
    app.get("/api/v1/workspace/pages-responses/access?project_id=not-a-uuid")
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_ID");

    // Page scope: workspace rows + page roster rows; approval gate uses current approval.
    let page_list = app
        .get(format!("/api/v1/assets/{page_a}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_list.assert_ok().assert_json_path("scope", "page");
    let page_json = page_list.json();
    assert_eq!(page_json["total"], 7, "page actors: {page_json}");
    let budi_page_workspace = find_actor(&page_json, "Budi Approver", "workspace");
    assert_eq!(budi_page_workspace["capabilities"]["send_message"], true);
    assert_eq!(budi_page_workspace["capabilities"]["change_status"], true);
    let budi_page_officer = find_actor(&page_json, "Budi Approver", "page");
    assert_eq!(budi_page_officer["capabilities"]["change_status"], true);
    let ani_page_workspace = find_actor(&page_json, "Ani Viewer", "workspace");
    assert_eq!(ani_page_workspace["capabilities"]["send_message"], false);
    assert_eq!(ani_page_workspace["capabilities"]["change_status"], false);
    let eka_page = find_actor(&page_json, "Eka Shared", "link");
    assert_eq!(eka_page["access_state"], "link_required");
    assert_eq!(eka_page["page_count"], 1);

    // Page B has approval disabled -> status capability false even for approvers.
    let page_b_list = app
        .get(format!("/api/v1/assets/{page_b}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_b_list.assert_ok();
    let page_b_json = page_b_list.json();
    assert_eq!(
        find_actor(&page_b_json, "Budi Approver", "workspace")["capabilities"]["change_status"],
        false
    );
    assert_eq!(
        find_actor(&page_b_json, "Ani Viewer", "page")["capabilities"]["change_status"],
        false
    );

    // Response scope authorization: active roster officer outside the project is allowed,
    // other readers need project access; external actors without live grants are omitted.
    let receipt = submit_public_page(&app, &slug_a, json!({ "f_name": "Siti" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();

    app.get(format!("/api/v1/assets/{page_a}/submissions/{submission_id}/access"))
        .token("access-oki-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{page_a}/access"))
        .token("access-oki-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{page_a}/access"))
        .token("access-citra-token")
        .await
        .assert_ok()
        .assert_json_path("scope", "page");
    app.get(format!("/api/v1/assets/{page_a}/submissions/{submission_id}/access"))
        .token("access-citra-token")
        .await
        .assert_ok()
        .assert_json_path("scope", "response");

    let response_list = app
        .get(format!("/api/v1/assets/{page_a}/submissions/{submission_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    response_list.assert_ok().assert_json_path("scope", "response");
    let response_json = response_list.json();
    assert_eq!(response_json["total"], 5, "response actors: {response_json}");
    assert_eq!(actor_count(&response_json, "Eka Shared", "link"), 0);
    assert_eq!(actor_count(&response_json, "Fajar Second", "link"), 0);
    assert_eq!(
        find_actor(&response_json, "Budi Approver", "workspace")["capabilities"]["change_status"],
        true
    );
    assert_eq!(
        find_actor(&response_json, "Budi Approver", "page")["capabilities"]["change_status"],
        true
    );

    // Web session JSON route for the access sheet.
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let web_access = app
        .get(format!("/responses/{page_a}/{submission_id}/access?kind=external"))
        .acting_as(&admin)
        .await;
    web_access
        .assert_ok()
        .assert_json_path("scope", "response")
        .assert_json_path("total", 0);

    // Missing resources -> 404 NOT_FOUND; malformed identifier -> 400 INVALID_ID (fixture 008).
    app.get(format!("/api/v1/assets/{}/access", Uuid::nil()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{page_a}/submissions/{}/access", Uuid::nil()))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/assets/not-a-uuid/access")
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_ID");
    app.get("/api/v1/assets/not-a-uuid/submissions/also-bad/access")
        .token(DEMO_API_TOKEN)
        .await
        .assert_status(400)
        .assert_json_path("code", "INVALID_ID");
    app.get("/api/v1/workspace/pages-responses/access")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn access_list_external_liveness_tokens_public_scope_and_strict_expiry(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(workspace_id, "access_responder", "Access Responder", &["responses"]).await?;
    create_role(workspace_id, "access_noresp", "Access No Responder", &["edit"]).await?;
    let member_in = create_member(
        workspace_id,
        "member.in@example.test",
        "Maya Internal",
        "access_responder",
        &[prodi],
    )
    .await?;
    let member_out = create_member(
        workspace_id,
        "member.out@example.test",
        "Oki Outsider",
        "access_responder",
        &[],
    )
    .await?;
    let roster_only = create_member(
        workspace_id,
        "roster.only@example.test",
        "Rina Roster",
        "access_responder",
        &[],
    )
    .await?;
    let no_resp = create_member(
        workspace_id,
        "no.resp@example.test",
        "Nina Noresp",
        "access_noresp",
        &[prodi],
    )
    .await?;
    create_api_token(member_in.user.id, workspace_id, "access-member-in-token").await?;
    create_api_token(member_out.user.id, workspace_id, "access-member-out-token").await?;
    create_api_token(roster_only.user.id, workspace_id, "access-roster-only-token").await?;
    create_api_token(no_resp.user.id, workspace_id, "access-noresp-token").await?;

    let (asset_id, slug) = create_access_page(
        &app,
        "access-live-page",
        true,
        json!([
            linked_officer(
                "o-roster",
                roster_only.user.id,
                "roster.only@example.test",
                "Rina Roster",
                true
            ),
            external_officer("ext-live", "live.ext@example.test", "Live External", None, true)
        ]),
    )
    .await;
    let receipt = submit_public_page(&app, &slug, json!({ "f_name": "Budi" })).await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();

    // Responses permission is required for all three authenticated scopes.
    app.get(format!("/api/v1/assets/{asset_id}/access"))
        .token("access-noresp-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token("access-noresp-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get("/api/v1/workspace/pages-responses/access")
        .token("access-noresp-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    // Active roster officer outside the project can view page + response access; other outsiders cannot.
    app.get(format!("/api/v1/assets/{asset_id}/access"))
        .token("access-roster-only-token")
        .await
        .assert_ok()
        .assert_json_path("scope", "page");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token("access-roster-only-token")
        .await
        .assert_ok()
        .assert_json_path("scope", "response");
    app.get(format!("/api/v1/assets/{asset_id}/access"))
        .token("access-member-out-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token("access-member-out-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/access"))
        .token("access-member-in-token")
        .await
        .assert_ok();

    // Before issuing a link: page shows link_required, response omits the non-live external actor.
    let page_before = app
        .get(format!("/api/v1/assets/{asset_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_before.assert_ok().assert_json_path("scope", "page");
    let page_before_json = page_before.json();
    let external_before = find_actor(&page_before_json, "Live External", "link");
    assert_eq!(external_before["access_state"], "link_required");
    assert_eq!(external_before["page_count"], 1);
    let response_before = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    response_before.assert_ok();
    let response_before_json = response_before.json();
    assert_eq!(actor_count(&response_before_json, "Live External", "link"), 0);
    assert_eq!(actor_count(&response_before_json, "Rina Roster", "page"), 1);
    assert_eq!(actor_count(&response_before_json, "Maya Internal", "workspace"), 1);

    // Issue a grant: page actor flips to active; response includes it but keeps link_required.
    let issued = issue_link(&app, &asset_id, &submission_id, "ext-live").await;
    issued.assert_ok();
    let raw_token = token_from_link(issued.json()["link"].as_str().expect("link"));
    let page_after = app
        .get(format!("/api/v1/assets/{asset_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_after.assert_ok();
    let page_after_json = page_after.json();
    assert_eq!(
        find_actor(&page_after_json, "Live External", "link")["access_state"],
        "active"
    );
    let workspace_after = app
        .get("/api/v1/workspace/pages-responses/access")
        .token(DEMO_API_TOKEN)
        .await;
    workspace_after.assert_ok();
    assert_eq!(
        find_actor(&workspace_after.json(), "Live External", "link")["access_state"],
        "active"
    );
    let response_after = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    response_after.assert_ok();
    let response_after_json = response_after.json();
    let external_after = find_actor(&response_after_json, "Live External", "link");
    assert_eq!(external_after["access_state"], "link_required", "legacy response quirk");
    assert_eq!(external_after["capabilities"]["change_status"], false);
    let response_total = response_after_json["total"].as_i64().expect("total");

    // Public access endpoint uses the discussion session scope only and ignores filter inputs.
    let exchanged = app
        .post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 210])
        .json(json!({ "token": raw_token }))
        .await;
    exchanged.assert_ok();
    let cookie_name = session_cookie_name(&exchanged);
    let cookie = exchanged.cookie(&cookie_name).expect("session cookie");
    let public_no_cookie = app.get("/api/v1/public/discussion-access/access").await;
    public_no_cookie
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    app.get("/api/v1/public/discussion-access/access")
        .cookie(&cookie_name, "not-a-session")
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    let public_list = app
        .get("/api/v1/public/discussion-access/access?kind=internal&limit=0&q=zzz")
        .cookie(&cookie_name, &cookie)
        .await;
    public_list.assert_ok().assert_json_path("scope", "response");
    assert!(
        public_list.header("cache-control").unwrap_or("").contains("no-store"),
        "public access list must be no-store"
    );
    public_list
        .assert_json_path("total", response_total)
        .assert_json_path("next_cursor", Value::Null);
    let public_json = public_list.json();
    assert_eq!(
        find_actor(&public_json, "Live External", "link")["access_state"],
        "link_required"
    );
    assert_eq!(actor_count(&public_json, "Live External", "link"), 1);
    assert_eq!(
        public_json["actors"].as_array().map(Vec::len),
        Some(response_total as usize)
    );
    assert!(!public_list.text().contains('@'));

    // Revoke the grant -> external disappears from response scope, page returns to link_required.
    let submission_uuid = Uuid::parse_str(&submission_id)?;
    laravel::db::query!(
        "UPDATE submission_discussion_tokens SET revoked_at = now() WHERE submission_id = {submission_uuid}"
    )
    .update()
    .await?;
    app.get("/api/v1/public/discussion-access/access")
        .cookie(&cookie_name, &cookie)
        .await
        .assert_unauthorized()
        .assert_json_path("code", "LINK_INVALID");
    let response_revoked = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    response_revoked.assert_ok();
    assert_eq!(actor_count(&response_revoked.json(), "Live External", "link"), 0);

    // Strict expiry boundary: a fresh grant expires exactly at now == expires_at.
    let fresh = issue_link(&app, &asset_id, &submission_id, "ext-live").await;
    fresh.assert_ok();
    let fresh_token = token_from_link(fresh.json()["link"].as_str().expect("fresh link"));
    let fresh_exchange = app
        .post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 212])
        .json(json!({ "token": fresh_token }))
        .await;
    fresh_exchange.assert_ok();
    let fresh_cookie_name = session_cookie_name(&fresh_exchange);
    let fresh_cookie = fresh_exchange.cookie(&fresh_cookie_name).expect("fresh cookie");
    app.travel_to(ts("2026-06-15T00:00:00Z"));
    let page_expired = app
        .get(format!("/api/v1/assets/{asset_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_expired.assert_ok();
    assert_eq!(
        find_actor(&page_expired.json(), "Live External", "link")["access_state"],
        "link_required"
    );
    let response_expired = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    response_expired.assert_ok();
    assert_eq!(actor_count(&response_expired.json(), "Live External", "link"), 0);
    let expired_exchange = app
        .post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 211])
        .json(json!({ "token": fresh_token }))
        .await;
    expired_exchange
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");
    app.get("/api/v1/public/discussion-access/access")
        .cookie(&fresh_cookie_name, &fresh_cookie)
        .await
        .assert_status(410)
        .assert_json_path("code", "LINK_EXPIRED");

    Ok(())
}

#[laravel::test]
async fn access_list_approval_gate_current_pinned_substitution_and_public_policy(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-01T00:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);
    create_role(
        workspace_id,
        "access_approver",
        "Access Approver",
        &["responses", "approve"],
    )
    .await?;
    let approver = create_member(
        workspace_id,
        "approver@example.test",
        "Ayu Approver",
        "access_approver",
        &[prodi],
    )
    .await?;
    let linked = linked_officer(
        "o-approver",
        approver.user.id,
        "approver@example.test",
        "Ayu Approver",
        true,
    );

    // Page 1: published without approval, then draft approval turned on (current=true, pinned=false).
    let (page_draft_only, slug_draft_only) =
        create_access_page(&app, "access-approval-draft-only", false, json!([linked.clone()])).await;
    app.put(format!("/api/v1/pages/{page_draft_only}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "approval": true }
        }))
        .await
        .assert_ok();
    let draft_only_receipt = submit_public_page(&app, &slug_draft_only, json!({ "f_name": "Draft Only" })).await;
    let draft_only_submission = draft_only_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();

    // Page 2: published with approval enabled (current=true, pinned=true).
    let (page_approved, slug_approved) =
        create_access_page(&app, "access-approval-approved", true, json!([linked.clone()])).await;
    let approved_receipt = submit_public_page(&app, &slug_approved, json!({ "f_name": "Approved" })).await;
    let approved_submission = approved_receipt["submission_id"]
        .as_str()
        .expect("submission id")
        .to_owned();

    // Page-level policy substitutes current approval for pinned approval.
    let page_draft_list = app
        .get(format!("/api/v1/assets/{page_draft_only}/access"))
        .token(DEMO_API_TOKEN)
        .await;
    page_draft_list
        .assert_ok()
        .assert_json_path("actors.0.display_name", "Ayu Approver")
        .assert_json_path("actors.0.source", "workspace")
        .assert_json_path("actors.0.capabilities.change_status", true)
        .assert_json_path("actors.1.source", "page")
        .assert_json_path("actors.1.capabilities.send_message", true)
        .assert_json_path("actors.1.capabilities.change_status", true);
    // Response-level policy requires both current and pinned approval -> false here.
    app.get(format!(
        "/api/v1/assets/{page_draft_only}/submissions/{draft_only_submission}/access"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("actors.0.capabilities.change_status", false)
    .assert_json_path("actors.1.capabilities.change_status", false);
    // Workspace-wide listing has no status gate (fixture 007).
    app.get(format!(
        "/api/v1/workspace/pages-responses/access?project_id={DEMO_PROJECT_PRODI_ID}&kind=internal"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("actors.0.capabilities.change_status", false)
    .assert_json_path("actors.1.capabilities.change_status", false);

    // Response with both approvals -> status granted on page, response and workspace stays false.
    let response_approved = app
        .get(format!(
            "/api/v1/assets/{page_approved}/submissions/{approved_submission}/access"
        ))
        .token(DEMO_API_TOKEN)
        .await;
    response_approved
        .assert_ok()
        .assert_json_path("actors.0.display_name", "Ayu Approver")
        .assert_json_path("actors.0.source", "workspace")
        .assert_json_path("actors.0.capabilities.change_status", true)
        .assert_json_path("actors.1.source", "page")
        .assert_json_path("actors.1.capabilities.send_message", true)
        .assert_json_path("actors.1.capabilities.change_status", true);

    // Public session policy now requires current + pinned approval for status changes.
    let issued_approved = issue_link(&app, &page_approved, &approved_submission, "o-approver").await;
    issued_approved.assert_ok();
    let token_approved = token_from_link(issued_approved.json()["link"].as_str().expect("link"));
    let exchanged_approved = app
        .post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 220])
        .json(json!({ "token": token_approved }))
        .await;
    exchanged_approved.assert_ok();
    let cookie_name_approved = session_cookie_name(&exchanged_approved);
    let cookie_approved = exchanged_approved.cookie(&cookie_name_approved).expect("cookie");
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name_approved, &cookie_approved)
        .await
        .assert_ok()
        .assert_json_path("capabilities.can_change_status", true);

    let issued_draft_only = issue_link(&app, &page_draft_only, &draft_only_submission, "o-approver").await;
    issued_draft_only.assert_ok();
    let token_draft_only = token_from_link(issued_draft_only.json()["link"].as_str().expect("link"));
    let exchanged_draft_only = app
        .post("/api/v1/public/discussion-access/exchange")
        .with_ip([203, 0, 113, 221])
        .json(json!({ "token": token_draft_only }))
        .await;
    exchanged_draft_only.assert_ok();
    let cookie_name_draft = session_cookie_name(&exchanged_draft_only);
    let cookie_draft = exchanged_draft_only.cookie(&cookie_name_draft).expect("cookie");
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name_draft, &cookie_draft)
        .await
        .assert_ok()
        .assert_json_path("capabilities.can_change_status", false);

    // Disabling the approval feature turns off the status capability for page + response scopes.
    set_feature_enabled(workspace_id, "approval", false).await?;
    app.get(format!("/api/v1/assets/{page_approved}/access"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("actors.0.capabilities.change_status", false)
        .assert_json_path("actors.1.capabilities.change_status", false);
    app.get(format!(
        "/api/v1/assets/{page_approved}/submissions/{approved_submission}/access"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("actors.0.capabilities.change_status", false);

    // Switching draft approval off disables page-level status while response remains gated.
    set_feature_enabled(workspace_id, "approval", true).await?;
    app.put(format!("/api/v1/pages/{page_approved}/draft"))
        .token(DEMO_API_TOKEN)
        .json(json!({
            "expected_revision": 1,
            "settings": { "approval": false }
        }))
        .await
        .assert_ok();
    app.get(format!("/api/v1/assets/{page_approved}/access"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("actors.0.capabilities.change_status", false)
        .assert_json_path("actors.1.capabilities.change_status", false);
    app.get(format!(
        "/api/v1/assets/{page_approved}/submissions/{approved_submission}/access"
    ))
    .token(DEMO_API_TOKEN)
    .await
    .assert_ok()
    .assert_json_path("actors.0.capabilities.change_status", false);
    app.get("/api/v1/public/discussion-access/context")
        .cookie(&cookie_name_approved, &cookie_approved)
        .await
        .assert_ok()
        .assert_json_path("capabilities.can_change_status", false);

    Ok(())
}
