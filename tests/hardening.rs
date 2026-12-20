mod support;

use app::seeders::{DEMO_ADMIN_ID, DEMO_WORKSPACE_ID};
use laravel::http::Method;
use laravel::testing::{TestResponse, prelude::*};
use support::{principal, seed_demo};

fn assert_security_headers(label: &str, response: &TestResponse) {
    assert_eq!(
        response.header("x-frame-options"),
        Some("SAMEORIGIN"),
        "{label}: missing or unexpected x-frame-options"
    );
    assert_eq!(
        response.header("x-content-type-options"),
        Some("nosniff"),
        "{label}: missing or unexpected x-content-type-options"
    );
    assert_eq!(
        response.header("referrer-policy"),
        Some("strict-origin-when-cross-origin"),
        "{label}: missing or unexpected referrer-policy"
    );
    let permissions_policy = response
        .header("permissions-policy")
        .unwrap_or_else(|| panic!("{label}: permissions-policy header should be present"));
    assert!(
        permissions_policy.contains("geolocation=()"),
        "{label}: permissions-policy should contain geolocation=(), got: {permissions_policy}"
    );
    assert!(
        permissions_policy.contains("microphone=()"),
        "{label}: permissions-policy should contain microphone=(), got: {permissions_policy}"
    );
    assert!(
        permissions_policy.contains("camera=(self)"),
        "{label}: permissions-policy should contain camera=(self), got: {permissions_policy}"
    );
}

#[laravel::test]
async fn security_headers_are_present_on_web_api_health_and_not_found_responses(app: Application) {
    let login = app.get("/login").await;
    login.assert_ok();
    assert_security_headers("/login", &login);

    let health = app.get("/up").await;
    health.assert_ok();
    assert_security_headers("/up", &health);

    let api_unauthorized = app.get("/api/v1/workspace/roles").await;
    api_unauthorized.assert_unauthorized();
    assert_security_headers("/api/v1/workspace/roles", &api_unauthorized);

    let missing = app.get("/tidak-ada").await;
    missing.assert_not_found();
    assert_security_headers("/tidak-ada", &missing);
}

#[laravel::test]
async fn login_is_throttled_after_five_failed_attempts_per_email_and_ip(app: Application) -> laravel::Result<()> {
    seed_demo(&app).await;

    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", "admin@nuralink.test"), ("password", "wrong-password")])
            .await
            .assert_redirect_back_with_errors(&["email"]);
    }

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "wrong-password")])
        .await
        .assert_too_many_requests();

    app.post("/login")
        .from("/login")
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_too_many_requests();

    app.post("/login")
        .from("/login")
        .form([("email", "editor@nuralink.test"), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"]);

    app.post("/login")
        .with_ip([203, 0, 113, 7])
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to("/projects");

    let admin = principal(DEMO_ADMIN_ID, DEMO_WORKSPACE_ID).await;
    app.post("/login")
        .with_ip([203, 0, 113, 7])
        .form([("email", "admin@nuralink.test"), ("password", "password")])
        .await
        .assert_redirect_to("/projects")
        .assert_authenticated_as(&admin);

    Ok(())
}

#[laravel::test]
async fn default_cors_allows_any_origin_for_api_requests(app: Application) {
    app.get("/api/v1/version")
        .header("origin", "https://evil.example")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "*");

    app.request(Method::OPTIONS, "/api/v1/version")
        .header("origin", "https://evil.example")
        .header("access-control-request-method", "GET")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "*")
        .assert_header("access-control-allow-methods", "GET");
}

fn app_with_restricted_cors() -> Application {
    app::testing::configure()
        .with_env("CORS_ALLOWED_ORIGINS", "https://app.nuralink.test")
        .create()
}

