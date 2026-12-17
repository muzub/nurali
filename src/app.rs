use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia};

use crate::auth::NuralinkUsers;
use crate::config::trusted_proxies::TrustedProxies;
use crate::http::middleware::{HandleInertiaRequests, apply_security_headers};
use crate::routes;
use crate::support::errors::{render_app_error, render_invalid_input, respond_unauthenticated};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<NuralinkUsers>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::health::routes)
                .routes(routes::public_links::routes)
                .api_prefix("/api/v1")
                .channels(routes::channels::routes);
        })
        .with_middleware(|middleware, config| {
            let proxies = &config.section::<TrustedProxies>().proxies;
            if !proxies.is_empty()
                && let Err(error) = middleware.try_trust_proxies(proxies.iter().map(String::as_str))
            {
                tracing::warn!(%error, "TRUSTED_PROXIES ignored");
            }
            middleware.append(apply_security_headers);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .with_errors(|errors, _| {
            errors.render(render_invalid_input);
            errors.render(render_app_error);
            errors.respond(respond_unauthenticated);
        })
}

pub fn create() -> Application {
    configure().create()
}
