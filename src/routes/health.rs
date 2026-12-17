use laravel::prelude::*;

use crate::http::handlers::health;

pub fn routes(route: &mut Router) {
    route.get("/up", health::up);
    route.get("/livez", health::livez);
    route.get("/readyz", health::ready);
    route.get("/healthz", health::ready);
    route.get("/metrics", health::metrics);
}
