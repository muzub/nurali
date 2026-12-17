use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

pub async fn show(Params(slug): Params<String>) -> Page {
    let slug = slug.trim().to_owned();
    inertia::render("SharedReport/Public", props! { slug })
}
