mod support;

use app::seeders::{DEMO_API_TOKEN, DEMO_PROJECT_PRODI_ID, DEMO_WORKSPACE_ID};
use app::services::shortlinks::{
    categorize_referrer, hash_ip, normalize_background_color, normalize_hex_color, parse_user_agent, render_qr_png,
    render_qr_svg, render_qr_svg_with_title, resolve_public_url, resolve_public_url_for_path,
    resolve_public_url_with_base,
};
use app::support::AppError;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use sha2::{Digest, Sha256};
use support::{create_api_token, create_member, create_role, create_workspace, demo_id, seed_demo};

fn parse_uuid(raw: &str) -> Uuid {
    Uuid::parse_str(raw).expect("valid uuid")
}

async fn create_asset(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let response = app.post("/api/v1/assets").token(token).json(body).await;
    response.assert_created();
    response.json()
}

fn detail_id(detail: &serde_json::Value) -> String {
    detail["asset"]["id"].as_str().expect("asset id").to_owned()
}

async fn create_published(app: &Application, token: &str, body: serde_json::Value) -> serde_json::Value {
    let created = create_asset(app, token, body).await;
    let asset_id = detail_id(&created);
    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(token)
        .await
        .assert_ok();
    created
}

async fn asset_clicks(asset_id: &str) -> Option<i64> {
    let asset_id = parse_uuid(asset_id);
    db::query!("SELECT clicks FROM assets WHERE id = {asset_id}")
        .scalar::<i64>()
        .await
        .expect("clicks query")
}

#[allow(clippy::too_many_arguments)]
async fn insert_event(
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    event_type: &str,
    target_url: &str,
    channel: &str,
    device: &str,
    referrer: &str,
    ip_hash: &str,
    source: &str,
    offset_seconds: i32,
) -> laravel::Result<()> {
    let id = laravel::str::uuid7();
    let block_id = "";
    let browser = "Unknown";
    let os = "Unknown";
    db::query!(
        "INSERT INTO traffic_events
         (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser, os,
          referrer, ip_hash, source, created_at)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {event_type}, {target_url}, {block_id}, {channel},
                 {device}, {browser}, {os}, {referrer}, {ip_hash}, {source},
                 now() - CAST({offset_seconds} AS integer) * interval '1 second')"
    )
    .insert()
    .await?;
    Ok(())
}

#[derive(db::FromRow)]
struct TrafficRow {
    event_type: String,
    target_url: String,
    channel: String,
    device: String,
    browser: String,
    os: String,
    referrer: String,
    ip_hash: String,
    source: String,
}

fn png_dimensions_from_lossy_text(text: &str) -> (u32, u32) {
    let mut chars = text.chars();
    assert_eq!(chars.next(), Some('\u{FFFD}'));
    let mut bytes = vec![0x89_u8];
    for character in chars.take(23) {
        bytes.push(character as u8);
    }
    assert!(bytes.len() >= 24);
    assert_eq!(&bytes[1..4], b"PNG");
    let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
    (width, height)
}

#[laravel::test]
fn traffic_referrer_categorization_respects_domain_boundaries() {
    assert_eq!(categorize_referrer("https://notgoogle.com/path"), "notgoogle.com");
    assert_eq!(categorize_referrer(""), "direct");
    assert_eq!(categorize_referrer("   "), "direct");
    assert_eq!(categorize_referrer("not a url"), "direct");
    assert_eq!(categorize_referrer("https://www.google.com/search?q=1"), "google");
    assert_eq!(categorize_referrer("https://google.co.id/"), "google");
    assert_eq!(categorize_referrer("https://maps.google.de/"), "google");
    assert_eq!(categorize_referrer("https://evilgoogle.com/"), "evilgoogle.com");
    assert_eq!(
        categorize_referrer("https://notgoogle.com.evil.test/"),
        "notgoogle.com.evil.test"
    );
    assert_eq!(categorize_referrer("https://t.co/abc"), "twitter");
    assert_eq!(categorize_referrer("https://x.com/path"), "twitter");
    assert_eq!(categorize_referrer("https://m.facebook.com/"), "facebook");
    assert_eq!(categorize_referrer("https://www.youtube.com/watch?v=1"), "youtube");
    assert_eq!(categorize_referrer("https://youtu.be/abc"), "youtube");
    assert_eq!(categorize_referrer("https://www.instagram.com/p/1"), "instagram");
    assert_eq!(categorize_referrer("https://www.linkedin.com/in/a"), "linkedin");
    assert_eq!(categorize_referrer("https://www.tiktok.com/@a"), "tiktok");
    assert_eq!(categorize_referrer("https://web.whatsapp.com/"), "whatsapp");
    assert_eq!(categorize_referrer("http://localhost:8000/x"), "internal");
    assert_eq!(categorize_referrer("http://127.0.0.1/x"), "internal");
    assert_eq!(categorize_referrer("http://[::1]:3000/x"), "internal");
    assert_eq!(categorize_referrer("https://LOCALHOST./x"), "internal");
    assert_eq!(categorize_referrer("https://Example.COM./x"), "example.com");
}

