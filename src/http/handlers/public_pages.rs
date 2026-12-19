use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

pub async fn show(Params(slug): Params<String>) -> Page {
    inertia::render("Pages/Public", props! { slug })
}

pub async fn tracking(Params(slug): Params<String>) -> Page {
    inertia::render(
        "Tracking/Index",
        props! {
            slug,
            token => Option::<String>::None,
        },
    )
}

pub async fn tracking_with_token(Params((slug, token)): Params<(String, String)>) -> Page {
    inertia::render(
        "Tracking/Index",
        props! {
            slug,
            token => Some(token),
        },
    )
}
