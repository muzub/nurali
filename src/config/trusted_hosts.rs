use laravel::config::Section;

/// Extra hostnames (besides the `APP_URL` host) that `TrustHosts` should accept.
/// Comma-separated, supports wildcard patterns such as `*.example.com`.
#[derive(Debug, Clone, Section)]
pub struct TrustedHosts {
    #[env("TRUSTED_HOSTS", separator = ",")]
    pub hosts: Vec<String>,
}
