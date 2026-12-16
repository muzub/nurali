use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

pub async fn show(Params(slug): Params<String>) -> Page {
    inertia::render("Pages/Public", props! { slug })
}
