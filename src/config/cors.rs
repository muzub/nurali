use laravel::config;
use laravel::config::Env;
use laravel::config::cors::{Allowed, Cors};
use laravel::time::ToSpan;

#[config::section]
fn cors(env: &Env) -> Cors {
    let configured_origins: Vec<String> = env
        .get::<String>("CORS_ALLOWED_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(str::to_owned)
        .collect();

    let origins = if configured_origins.is_empty() {
        Allowed::Any
    } else {
        Allowed::only(configured_origins)
    };

    Cors {
        paths: vec!["api/*".to_owned()],
        methods: Allowed::Any,
        origins,
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: Vec::new(),
        max_age: Some(0.seconds().into()),
        credentials: false,
    }
}
