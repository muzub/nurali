use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::view;

use crate::support::ClientIp;

const PRODUCTION_CSP: &str = "default-src 'self'; script-src 'nonce-{nonce}' 'strict-dynamic'; \
style-src 'self' 'unsafe-inline'; font-src 'self' data:; \
img-src 'self' data: blob:; connect-src 'self'; frame-src https://www.google.com https://maps.google.com; \
frame-ancestors 'self'; base-uri 'self'; form-action 'self'; \
object-src 'none'";

#[middleware]
pub async fn apply_security_headers(mut request: Request, next: Next) -> Response {
    let secure = request.is_secure();
    let client_ip = ClientIp(request.ip());
    request.extensions_mut().insert(client_ip);
    let nonce = (!laravel::config().app.debug).then(|| laravel::str::random(32));
    if let Some(nonce) = nonce.as_deref() {
        view::use_csp_nonce(nonce);
    }

    let response = next.run(request).await;
    let mut response = response
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
        .with_header("permissions-policy", "geolocation=(), microphone=(), camera=(self)")
        .with_header("x-content-type-options", "nosniff")
        .with_header("x-frame-options", "SAMEORIGIN");

    if let Some(nonce) = nonce {
        response = response.with_header("content-security-policy", PRODUCTION_CSP.replace("{nonce}", &nonce));
    }
    if secure {
        response = response.with_header("strict-transport-security", "max-age=31536000; includeSubDomains");
    }
    response
}
