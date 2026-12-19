use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia};

use crate::auth::NuralinkUsers;
use crate::config::trusted_hosts::TrustedHosts;
use crate::config::trusted_proxies::TrustedProxies;
use crate::http::middleware::{HandleInertiaRequests, apply_maintenance_gate, apply_security_headers};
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
            // Visitor sessions and discussion sessions are read by stateless public API routes,
            // which do not decrypt web-group cookies, so these cookies stay plaintext and are
            // validated server-side.
            let mut plaintext_cookies = vec![crate::services::visitor_sessions::VISITOR_COOKIE];
            plaintext_cookies.extend_from_slice(crate::services::discussion_links::COOKIE_NAMES);
            middleware.replace(EncryptCookies::except(plaintext_cookies));
            let proxies = &config.section::<TrustedProxies>().proxies;
            if !proxies.is_empty()
                && let Err(error) = middleware.try_trust_proxies(proxies.iter().map(String::as_str))
            {
                tracing::warn!(%error, "TRUSTED_PROXIES ignored");
            }
            let extra_hosts = &config.section::<TrustedHosts>().hosts;
            if !extra_hosts.is_empty() {
                let mut trusted = extra_hosts.clone();
                if let Ok(url) = url::Url::parse(&config.app.url)
                    && let Some(host) = url.host_str()
                {
                    trusted.push(host.to_owned());
                }
                middleware.trust_hosts(trusted);
            }
            middleware.append(apply_security_headers);
            middleware.append(apply_maintenance_gate);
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
