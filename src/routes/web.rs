use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::prelude::*;

use crate::http::handlers::{auth, links, people_users, project_archives, projects, roles, settings};

pub fn routes(route: &mut Router) {
    route.redirect("/", "/projects");

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login);
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.get("/projects", projects::index);
        route.post("/projects", projects::store);
        route.put("/projects/{project}", projects::update);
        route.post("/projects/{project}/archive", project_archives::store);
        route.delete("/projects/{project}/archive", project_archives::destroy);

        route.get("/people/roles", roles::index);
        route.post("/people/roles", roles::store);
        route.put("/people/roles/{role}", roles::update);
        route.delete("/people/roles/{role}", roles::destroy);

        route.get("/people/users", people_users::index);
        route.post("/people/users", people_users::store);
        route.patch("/people/users/{user}", people_users::update);

        route.get("/settings", settings::index);
        route.get("/settings/{tab}", settings::tab);
        route.patch("/settings", settings::update);
        route.patch("/settings/features/{key}", settings::update_feature);

        route.get("/links", links::index);
        route.post("/links", links::store);
        route.get("/links/{link}", links::show);
        route.put("/links/{link}/draft", links::update_draft);
        route.post("/links/{link}/publish", links::publish);
        route.post("/links/{link}/deactivate", links::deactivate);
        route.get("/links/{link}/qr", links::qr);
    });

    route.fallback(async || laravel::abort(404));
}