#[laravel::test]
fn traffic_user_agent_parser_follows_device_browser_and_os_order() {
    assert_eq!(
        parse_user_agent(""),
        ("Desktop".to_owned(), "Unknown".to_owned(), "Unknown".to_owned())
    );
    assert_eq!(
        parse_user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36"
        ),
        ("Desktop".to_owned(), "Chrome".to_owned(), "Windows".to_owned())
    );
    assert_eq!(
        parse_user_agent(
            "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36 Edg/120.0.0.0"
        ),
        ("Desktop".to_owned(), "Edge".to_owned(), "Windows".to_owned())
    );
    assert_eq!(
        parse_user_agent(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Version/17.0 Mobile/15E148 Safari/604.1"
        ),
        ("Mobile".to_owned(), "Safari".to_owned(), "iOS".to_owned())
    );
    assert_eq!(
        parse_user_agent(
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 Chrome/120.0.0.0 Mobile Safari/537.36"
        ),
        ("Mobile".to_owned(), "Chrome".to_owned(), "Android".to_owned())
    );
    assert_eq!(
        parse_user_agent("Mozilla/5.0 (Linux; Android 13; SM-X700) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36"),
        ("Tablet".to_owned(), "Chrome".to_owned(), "Android".to_owned())
    );
    assert_eq!(
        parse_user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Gecko/20100101 Firefox/121.0"),
        ("Desktop".to_owned(), "Firefox".to_owned(), "macOS".to_owned())
    );
    assert_eq!(
        parse_user_agent("curl/8.4.0"),
        ("Desktop".to_owned(), "API Client".to_owned(), "Other".to_owned())
    );
    assert_eq!(
        parse_user_agent("Mozilla/5.0 (Windows NT 10.0) PowerShell/7.4"),
        ("Desktop".to_owned(), "API Client".to_owned(), "Windows".to_owned())
    );
    assert_eq!(
        parse_user_agent("SomeBot/1.0"),
        ("Desktop".to_owned(), "Other".to_owned(), "Other".to_owned())
    );
}

#[laravel::test]
fn traffic_hash_ip_uses_first_16_hex_of_sha256_with_salt() {
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let salt = std::env::var("TRAFFIC_HASH_SALT")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "nuralink".to_owned());
    let expected_full = hex::encode(Sha256::digest(format!("{workspace_id}:{salt}:203.0.113.5").as_bytes()));
    let expected = &expected_full[..16];

    let hashed = hash_ip(workspace_id, " 203.0.113.5 ");
    assert_eq!(hashed, expected);
    assert_eq!(hashed.len(), 16);
    assert!(hashed.chars().all(|character| character.is_ascii_hexdigit()));
    assert_eq!(hash_ip(workspace_id, ""), "");
    assert_eq!(hash_ip(workspace_id, "   "), "");

    let other_workspace = laravel::str::uuid7();
    assert_ne!(hash_ip(other_workspace, "203.0.113.5"), hashed);
}

