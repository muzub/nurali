use laravel::http::client;
use laravel::testing::prelude::*;

fn encoded(raw: &str) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .append_pair("url", raw)
        .finish()
}

fn resolve_url(raw: &str) -> String {
    format!("/api/v1/public/resolve-map?{}", encoded(raw))
}

#[laravel::test]
async fn resolve_map_validates_url_before_any_upstream_request(app: Application) {
    let http = client::fake().with("*", 200).prevent_stray_requests();
    let ip = [198, 51, 100, 10];

    app.get("/api/v1/public/resolve-map")
        .with_ip(ip)
        .await
        .assert_bad_request()
        .assert_json_path("code", "INVALID_URL")
        .assert_json_path("message", "URL query parameter is required");

    for raw in ["", "   "] {
        app.get(resolve_url(raw))
            .with_ip(ip)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_URL")
            .assert_json_path("message", "URL query parameter is required");
    }

    for raw in [
        "http://www.google.com/maps",
        "https://maps.google.com:8443/maps",
        "https://user:pass@www.google.com/maps",
        "ftp://www.google.com/maps",
        "not a url",
    ] {
        app.get(resolve_url(raw))
            .with_ip(ip)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_URL")
            .assert_json_path("message", "A valid HTTPS URL on the standard port is required");
    }

    for raw in [
        "https://example.test/maps",
        "https://notgoogle.com/watch?v=abc",
        "https://maps.google.com.evil.test/maps",
    ] {
        app.get(resolve_url(raw))
            .with_ip(ip)
            .await
            .assert_bad_request()
            .assert_json_path("code", "UNSUPPORTED_DOMAIN")
            .assert_json_path("message", "Only Google Maps URLs are supported");
    }

    http.assert_nothing_sent();
}

#[laravel::test]
async fn resolve_map_follows_google_redirects_and_parses_place(app: Application) {
    let http = client::fake()
        .with(
            "https://maps.app.goo.gl/abc",
            client::response().status(302).header(
                "location",
                "https://www.google.com/maps/place/Test+Park/@1.123456,2.123456,17z?hl=id",
            ),
        )
        .with("https://www.google.com/maps/place/*", client::response().status(200))
        .prevent_stray_requests();

    app.get(resolve_url("https://maps.app.goo.gl/abc"))
        .with_ip([198, 51, 100, 11])
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_json_path("success", true)
        .assert_json_path("originalUrl", "https://maps.app.goo.gl/abc")
        .assert_json_path(
            "resolvedUrl",
            "https://www.google.com/maps/place/Test+Park/@1.123456,2.123456,17z?hl=id",
        )
        .assert_json_path("placeName", "Test Park")
        .assert_json_path("lat", "1.123456")
        .assert_json_path("lng", "2.123456")
        .assert_json_path("embedUrl", "https://maps.google.com/maps?q=Test+Park&output=embed");

    let sent: Vec<String> = http.sent().iter().map(|request| request.url().to_owned()).collect();
    assert_eq!(
        sent,
        vec![
            "https://maps.app.goo.gl/abc".to_owned(),
            "https://www.google.com/maps/place/Test+Park/@1.123456,2.123456,17z?hl=id".to_owned(),
        ]
    );
}

