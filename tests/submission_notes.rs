mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};
use support::{
    create_api_token, create_member, create_published_page, create_role, demo_id, principal, seed_demo,
    submit_public_page,
};

fn ts(raw: &str) -> Timestamp {
    raw.parse::<Timestamp>().expect("valid timestamp")
}

fn notes_page_body(slug: &str, title: &str) -> Value {
    json!({
        "project_id": DEMO_PROJECT_PRODI_ID,
        "title": title,
        "slug": slug,
        "initial_draft": {
            "fields": [
                { "id": "f_name", "type": "short", "label": "Nama", "required": true },
                { "id": "f_email", "type": "email", "label": "Email", "required": true }
            ],
            "settings": {
                "ticket": true,
                "unique_key": true,
                "unique_field_id": "f_email"
            }
        }
    })
}

async fn add_note_api(
    app: &Application,
    token: &str,
    asset_id: &str,
    submission_id: &str,
    body: Value,
) -> TestResponse {
    app.post(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}/notes"))
        .token(token)
        .json(body)
        .await
}

fn inertia_page_json(response: &TestResponse) -> Value {
    let text = response.text();
    let (_, rest) = text
        .split_once(r#"type="application/json">"#)
        .expect("inertia page JSON script");
    let (payload, _) = rest.split_once("</script>").expect("inertia script end");
    serde_json::from_str(payload).expect("valid inertia page payload")
}

#[laravel::test]
async fn note_api_enforces_auth_permissions_scope_and_validation(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-02T10:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);

    let (asset_a, slug_a) = create_published_page(&app, notes_page_body("notes-a", "Notes A")).await;
    let receipt_a = submit_public_page(
        &app,
        &slug_a,
        json!({ "f_name": "Budi", "f_email": "budi.notes@example.test" }),
    )
    .await;
    let submission_a = receipt_a["submission_id"].as_str().expect("submission id").to_owned();

    let (asset_b, slug_b) = create_published_page(&app, notes_page_body("notes-b", "Notes B")).await;
    let _ = asset_b;
    let receipt_b = submit_public_page(
        &app,
        &slug_b,
        json!({ "f_name": "Siti", "f_email": "siti.notes@example.test" }),
    )
    .await;
    let submission_b = receipt_b["submission_id"].as_str().expect("submission id").to_owned();

    // Missing authenticated principal -> 401 UNAUTHORIZED.
    app.post(format!("/api/v1/assets/{asset_a}/submissions/{submission_a}/notes"))
        .json(json!({ "note": "x" }))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    // Invalid UUIDs and unknown asset.
    add_note_api(
        &app,
        DEMO_API_TOKEN,
        "not-a-uuid",
        &submission_a,
        json!({ "note": "x" }),
    )
    .await
    .assert_bad_request()
    .assert_json_path("code", "INVALID_ID");
    add_note_api(&app, DEMO_API_TOKEN, &asset_a, "not-a-uuid", json!({ "note": "x" }))
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing_asset = Uuid::parse_str("00000000-0000-7000-8000-000000000999").expect("uuid");
    add_note_api(
        &app,
        DEMO_API_TOKEN,
        &missing_asset.to_string(),
        &submission_a,
        json!({ "note": "x" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    // Responses-only and approve-only members are denied even with project access.
    create_role(
        workspace_id,
        "notes_responses_only",
        "Notes Responses Only",
        &["responses"],
    )
    .await?;
    let responses_only = create_member(
        workspace_id,
        "notes.responses@example.test",
        "Notes Responses Only",
        "notes_responses_only",
        &[project_id],
    )
    .await?;
    create_api_token(responses_only.user.id, workspace_id, "notes-responses-token").await?;
    add_note_api(
        &app,
        "notes-responses-token",
        &asset_a,
        &submission_a,
        json!({ "note": "x" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    create_role(workspace_id, "notes_approve_only", "Notes Approve Only", &["approve"]).await?;
    let approve_only = create_member(
        workspace_id,
        "notes.approve@example.test",
        "Notes Approve Only",
        "notes_approve_only",
        &[project_id],
    )
    .await?;
    create_api_token(approve_only.user.id, workspace_id, "notes-approve-token").await?;
    add_note_api(
        &app,
        "notes-approve-token",
        &asset_a,
        &submission_a,
        json!({ "note": "x" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    // Responses + approve member outside the project -> 403 FORBIDDEN.
    create_role(
        workspace_id,
        "notes_manager",
        "Notes Manager",
        &["responses", "approve"],
    )
    .await?;
    let outside = create_member(
        workspace_id,
        "notes.outside@example.test",
        "Notes Outsider",
        "notes_manager",
        &[],
    )
    .await?;
    create_api_token(outside.user.id, workspace_id, "notes-outside-token").await?;
    add_note_api(
        &app,
        "notes-outside-token",
        &asset_a,
        &submission_a,
        json!({ "note": "x" }),
    )
    .await
    .assert_forbidden()
    .assert_json_path("code", "FORBIDDEN");

    let manager = create_member(
        workspace_id,
        "notes.manager@example.test",
        "Notes Manager",
        "notes_manager",
        &[project_id],
    )
    .await?;
    create_api_token(manager.user.id, workspace_id, "notes-manager-token").await?;

    // Submission belonging to a different asset -> 404 SUBMISSION_NOT_FOUND.
    add_note_api(
        &app,
        "notes-manager-token",
        &asset_a,
        &submission_b,
        json!({ "note": "x" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");
    let unknown_submission = Uuid::parse_str("00000000-0000-7000-8000-000000000998").expect("uuid");
    add_note_api(
        &app,
        "notes-manager-token",
        &asset_a,
        &unknown_submission.to_string(),
        json!({ "note": "x" }),
    )
    .await
    .assert_not_found()
    .assert_json_path("code", "NOT_FOUND");

    // Blank or missing note -> 400 ADD_NOTE_FAILED.
    for body in [json!({}), json!({ "note": "" }), json!({ "note": "   \t\n " })] {
        add_note_api(&app, "notes-manager-token", &asset_a, &submission_a, body)
            .await
            .assert_bad_request()
            .assert_json_path("code", "ADD_NOTE_FAILED");
    }

    // Malformed JSON -> 400 INVALID_BODY.
    app.post(format!("/api/v1/assets/{asset_a}/submissions/{submission_a}/notes"))
        .token("notes-manager-token")
        .header("content-type", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");

    // Successful note is trimmed and returns 201 {note: SubmissionNote}.
    let created = add_note_api(
        &app,
        "notes-manager-token",
        &asset_a,
        &submission_a,
        json!({ "note": "  Checked  " }),
    )
    .await;
    created
        .assert_created()
        .assert_json_path("note.note", "Checked")
        .assert_json_path("note.submission_id", submission_a.as_str())
        .assert_json_path("note.author_id", manager.user.id.to_string().as_str())
        .assert_json_path("note.author_name", "Notes Manager")
        .assert_json_path("note.audience", "internal");
    let created_payload = created.json();
    let note_id = created_payload["note"]["id"].as_str().expect("note id");
    assert!(Uuid::parse_str(note_id).is_ok(), "note id must be a UUID");
    assert!(
        created_payload["note"]["created_at"]
            .as_str()
            .is_some_and(|raw| !raw.is_empty()),
        "created_at must be present"
    );

    // A second note from the admin sorts after the first.
    app.travel_to(ts("2026-06-02T10:00:05Z"));
    add_note_api(
        &app,
        DEMO_API_TOKEN,
        &asset_a,
        &submission_a,
        json!({ "note": "Second note" }),
    )
    .await
    .assert_created()
    .assert_json_path("note.note", "Second note")
    .assert_json_path("note.author_id", DEMO_ADMIN_ID);

    let submission_a_uuid = Uuid::parse_str(&submission_a).expect("submission uuid");
    let stored: Vec<String> = db::query!(
        "SELECT note FROM submission_notes WHERE submission_id = {submission_a_uuid} ORDER BY created_at ASC, id ASC"
    )
    .select_as::<String>()
    .await?;
    assert_eq!(stored, vec!["Checked".to_owned(), "Second note".to_owned()]);

    // Detail endpoint returns notes oldest first only to approvers.
    let admin_detail = app
        .get(format!("/api/v1/assets/{asset_a}/submissions/{submission_a}"))
        .token(DEMO_API_TOKEN)
        .await;
    admin_detail.assert_ok();
    let admin_json = admin_detail.json();
    let notes = admin_json["notes"].as_array().expect("notes array");
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["note"], "Checked");
    assert_eq!(notes[0]["author_name"], "Notes Manager");
    assert_eq!(notes[1]["note"], "Second note");
    assert_eq!(notes[1]["author_id"], DEMO_ADMIN_ID);

    let reader_detail = app
        .get(format!("/api/v1/assets/{asset_a}/submissions/{submission_a}"))
        .token("notes-responses-token")
        .await;
    reader_detail.assert_ok();
    let reader_json = reader_detail.json();
    assert!(
        reader_json.get("notes").is_none(),
        "readers without approve must not receive notes"
    );
    assert!(!reader_detail.text().contains("Second note"));

    Ok(())
}

#[laravel::test]
async fn web_responses_notes_render_and_post(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-03T08:00:00Z"));
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = demo_id(DEMO_PROJECT_PRODI_ID);
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;

    let (asset_id, slug) = create_published_page(&app, notes_page_body("notes-web", "Notes Web")).await;
    let receipt = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Rina", "f_email": "rina.notes@example.test" }),
    )
    .await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let note_url = format!("/responses/{asset_id}/{submission_id}/notes");
    let responses_url = format!("/responses?page={asset_id}&submission={submission_id}");

    // Blank web note -> 422 validation error.
    app.post(&note_url)
        .acting_as(&admin)
        .json(json!({ "note": "   " }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "VALIDATION_ERROR")
        .assert_json_path("field_errors.note", "Catatan tidak boleh kosong.");

    // Valid web note redirects back to the responses page with a toast.
    let created = app
        .post(&note_url)
        .acting_as(&admin)
        .json(json!({ "note": "  Via web  " }))
        .await;
    created.assert_redirect_to(&responses_url);

    let page = app
        .get(&responses_url)
        .acting_as(&admin)
        .with_cookies_from(&created)
        .await;
    page.assert_ok().assert_inertia().component("Responses/Index");
    let page_json = inertia_page_json(&page);
    let notes = page_json["props"]["notes"].as_array().expect("notes props");
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["note"], "Via web");
    assert_eq!(notes[0]["submission_id"], submission_id.as_str());
    assert_eq!(notes[0]["author_name"], "Admin Nuralink");
    assert_eq!(page_json["flash"]["toast"], "Catatan ditambahkan.");

    // A responses-only member sees notes: null and cannot post a note.
    create_role(workspace_id, "notes_web_reader", "Notes Web Reader", &["responses"]).await?;
    let reader = create_member(
        workspace_id,
        "notes.web.reader@example.test",
        "Notes Web Reader",
        "notes_web_reader",
        &[project_id],
    )
    .await?;
    let reader_page = app.get(&responses_url).acting_as(&reader).await;
    reader_page.assert_ok();
    let reader_json = inertia_page_json(&reader_page);
    assert_eq!(reader_json["props"]["abilities"]["decide"], false);
    assert!(reader_json["props"]["notes"].is_null());
    assert!(!reader_page.text().contains("Via web"));

    app.post(&note_url)
        .acting_as(&reader)
        .json(json!({ "note": "Not allowed" }))
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn anonymize_purges_applicant_notes_and_retains_staff_notes(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    app.travel_to(ts("2026-06-04T09:00:00Z"));
    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    let admin_id = demo_id(DEMO_ADMIN_ID);

    let (asset_id, slug) = create_published_page(&app, notes_page_body("notes-privacy", "Notes Privacy")).await;
    let receipt = submit_public_page(
        &app,
        &slug,
        json!({ "f_name": "Tono", "f_email": "tono.notes@example.test" }),
    )
    .await;
    let submission_id = receipt["submission_id"].as_str().expect("submission id").to_owned();
    let submission_uuid = Uuid::parse_str(&submission_id).expect("submission uuid");

    add_note_api(
        &app,
        DEMO_API_TOKEN,
        &asset_id,
        &submission_id,
        json!({ "note": "Keep internal" }),
    )
    .await
    .assert_created();

    let workspace_uuid = demo_id(DEMO_WORKSPACE_ID);
    let asset_uuid = Uuid::parse_str(&asset_id).expect("asset uuid");
    let created_at = ts("2026-06-04T09:00:00Z");

    // Applicant-authored, authorless and respondent-reply notes are purged on anonymization.
    let applicant_note = laravel::str::uuid7();
    db::query!(
        "INSERT INTO submission_notes
         (id, workspace_id, asset_id, submission_id, author_id, audience, note, created_at)
         VALUES ({applicant_note}, {workspace_uuid}, {asset_uuid}, {submission_uuid}, {admin_id},
                 'applicant', 'Applicant shared phone', {created_at})"
    )
    .insert()
    .await?;
    let authorless_note = laravel::str::uuid7();
    db::query!(
        "INSERT INTO submission_notes
         (id, workspace_id, asset_id, submission_id, author_id, audience, note, created_at)
         VALUES ({authorless_note}, {workspace_uuid}, {asset_uuid}, {submission_uuid}, NULL,
                 'internal', 'Authorless legacy note', {created_at})"
    )
    .insert()
    .await?;
    let reply_note = laravel::str::uuid7();
    db::query!(
        "INSERT INTO submission_notes
         (id, workspace_id, asset_id, submission_id, author_id, audience, note, created_at)
         VALUES ({reply_note}, {workspace_uuid}, {asset_uuid}, {submission_uuid}, {admin_id},
                 'internal', '[Balasan Klarifikasi Responden] Nomor saya 0812', {created_at})"
    )
    .insert()
    .await?;

    app.post(format!(
        "/api/v1/assets/{asset_id}/submissions/{submission_id}/anonymize"
    ))
    .token(DEMO_API_TOKEN)
    .json(json!({}))
    .await
    .assert_ok()
    .assert_json_path("success", true);

    let detail = app
        .get(format!("/api/v1/assets/{asset_id}/submissions/{submission_id}"))
        .token(DEMO_API_TOKEN)
        .await;
    detail.assert_ok();
    let payload = detail.json();
    let notes = payload["notes"].as_array().expect("notes array");
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0]["note"], "Keep internal");
    assert!(!detail.text().contains("Applicant shared phone"));
    assert!(!detail.text().contains("Authorless legacy note"));
    assert!(!detail.text().contains("0812"));

    let remaining: i64 =
        db::query!("SELECT COUNT(*) AS total FROM submission_notes WHERE submission_id = {submission_uuid}")
            .select_one_as::<i64>()
            .await?
            .unwrap_or(0);
    assert_eq!(remaining, 1);

    // Sanity: the seeded admin note is visible to the admin session principal too.
    let page = app
        .get(format!("/responses?page={asset_id}&submission={submission_id}"))
        .acting_as(&admin)
        .await;
    page.assert_ok();
    let page_json = inertia_page_json(&page);
    assert_eq!(page_json["props"]["notes"].as_array().map(Vec::len), Some(1));

    Ok(())
}
