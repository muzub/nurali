use laravel::prelude::*;

use crate::http::handlers::redirect_links;

pub fn routes(route: &mut Router) {
    route.get("/s/{slug}", redirect_links::show);
    route.get("/r/{slug}", redirect_links::show);
}
