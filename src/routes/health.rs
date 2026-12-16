use laravel::prelude::*;

pub fn routes(route: &mut Router) {
    route.get("/up", async || "OK");
}