#[laravel::test]
fn qr_pure_helpers_normalize_colors_and_resolve_public_urls() {
    assert_eq!(normalize_hex_color("bogus", "#ffffff"), "#ffffff");
    assert_eq!(normalize_hex_color("#ABC", "#000000"), "#aabbcc");
    assert_eq!(normalize_hex_color("10B981", "#ffffff"), "#10b981");
    assert_eq!(normalize_hex_color("bogus", "also-bogus"), "#10b981");
    assert_eq!(normalize_background_color("transparent", "#ffffff"), None);
    assert_eq!(normalize_background_color(" transparent ", "#ffffff"), None);
    assert_eq!(
        normalize_background_color("bogus", "#ffffff"),
        Some("#ffffff".to_owned())
    );

    assert_eq!(
        resolve_public_url_for_path(
            Some("http://localhost:9000/base/?x=1"),
            "127.0.0.1:9000",
            false,
            "/m/test"
        ),
        "http://127.0.0.1:9000/base/m/test"
    );
    assert_eq!(
        resolve_public_url_with_base("http://localhost:9000/base/?x=1", "127.0.0.1:9000", false, "test"),
        "http://127.0.0.1:9000/base/s/test"
    );
    assert_eq!(
        resolve_public_url(Some("https://example.invalid/app/"), "ignored.example", false, "sample"),
        "https://example.invalid/app/s/sample"
    );
    assert_eq!(
        resolve_public_url(None, "example.test", true, "sample"),
        "https://example.test/s/sample"
    );
    assert_eq!(
        resolve_public_url(None, "", false, "sample"),
        "http://localhost/s/sample"
    );
    assert_eq!(
        resolve_public_url_for_path(Some("ftp://invalid"), "example.test", false, "/s/x"),
        "http://example.test/s/x"
    );
    assert_eq!(
        resolve_public_url_with_base("http://localhost:9000/base/", "127.0.0.1:8000", false, "test"),
        "http://localhost:9000/base/s/test"
    );
}

#[laravel::test]
fn qr_pure_helpers_render_svg_and_png_with_bounds_and_escaping() {
    let svg = render_qr_svg("https://example.test/s/demo", 512, "#10b981", "#ffffff").expect("svg");
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
    assert!(svg.contains("<rect"));
    assert!(svg.contains("fill=\"#10b981\""));

    let escaped = render_qr_svg_with_title(
        "https://example.test",
        "<script>alert(1)</script>",
        "bogus",
        "transparent",
    )
    .expect("svg");
    assert!(escaped.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(!escaped.contains("<script>alert(1)</script>"));
    assert!(!escaped.contains("<rect"));
    assert!(escaped.contains("fill=\"#10b981\""));

    assert!(matches!(
        render_qr_svg("", 512, "#10b981", "#ffffff"),
        Err(AppError::QrError)
    ));
    assert!(matches!(
        render_qr_png("", 512, "#10b981", "#ffffff"),
        Err(AppError::QrError)
    ));

    let png = render_qr_png("https://example.invalid/s/test", 2049, "#10b981", "#ffffff").expect("png");
    assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
    assert_eq!(&png[12..16], b"IHDR");
    let width = u32::from_be_bytes(png[16..20].try_into().expect("width bytes"));
    let height = u32::from_be_bytes(png[20..24].try_into().expect("height bytes"));
    assert_eq!((width, height), (2048, 2048));

    let default_size = render_qr_png("https://example.invalid/s/test", 0, "#10b981", "#ffffff").expect("png");
    let width = u32::from_be_bytes(default_size[16..20].try_into().expect("width bytes"));
    assert_eq!(width, 512);
}

#[laravel::test]
async fn analytics_requires_auth_and_rejects_invalid_missing_and_forbidden_assets(
    app: Application,
) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let prodi = demo_id(DEMO_PROJECT_PRODI_ID);

    let asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Analytics Asset",
            "slug": "analytics-asset",
            "initial_draft": { "link": { "target": "https://example.test/analytics" } }
        }),
    )
    .await;
    let asset_id = detail_id(&asset);

    app.get(format!("/api/v1/assets/{asset_id}/analytics"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");

    app.get("/api/v1/assets/not-a-uuid/analytics")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");

    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing}/analytics"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_workspace = create_workspace("Other Analytics", "other-analytics").await?;
    let other_admin = create_member(
        other_workspace,
        "other.analytics@nuralink.test",
        "Other Analytics",
        "admin",
        &[],
    )
    .await?;
    create_api_token(other_admin.user.id, other_workspace, "other-analytics-token").await?;
    let other_asset = create_asset(
        &app,
        "other-analytics-token",
        json!({
            "type": "link",
            "title": "Other Analytics Asset",
            "slug": "other-analytics-asset",
            "initial_draft": { "link": { "target": "https://example.test/other-analytics" } }
        }),
    )
    .await;
    let other_asset_id = detail_id(&other_asset);
    app.get(format!("/api/v1/assets/{other_asset_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    create_role(workspace_id, "analytics_only", "Analytics Only", &["responses"]).await?;
    let no_project = create_member(
        workspace_id,
        "analytics.none@nuralink.test",
        "Analytics None",
        "analytics_only",
        &[],
    )
    .await?;
    let with_project = create_member(
        workspace_id,
        "analytics.prodi@nuralink.test",
        "Analytics Prodi",
        "analytics_only",
        &[prodi],
    )
    .await?;
    create_api_token(no_project.user.id, workspace_id, "analytics-none-token").await?;
    create_api_token(with_project.user.id, workspace_id, "analytics-prodi-token").await?;

    app.get(format!("/api/v1/assets/{asset_id}/analytics"))
        .token("analytics-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{asset_id}/analytics"))
        .token("analytics-prodi-token")
        .await
        .assert_ok();

    let no_project_asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "type": "link",
            "title": "No Project Analytics",
            "slug": "no-project-analytics",
            "initial_draft": { "link": { "target": "https://example.test/no-project" } }
        }),
    )
    .await;
    let no_project_asset_id = detail_id(&no_project_asset);
    app.get(format!("/api/v1/assets/{no_project_asset_id}/analytics"))
        .token("analytics-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");
    app.get(format!("/api/v1/assets/{no_project_asset_id}/analytics"))
        .token("analytics-prodi-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    Ok(())
}

