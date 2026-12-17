use laravel::http::{Method, Next, middleware};
use laravel::prelude::*;

use crate::services::operations;

pub const MAINTENANCE_ACTIVE_CODE: &str = "MAINTENANCE_ACTIVE";
pub const MAINTENANCE_ACTIVE_MESSAGE: &str = "maintenance is in progress; keep your input and try again later";
pub const MAINTENANCE_UNAVAILABLE_CODE: &str = "MAINTENANCE_UNAVAILABLE";
pub const MAINTENANCE_UNAVAILABLE_MESSAGE: &str =
    "Maintenance status is unavailable. Keep your input and try again later.";

fn path_matches(path: &str, base: &str) -> bool {
    path == base || path.strip_prefix(base).is_some_and(|rest| rest.starts_with('/'))
}

fn is_exempt_path(path: &str) -> bool {
    const BASES: &[&str] = &[
        "/login",
        "/logout",
        "/forgot-password",
        "/reset-password",
        "/settings/maintenance",
        "/api/v1/maintenance",
        "/api/v1/public/maintenance",
        "/up",
        "/livez",
        "/readyz",
        "/healthz",
        "/metrics",
        "/api/v1/health",
    ];

    BASES.iter().any(|base| path_matches(path, base)) || path.starts_with("/auth/") || path.starts_with("/api/v1/auth/")
}

/// Blocks state-changing requests while maintenance is active server-wide or in any workspace.
/// The gate runs before authentication, so it can only see a global maintenance signal; the
/// management, auth, login, and probe endpoints stay reachable so operators can recover.
#[middleware]
pub async fn apply_maintenance_gate(request: Request, next: Next) -> Response {
    if matches!(*request.method(), Method::GET | Method::HEAD | Method::OPTIONS) || is_exempt_path(request.path()) {
        return next.run(request).await;
    }

    match operations::is_maintenance_active().await {
        Ok(false) => next.run(request).await,
        Ok(true) => maintenance_response(MAINTENANCE_ACTIVE_CODE, MAINTENANCE_ACTIVE_MESSAGE),
        Err(error) => {
            tracing::error!(%error, "maintenance status check failed; rejecting write request");
            maintenance_response(MAINTENANCE_UNAVAILABLE_CODE, MAINTENANCE_UNAVAILABLE_MESSAGE)
        }
    }
}

fn maintenance_response(code: &'static str, message: &'static str) -> Response {
    let body = serde_json::json!({
        "code": code,
        "message": message,
    });

    (StatusCode::SERVICE_UNAVAILABLE, Json(body))
        .into_response()
        .with_header("retry-after", "30")
}