#[laravel::test(app = app_with_restricted_cors)]
async fn cors_allowed_origins_config_restricts_api_access(app: Application) {
    app.get("/api/v1/version")
        .header("origin", "https://app.nuralink.test")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "https://app.nuralink.test");

    app.get("/api/v1/version")
        .header("origin", "https://evil.example")
        .await
        .assert_ok()
        .assert_header_missing("access-control-allow-origin");

    app.request(Method::OPTIONS, "/api/v1/version")
        .header("origin", "https://app.nuralink.test")
        .header("access-control-request-method", "GET")
        .header("access-control-request-headers", "authorization")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "https://app.nuralink.test")
        .assert_header("access-control-allow-methods", "GET")
        .assert_header("access-control-allow-headers", "authorization");
}

fn app_with_trusted_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.0.0/8")
        .create()
}

#[laravel::test(app = app_with_trusted_proxy)]
async fn trusted_proxy_forwards_client_ip_for_rate_limits_and_hsts(app: Application) {
    app.get("/up")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-proto", "https")
        .await
        .assert_ok()
        .assert_header("strict-transport-security", "max-age=31536000; includeSubDomains");

    app.get("/up")
        .with_ip([198, 51, 100, 5])
        .header("x-forwarded-proto", "https")
        .await
        .assert_ok()
        .assert_header_missing("strict-transport-security");

    for _ in 0..5 {
        app.post("/api/v1/public/pages/rate-limit-check/unlock")
            .with_ip([10, 0, 0, 1])
            .header("x-forwarded-for", "203.0.113.50")
            .header("content-type", "application/json")
            .header("accept", "application/json")
            .body("{")
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_BODY");
    }
    app.post("/api/v1/public/pages/rate-limit-check/unlock")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", "203.0.113.50")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.post("/api/v1/public/pages/rate-limit-check/unlock")
        .with_ip([10, 0, 0, 1])
        .header("x-forwarded-for", "203.0.113.51")
        .header("content-type", "application/json")
        .header("accept", "application/json")
        .body("{")
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_BODY");
}

fn app_with_production_headers() -> Application {
    app::testing::configure().with_env("APP_DEBUG", "false").create()
}

#[laravel::test(app = app_with_production_headers)]
async fn production_responses_set_csp_nonce_hsts_and_public_qr_rate_limit(app: Application) {
    let first = app.get("/login").await;
    first.assert_ok();
    let csp = first
        .header("content-security-policy")
        .expect("content-security-policy header should be present")
        .to_owned();
    assert!(csp.contains("script-src 'nonce-"), "csp: {csp}");
    assert!(csp.contains("'strict-dynamic'"), "csp: {csp}");
    assert!(csp.contains("frame-ancestors 'self'"), "csp: {csp}");
    assert!(
        csp.contains("frame-src https://www.google.com https://maps.google.com"),
        "csp: {csp}"
    );
    assert!(csp.contains("object-src 'none'"), "csp: {csp}");
    first.assert_header("x-frame-options", "SAMEORIGIN");
    first.assert_header_missing("strict-transport-security");
    assert!(
        !csp.contains("fonts.bunny.net"),
        "CSP should only allow self-hosted fonts: {csp}"
    );
    let nonce = csp
        .split("'nonce-")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .expect("CSP header should include a nonce value")
        .to_owned();
    let html = first.text();
    assert!(
        html.contains(&format!("<script nonce=\"{nonce}\">")),
        "inline theme bootstrap must carry the per-request CSP nonce"
    );

    let second = app.get("/login").await;
    let csp_second = second
        .header("content-security-policy")
        .expect("content-security-policy header should be present");
    assert_ne!(csp, csp_second, "CSP nonce must be unique per response");

    for _ in 0..60 {
        app.get("/api/v1/public/qr/missing-qr-slug")
            .with_ip([203, 0, 113, 201])
            .header("accept", "application/json")
            .await
            .assert_not_found();
    }
    app.get("/api/v1/public/qr/missing-qr-slug")
        .with_ip([203, 0, 113, 201])
        .header("accept", "application/json")
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMITED");

    app.get("/api/v1/public/qr/missing-qr-slug")
        .with_ip([203, 0, 113, 202])
        .header("accept", "application/json")
        .await
        .assert_not_found();
}