#[laravel::test]
async fn analytics_returns_empty_shape_and_full_timeline_window(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Empty Analytics",
            "slug": "empty-analytics",
            "initial_draft": { "link": { "target": "https://example.test/empty-analytics" } }
        }),
    )
    .await;
    let asset_id = detail_id(&asset);

    let today = laravel::now().date();
    let today_text = today.format("%Y-%m-%d");
    let start_text = today.minus(365.days()).format("%Y-%m-%d");

    app.get(format!("/api/v1/assets/{asset_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("asset_id", asset_id.as_str())
        .assert_json_path("timeline_window_days", 366)
        .assert_json_path("summary.total_views", 0)
        .assert_json_path("summary.total_clicks", 0)
        .assert_json_path("summary.total_redirects", 0)
        .assert_json_path("summary.ctr", 0.0)
        .assert_json_path("summary.unique_visitors", 0)
        .assert_json_count_at("devices", 0)
        .assert_json_count_at("channels", 0)
        .assert_json_count_at("timeline", 366)
        .assert_json_path("timeline.0.date", start_text.as_str())
        .assert_json_path("timeline.365.date", today_text.as_str())
        .assert_json_count_at("recent_events", 0);

    Ok(())
}

#[laravel::test]
async fn analytics_computes_ctr_breakdowns_and_unique_visitors(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = Some(demo_id(DEMO_PROJECT_PRODI_ID));

    let asset_a = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Analytics A",
            "slug": "analytics-a",
            "initial_draft": { "link": { "target": "https://example.test/a" } }
        }),
    )
    .await;
    let asset_a_id = detail_id(&asset_a);
    let asset_a_uuid = parse_uuid(&asset_a_id);

    insert_event(
        workspace_id,
        project_id,
        asset_a_uuid,
        "view",
        "https://example.test/a",
        "google",
        "Mobile",
        "https://www.google.com/",
        "aaaaaaaaaaaaaaaa",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_a_uuid,
        "view",
        "https://example.test/a",
        "google",
        "Desktop",
        "",
        "bbbbbbbbbbbbbbbb",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_a_uuid,
        "click",
        "https://example.test/a",
        "direct",
        "Mobile",
        "",
        "aaaaaaaaaaaaaaaa",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_a_uuid,
        "redirect",
        "https://example.test/a",
        "direct",
        "Desktop",
        "",
        "cccccccccccccccc",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_a_uuid,
        "redirect",
        "",
        "",
        "",
        "",
        "",
        "real",
        0,
    )
    .await?;

    let response = app
        .get(format!("/api/v1/assets/{asset_a_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await;
    response
        .assert_ok()
        .assert_json_path("summary.total_views", 2)
        .assert_json_path("summary.total_clicks", 1)
        .assert_json_path("summary.total_redirects", 2)
        .assert_json_path_where("summary.ctr", |ctr: f64| (ctr - 150.0).abs() < 0.0001)
        .assert_json_path("summary.unique_visitors", 3)
        .assert_json_count_at("devices", 2)
        .assert_json_path("devices.0.label", "Desktop")
        .assert_json_path("devices.0.count", 3)
        .assert_json_path_where("devices.0.percentage", |value: f64| (value - 60.0).abs() < 0.0001)
        .assert_json_path("devices.1.label", "Mobile")
        .assert_json_path("devices.1.count", 2)
        .assert_json_path_where("devices.1.percentage", |value: f64| (value - 40.0).abs() < 0.0001)
        .assert_json_count_at("channels", 2)
        .assert_json_path("channels.0.label", "direct")
        .assert_json_path("channels.0.count", 3)
        .assert_json_path_where("channels.0.percentage", |value: f64| (value - 60.0).abs() < 0.0001)
        .assert_json_path("channels.1.label", "google")
        .assert_json_path("channels.1.count", 2)
        .assert_json_path_where("channels.1.percentage", |value: f64| (value - 40.0).abs() < 0.0001)
        .assert_json_count_at("recent_events", 5);

    let asset_b = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Analytics B",
            "slug": "analytics-b",
            "initial_draft": { "link": { "target": "https://example.test/b" } }
        }),
    )
    .await;
    let asset_b_id = detail_id(&asset_b);
    let asset_b_uuid = parse_uuid(&asset_b_id);
    insert_event(
        workspace_id,
        project_id,
        asset_b_uuid,
        "click",
        "https://example.test/b",
        "direct",
        "Desktop",
        "",
        "dddddddddddddddd",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_b_uuid,
        "redirect",
        "https://example.test/b",
        "direct",
        "Desktop",
        "",
        "dddddddddddddddd",
        "real",
        0,
    )
    .await?;
    insert_event(
        workspace_id,
        project_id,
        asset_b_uuid,
        "redirect",
        "https://example.test/b",
        "direct",
        "Mobile",
        "",
        "",
        "real",
        0,
    )
    .await?;
    app.get(format!("/api/v1/assets/{asset_b_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("summary.total_views", 0)
        .assert_json_path("summary.total_clicks", 1)
        .assert_json_path("summary.total_redirects", 2)
        .assert_json_path("summary.ctr", 0.0)
        .assert_json_path("summary.unique_visitors", 1);

    Ok(())
}

#[laravel::test]
async fn analytics_limits_recent_events_to_50_newest_first(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let project_id = Some(demo_id(DEMO_PROJECT_PRODI_ID));
    let asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Recent Events",
            "slug": "recent-events",
            "initial_draft": { "link": { "target": "https://example.test/recent" } }
        }),
    )
    .await;
    let asset_id = detail_id(&asset);
    let asset_uuid = parse_uuid(&asset_id);

    for index in 0..51 {
        let target = format!("event-{index}");
        insert_event(
            workspace_id,
            project_id,
            asset_uuid,
            "view",
            &target,
            "direct",
            "Desktop",
            "",
            "eeeeeeeeeeeeeeee",
            "real",
            index,
        )
        .await?;
    }

    app.get(format!("/api/v1/assets/{asset_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_json_path("summary.total_views", 51)
        .assert_json_count_at("recent_events", 50)
        .assert_json_path("recent_events.0.target_url", "event-0")
        .assert_json_path("recent_events.0.event_type", "view")
        .assert_json_path("recent_events.49.target_url", "event-49");

    Ok(())
}

#[laravel::test]
async fn public_views_and_redirects_are_recorded_with_hashes_and_analytics(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);
    let created = create_published(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "Tracked Link",
            "slug": "tracked-link",
            "initial_draft": { "link": { "target": "https://example.test/track" } }
        }),
    )
    .await;
    let asset_id = detail_id(&created);
    let asset_uuid = parse_uuid(&asset_id);

    let chrome_ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/120.0.0.0 Safari/537.36";
    app.get("/api/v1/public/links/tracked-link")
        .with_ip([203, 0, 113, 31])
        .header("user-agent", chrome_ua)
        .header("referer", "https://www.google.com/search")
        .await
        .assert_ok();

    let rows: Vec<TrafficRow> = db::query!(
        "SELECT event_type, target_url, channel, device, browser, os, referrer, ip_hash, source
         FROM traffic_events WHERE asset_id = {asset_uuid}"
    )
    .select_as::<TrafficRow>()
    .await?;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.event_type, "view");
    assert_eq!(row.target_url, "https://example.test/track");
    assert_eq!(row.channel, "google");
    assert_eq!(row.device, "Desktop");
    assert_eq!(row.browser, "Chrome");
    assert_eq!(row.os, "Windows");
    assert_eq!(row.referrer, "https://www.google.com/search");
    assert_eq!(row.source, "real");
    let expected_hash = hash_ip(workspace_id, "203.0.113.31");
    assert_eq!(row.ip_hash, expected_hash);

    app.get("/api/v1/public/links/tracked-link")
        .with_ip([203, 0, 113, 31])
        .await
        .assert_ok();
    app.get("/api/v1/public/links/tracked-link")
        .with_ip([203, 0, 113, 32])
        .await
        .assert_ok();

    app.post("/api/v1/public/links/tracked-link/resolve")
        .with_ip([203, 0, 113, 32])
        .header("user-agent", "curl/8.4.0")
        .header("referer", "https://t.co/abc")
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json(json!({ "target_url": "https://example.test/track", "fallback": false }));
    assert_eq!(asset_clicks(&asset_id).await, Some(1));

    let redirect_rows: Vec<TrafficRow> = db::query!(
        "SELECT event_type, target_url, channel, device, browser, os, referrer, ip_hash, source
         FROM traffic_events WHERE asset_id = {asset_uuid} AND event_type = 'redirect'"
    )
    .select_as::<TrafficRow>()
    .await?;
    assert_eq!(redirect_rows.len(), 1);
    let redirect = &redirect_rows[0];
    assert_eq!(redirect.target_url, "https://example.test/track");
    assert_eq!(redirect.channel, "twitter");
    assert_eq!(redirect.device, "Desktop");
    assert_eq!(redirect.browser, "API Client");
    assert_eq!(redirect.os, "Other");
    assert_eq!(redirect.referrer, "https://t.co/abc");
    assert_eq!(redirect.source, "real");
    assert_eq!(redirect.ip_hash, hash_ip(workspace_id, "203.0.113.32"));

    let analytics = app
        .get(format!("/api/v1/assets/{asset_id}/analytics"))
        .token(DEMO_API_TOKEN)
        .await;
    analytics
        .assert_ok()
        .assert_json_path("summary.total_views", 3)
        .assert_json_path("summary.total_clicks", 0)
        .assert_json_path("summary.total_redirects", 1)
        .assert_json_path_where("summary.ctr", |ctr: f64| (ctr - (100.0 / 3.0)).abs() < 0.001)
        .assert_json_path("summary.unique_visitors", 2)
        .assert_json_path("devices.0.label", "Desktop")
        .assert_json_path("devices.0.count", 4)
        .assert_json_path("channels.0.label", "direct")
        .assert_json_path("channels.0.count", 2)
        .assert_json_path("channels.1.label", "google")
        .assert_json_path("channels.1.count", 1)
        .assert_json_path("channels.2.label", "twitter")
        .assert_json_path("channels.2.count", 1)
        .assert_json_count_at("recent_events", 4);

    app.post(format!("/api/v1/assets/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/links/tracked-link")
        .await
        .assert_ok()
        .assert_json_path("available", false);
    let view_count: Option<i64> = db::query!(
        "SELECT count(*) AS count FROM traffic_events
         WHERE asset_id = {asset_uuid} AND event_type = 'view'"
    )
    .scalar::<i64>()
    .await?;
    assert_eq!(view_count, Some(3));

    Ok(())
}

