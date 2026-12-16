use laravel::prelude::*;
use serde::de::DeserializeOwned;

use crate::dto::shortlinks::{QrQuery, UpdateDraftRequest};
use crate::services::shortlinks;
use crate::services::traffic::TrafficContext;
use crate::support::AppError;

pub fn traffic_context(request: &Request) -> TrafficContext {
    TrafficContext {
        referrer: request.header("referer").unwrap_or_default().to_owned(),
        user_agent: request.header("user-agent").unwrap_or_default().to_owned(),
        client_ip: request.ip().to_string(),
    }
}

pub fn query_pairs(request: &Request) -> Vec<(String, String)> {
    request
        .uri()
        .query()
        .map(|query| {
            url::form_urlencoded::parse(query.as_bytes())
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn json_body<T: DeserializeOwned>(request: &Request) -> Result<T, AppError> {
    let Some(bytes) = request.content() else {
        return Err(AppError::InvalidJson);
    };
    if bytes.is_empty() || bytes.len() > 4096 {
        return Err(AppError::InvalidJson);
    }
    serde_json::from_slice(bytes).map_err(|_| AppError::InvalidJson)
}

fn cleared_string(object: &serde_json::Map<String, serde_json::Value>, key: &str) -> bool {
    object
        .get(key)
        .is_some_and(|value| value.is_null() || value.as_str().is_some_and(|text| text.trim().is_empty()))
}

pub fn apply_explicit_clears(request: &Request, update: &mut UpdateDraftRequest) {
    let Some(bytes) = request.content() else {
        return;
    };
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return;
    };
    let Some(object) = body.as_object() else {
        return;
    };
    if cleared_string(object, "title") {
        update.title = Some(String::new());
    }
    if cleared_string(object, "description") {
        update.description = Some(String::new());
    }
    if cleared_string(object, "slug") {
        update.slug = Some(String::new());
    }
    let Some(link) = update.link.as_mut() else {
        return;
    };
    let Some(link_object) = object.get("link").and_then(serde_json::Value::as_object) else {
        return;
    };
    if cleared_string(link_object, "target") {
        link.target = Some(String::new());
    }
    if cleared_string(link_object, "expires") {
        link.expires = Some(String::new());
    }
    if cleared_string(link_object, "redirect_mode") {
        link.redirect_mode = Some(String::new());
    }
    if cleared_string(link_object, "custom_title") {
        link.custom_title = Some(String::new());
    }
    if cleared_string(link_object, "custom_message") {
        link.custom_message = Some(String::new());
    }
    if cleared_string(link_object, "button_label") {
        link.button_label = Some(String::new());
    }
    if cleared_string(link_object, "notice_text") {
        link.notice_text = Some(String::new());
    }
    if cleared_string(link_object, "theme_color") {
        link.theme_color = Some(String::new());
    }
    if cleared_string(link_object, "fallback_url") {
        link.fallback_url = Some(String::new());
    }
    if cleared_string(link_object, "og_title") {
        link.og_title = Some(String::new());
    }
    if cleared_string(link_object, "og_desc") {
        link.og_desc = Some(String::new());
    }
}

pub fn request_host_and_tls(request: &Request) -> (String, bool) {
    let origin = request.origin();
    let tls = origin.starts_with("https://");
    let authority = origin
        .split_once("://")
        .map_or_else(|| request.host(), |(_, rest)| rest.to_owned());
    let host = authority.split(['/', '?', '#']).next().unwrap_or_default().to_owned();
    (host, tls)
}

pub fn render_qr_response(url: &str, title: &str, slug: &str, query: &QrQuery) -> Result<Response, AppError> {
    let is_png = query
        .format
        .as_deref()
        .map(|value| value.trim().eq_ignore_ascii_case("png"))
        .unwrap_or(false);
    let size = query
        .size
        .as_deref()
        .and_then(|value| value.trim().parse::<i32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(512)
        .min(2048);
    let fg = query.fg.as_deref().unwrap_or("#10b981");
    let bg = query.bg.as_deref().unwrap_or("#ffffff");
    let safe_slug: String = slug
        .trim()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '-'
            }
        })
        .collect();
    let safe_slug = if safe_slug.is_empty() {
        "link".to_owned()
    } else {
        safe_slug
    };
    let extension = if is_png { "png" } else { "svg" };
    let filename = format!("tautan-{safe_slug}.{extension}");

    let (content_type, body) = if is_png {
        ("image/png", shortlinks::render_qr_png(url, size, fg, bg)?)
    } else {
        (
            "image/svg+xml",
            shortlinks::render_qr_svg_with_title(url, title, fg, bg)?.into_bytes(),
        )
    };

    Ok(body
        .into_response()
        .with_header("content-type", content_type)
        .with_header("x-content-type-options", "nosniff")
        .with_header("content-disposition", format!("inline; filename=\"{filename}\"")))
}
