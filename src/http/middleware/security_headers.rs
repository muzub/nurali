use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn apply_security_headers(request: Request, next: Next) -> Response {
    let response = next.run(request).await;

    response
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "geolocation=(), microphone=(), camera=(self)")
        .with_header("x-content-type-options", "nosniff")
        .with_header("x-frame-options", "SAMEORIGIN")
}
