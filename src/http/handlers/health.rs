use laravel::prelude::*;
use serde_json::json;

use crate::services::operations;

pub async fn up() -> &'static str {
    "OK"
}

pub async fn livez() -> Response {
    "ok\n"
        .into_response()
        .with_header("content-type", "text/plain; charset=utf-8")
}

pub async fn ready() -> Response {
    match operations::readiness().await {
        Ok(status) if status.ready() => "ready\n"
            .into_response()
            .with_header("content-type", "text/plain; charset=utf-8"),
        Ok(status) if status.maintenance_active => maintenance_response(),
        Ok(status) => unavailable_response(status.database_ok, status.storage_ok),
        Err(error) => {
            tracing::warn!(%error, "readiness probe failed");
            unavailable_response(false, false)
        }
    }
}

pub async fn metrics(request: Request) -> Response {
    let configured_token = std::env::var("METRICS_TOKEN").ok();
    let is_production = laravel::config().app.env.is_production();
    if !operations::metrics_authorized(
        configured_token.as_deref(),
        request.header("authorization"),
        is_production,
    ) {
        return (StatusCode::UNAUTHORIZED, "metrics authentication required")
            .into_response()
            .with_header("content-type", "text/plain; charset=utf-8")
            .with_header("www-authenticate", "Bearer realm=\"metrics\"");
    }

    let body = operations::metrics_text().await;
    (StatusCode::OK, body)
        .into_response()
        .with_header("content-type", "text/plain; version=0.0.4; charset=utf-8")
}

fn maintenance_response() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({ "status": "maintenance_or_unavailable" })),
    )
        .into_response()
        .with_header("retry-after", "30")
}

fn unavailable_response(database_ok: bool, storage_ok: bool) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({
            "status": "unavailable",
            "checks": {
                "database": check_label(database_ok),
                "storage": check_label(storage_ok),
            }
        })),
    )
        .into_response()
}

fn check_label(ok: bool) -> &'static str {
    if ok { "ok" } else { "unavailable" }
}