#[laravel::test]
async fn resolve_map_parses_coordinates_query_search_and_malformed_encoding(app: Application) {
    let http = client::fake()
        .with("https://www.google.com/maps/@*", client::response().status(200))
        .with("https://www.google.com/maps?q=*", client::response().status(200))
        .with("https://www.google.com/maps/search/*", client::response().status(200))
        .with(
            "https://maps.google.com/maps/place/Test*",
            client::response().status(500),
        )
        .prevent_stray_requests();

    // Coordinates only, negative latitude, non-2xx upstream still treated as success.
    app.get(resolve_url("https://www.google.com/maps/@-1.5,2.75,15z"))
        .with_ip([198, 51, 100, 12])
        .await
        .assert_ok()
        .assert_json_path("placeName", "")
        .assert_json_path("lat", "-1.5")
        .assert_json_path("lng", "2.75")
        .assert_json_path("embedUrl", "https://maps.google.com/maps?q=-1.5%2C2.75&output=embed");

    // q parameter with plus-encoded space.
    app.get(resolve_url("https://www.google.com/maps?q=Kampus+UI&output=embed"))
        .with_ip([198, 51, 100, 12])
        .await
        .assert_ok()
        .assert_json_path("placeName", "Kampus UI")
        .assert_json_path("lat", "")
        .assert_json_path("lng", "")
        .assert_json_path("embedUrl", "https://maps.google.com/maps?q=Kampus+UI&output=embed");

    // /search/ segment.
    app.get(resolve_url("https://www.google.com/maps/search/Perpustakaan+UI"))
        .with_ip([198, 51, 100, 12])
        .await
        .assert_ok()
        .assert_json_path("placeName", "Perpustakaan UI")
        .assert_json_path(
            "embedUrl",
            "https://maps.google.com/maps?q=Perpustakaan+UI&output=embed",
        );

    // Incomplete percent escape is kept literally and re-encoded in the embed URL.
    app.get(resolve_url("https://maps.google.com/maps/place/Test%2"))
        .with_ip([198, 51, 100, 12])
        .await
        .assert_ok()
        .assert_json_path("placeName", "Test%2")
        .assert_json_path("embedUrl", "https://maps.google.com/maps?q=Test%252&output=embed");

    assert_eq!(http.sent().len(), 4);
}

#[laravel::test]
async fn resolve_map_rejects_unsafe_redirects_and_upstream_failure(app: Application) {
    let _http = client::fake()
        .with(
            "https://maps.app.goo.gl/evil",
            client::response()
                .status(302)
                .header("location", "https://evil.test/phish"),
        )
        .with(
            "https://maps.app.goo.gl/insecure",
            client::response()
                .status(302)
                .header("location", "http://www.google.com/maps/place/X"),
        )
        .with(
            "https://maps.app.goo.gl/creds",
            client::response()
                .status(302)
                .header("location", "https://user:pass@www.google.com/maps"),
        )
        .with(
            "https://maps.app.goo.gl/port",
            client::response()
                .status(302)
                .header("location", "https://www.google.com:8443/maps"),
        )
        .with("https://maps.app.goo.gl/fail", client::failed_connection())
        .with(
            "https://maps.app.goo.gl/loop",
            client::response()
                .status(302)
                .header("location", "https://www.google.com/maps/loop"),
        )
        .with(
            "https://www.google.com/maps/loop",
            client::response()
                .status(302)
                .header("location", "https://www.google.com/maps/loop"),
        )
        .prevent_stray_requests();

    for raw in [
        "https://maps.app.goo.gl/evil",
        "https://maps.app.goo.gl/insecure",
        "https://maps.app.goo.gl/creds",
        "https://maps.app.goo.gl/port",
        "https://maps.app.goo.gl/fail",
    ] {
        app.get(resolve_url(raw))
            .with_ip([198, 51, 100, 13])
            .await
            .assert_status(502)
            .assert_json_path("code", "UPSTREAM_ERROR");
    }

    // At most six requests are sent; a redirect on the sixth response is returned as final.
    app.get(resolve_url("https://maps.app.goo.gl/loop"))
        .with_ip([198, 51, 100, 13])
        .await
        .assert_ok()
        .assert_json_path("success", true)
        .assert_json_path("resolvedUrl", "https://www.google.com/maps/loop");
    assert_eq!(
        _http
            .sent()
            .iter()
            .filter(|request| request.url() == "https://www.google.com/maps/loop")
            .count(),
        5
    );
}

#[laravel::test]
async fn resolve_map_rate_limit_runs_before_url_validation(app: Application) {
    let _http = client::fake().with("*", 200).prevent_stray_requests();
    let ip = [198, 51, 100, 14];

    for _ in 0..15 {
        app.get("/api/v1/public/resolve-map")
            .with_ip(ip)
            .await
            .assert_bad_request()
            .assert_json_path("code", "INVALID_URL");
    }
    app.get("/api/v1/public/resolve-map")
        .with_ip(ip)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMIT_EXCEEDED");

    // A valid URL from the limited IP is still rejected before validation.
    app.get(resolve_url("https://www.google.com/maps/place/Test+Park"))
        .with_ip(ip)
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "RATE_LIMIT_EXCEEDED");

    // Other IPs remain unaffected.
    app.get(resolve_url("https://www.google.com/maps/place/Test+Park"))
        .with_ip([198, 51, 100, 15])
        .await
        .assert_ok()
        .assert_json_path("placeName", "Test Park");
}