#[laravel::test]
async fn asset_qr_requires_auth_validates_ids_and_enforces_access(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;
    let workspace_id = demo_id(DEMO_WORKSPACE_ID);

    let asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "QR Draft",
            "slug": "qr-draft",
            "initial_draft": { "link": { "target": "https://example.test/qr" } }
        }),
    )
    .await;
    let asset_id = detail_id(&asset);

    app.get(format!("/api/v1/assets/{asset_id}/qr"))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "UNAUTHORIZED");
    app.get("/api/v1/assets/not-a-uuid/qr")
        .token(DEMO_API_TOKEN)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_ID");
    let missing = laravel::str::uuid7();
    app.get(format!("/api/v1/assets/{missing}/qr"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    let other_workspace = create_workspace("Other QR", "other-qr").await?;
    let other_admin = create_member(other_workspace, "other.qr@nuralink.test", "Other QR", "admin", &[]).await?;
    create_api_token(other_admin.user.id, other_workspace, "other-qr-token").await?;
    let other_asset = create_asset(
        &app,
        "other-qr-token",
        json!({
            "type": "link",
            "title": "Other QR Asset",
            "slug": "other-qr-asset",
            "initial_draft": { "link": { "target": "https://example.test/other-qr" } }
        }),
    )
    .await;
    let other_asset_id = detail_id(&other_asset);
    app.get(format!("/api/v1/assets/{other_asset_id}/qr"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{asset_id}/qr"))
        .token("other-qr-token")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    create_role(workspace_id, "qr_no_project", "QR No Project", &[]).await?;
    let no_access = create_member(workspace_id, "qr.none@nuralink.test", "QR None", "qr_no_project", &[]).await?;
    create_api_token(no_access.user.id, workspace_id, "qr-none-token").await?;
    app.get(format!("/api/v1/assets/{asset_id}/qr"))
        .token("qr-none-token")
        .await
        .assert_forbidden()
        .assert_json_path("code", "FORBIDDEN");

    let response = app
        .get(format!("/api/v1/assets/{asset_id}/qr"))
        .token(DEMO_API_TOKEN)
        .await;
    response
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("content-disposition", "inline; filename=\"tautan-qr-draft.svg\"");
    let svg = response.text();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
    assert!(svg.contains("QR Draft"));

    Ok(())
}

#[laravel::test]
async fn asset_and_public_qr_render_png_options_colors_and_publication_rules(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    let asset = create_asset(
        &app,
        DEMO_API_TOKEN,
        json!({
            "project_id": DEMO_PROJECT_PRODI_ID,
            "type": "link",
            "title": "QR <script>",
            "slug": "qr-options",
            "initial_draft": { "link": { "target": "https://example.test/qr-options" } }
        }),
    )
    .await;
    let asset_id = detail_id(&asset);

    let default_svg = app
        .get(format!("/api/v1/assets/{asset_id}/qr"))
        .token(DEMO_API_TOKEN)
        .await;
    default_svg
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff");
    let svg = default_svg.text();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
    assert!(svg.contains("fill=\"#10b981\""));
    assert!(svg.contains("QR &lt;script&gt;"));
    assert!(!svg.contains("QR <script>"));

    let colored = app
        .get(format!("/api/v1/assets/{asset_id}/qr?fg=bogus&bg=transparent"))
        .token(DEMO_API_TOKEN)
        .await;
    colored.assert_ok().assert_header("content-type", "image/svg+xml");
    let colored_svg = colored.text();
    assert!(colored_svg.contains("fill=\"#10b981\""));
    assert!(!colored_svg.contains("<rect"));

    let png = app
        .get(format!("/api/v1/assets/{asset_id}/qr?format=png&size=2049"))
        .token(DEMO_API_TOKEN)
        .await;
    png.assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("content-disposition", "inline; filename=\"tautan-qr-options.png\"");
    let png_text = png.text();
    assert_eq!(png_dimensions_from_lossy_text(&png_text), (2048, 2048));

    app.get("/api/v1/public/qr/qr-options")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get("/api/v1/public/qr/missing-public-qr")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");

    app.post(format!("/api/v1/assets/{asset_id}/publish"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();

    let public_svg = app.get("/api/v1/public/qr/qr-options").await;
    public_svg
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("content-disposition", "inline; filename=\"tautan-qr-options.svg\"");
    let svg = public_svg.text();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
    assert!(svg.contains("QR &lt;script&gt;"));
    assert!(!svg.contains("QR <script>"));

    app.get("/api/v1/public/qr/qr-options?format=png")
        .await
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff");

    app.post(format!("/api/v1/assets/{asset_id}/deactivate"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok();
    app.get("/api/v1/public/qr/qr-options")
        .await
        .assert_not_found()
        .assert_json_path("code", "NOT_FOUND");
    app.get(format!("/api/v1/assets/{asset_id}/qr"))
        .token(DEMO_API_TOKEN)
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml");

    Ok(())
}
