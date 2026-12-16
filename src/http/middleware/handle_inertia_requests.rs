use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::auth::Principal;
use crate::dto::auth::AuthUserDto;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<Principal> = request.user().await?;
        let auth_user = user.as_ref().map(AuthUserDto::from);

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            auth => json!({ "user": auth_user }),
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
