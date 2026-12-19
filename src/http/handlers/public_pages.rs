use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::dto::clarifications::PublicClarificationDto;
use crate::services::clarifications;
use crate::support::ClientIp;

pub async fn show(Params(slug): Params<String>) -> Page {
    inertia::render("Pages/Public", props! { slug })
}

pub async fn action_landing(Params(token): Params<String>) -> Page {
    inertia::render("Actions/Landing", props! { token })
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

pub async fn discussion_landing() -> Page {
    inertia::render(
        "Discussion/Landing",
        props! {
            token => Option::<String>::None,
        },
    )
}

pub async fn discussion_landing_token(Params(token): Params<String>) -> Page {
    inertia::render(
        "Discussion/Landing",
        props! {
            token => Some(token),
        },
    )
}

pub async fn clarify(Params(token): Params<String>, ClientIp(ip): ClientIp) -> Page {
    match clarifications::get_public_clarification(&token, &ip.to_string()).await {
        Ok(detail) => inertia::render(
            "Clarification/Respondent",
            props! {
                token,
                initial => Some(detail),
                error_code => Option::<String>::None,
                error_message => Option::<String>::None,
            },
        ),
        Err(error) => {
            let initial: Option<PublicClarificationDto> = None;
            inertia::render(
                "Clarification/Respondent",
                props! {
                    token,
                    initial,
                    error_code => Some(error.code().to_owned()),
                    error_message => Some(error.to_string()),
                },
            )
        }
    }
}
