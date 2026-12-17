use std::net::{IpAddr, Ipv4Addr};

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;

/// The client's IP address resolved by the global middleware via `request.ip()`,
/// which honors `TRUSTED_PROXIES`. Handlers that need the raw body cannot take the
/// framework `Request` extractor, because that extractor parses JSON before the
/// handler runs (breaking custom error codes and rate-limit-before-decode checks).
#[derive(Debug, Clone, Copy)]
pub struct ClientIp(pub IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(parts
            .extensions
            .get::<Self>()
            .copied()
            .unwrap_or(Self(IpAddr::V4(Ipv4Addr::UNSPECIFIED))))
    }
}
