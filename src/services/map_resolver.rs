use std::time::Duration;

use laravel::http::client;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::support::AppError;

const MAX_REQUESTS: usize = 6;
const REQUEST_TIMEOUT_SECS: u64 = 5;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResolveMapResult {
    pub success: bool,
    #[serde(rename = "originalUrl")]
    pub original_url: String,
    #[serde(rename = "resolvedUrl")]
    pub resolved_url: String,
    #[serde(rename = "placeName")]
    pub place_name: String,
    pub lat: String,
    pub lng: String,
    #[serde(rename = "embedUrl")]
    pub embed_url: String,
}

pub fn is_google_maps_host(host: &str) -> bool {
    let host = host.trim().to_ascii_lowercase();
    host == "google.com" || host == "goo.gl" || host.ends_with(".google.com") || host.ends_with(".goo.gl")
}

fn validate_initial_url(raw: &str) -> Result<Url, AppError> {
    let url = Url::parse(raw).map_err(|_| AppError::InvalidMapUrl)?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::InvalidMapUrl);
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err(AppError::InvalidMapUrl);
    }
    let Some(host) = url.host_str() else {
        return Err(AppError::InvalidMapUrl);
    };
    if !is_google_maps_host(host) {
        return Err(AppError::UnsupportedMapDomain);
    }
    Ok(url)
}

fn validate_redirect_url(url: &Url) -> Result<(), AppError> {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::MapUpstreamError);
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err(AppError::MapUpstreamError);
    }
    let Some(host) = url.host_str() else {
        return Err(AppError::MapUpstreamError);
    };
    if !is_google_maps_host(host) {
        return Err(AppError::MapUpstreamError);
    }
    Ok(())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub fn decode_map_part(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                if let (Some(high), Some(low)) = (hex_value(bytes[index + 1]), hex_value(bytes[index + 2])) {
                    out.push(high * 16 + low);
                    index += 3;
                } else {
                    out.push(b'%');
                    index += 1;
                }
            }
            other => {
                out.push(other);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn first_segment_after<'a>(path: &'a str, marker: &str, stop_chars: &[char]) -> Option<&'a str> {
    for (index, _) in path.match_indices(marker) {
        let rest = &path[index + marker.len()..];
        let end = rest.find(stop_chars).unwrap_or(rest.len());
        let candidate = &rest[..end];
        if !candidate.is_empty() {
            return Some(candidate);
        }
    }
    None
}

fn first_query_value(raw_url: &str) -> Option<String> {
    let without_fragment = raw_url.split('#').next().unwrap_or(raw_url);
    let (_, query) = without_fragment.split_once('?')?;
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = decode_map_part(key);
        if key == "q" || key == "query" {
            let decoded = decode_map_part(value);
            if !decoded.trim().is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

fn parse_decimal(bytes: &[u8], start: usize) -> Option<usize> {
    let mut index = start;
    if bytes.get(index) == Some(&b'-') {
        index += 1;
    }
    let whole_start = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    if index == whole_start || bytes.get(index) != Some(&b'.') {
        return None;
    }
    index += 1;
    let frac_start = index;
    while bytes.get(index).is_some_and(u8::is_ascii_digit) {
        index += 1;
    }
    if index == frac_start {
        return None;
    }
    Some(index)
}

pub fn parse_coordinates(raw_url: &str) -> (String, String) {
    let bytes = raw_url.as_bytes();
    for (index, _) in raw_url.match_indices('@') {
        let Some(lat_end) = parse_decimal(bytes, index + 1) else {
            continue;
        };
        if bytes.get(lat_end) != Some(&b',') {
            continue;
        }
        let Some(lng_end) = parse_decimal(bytes, lat_end + 1) else {
            continue;
        };
        return (
            raw_url[index + 1..lat_end].to_owned(),
            raw_url[lat_end + 1..lng_end].to_owned(),
        );
    }
    (String::new(), String::new())
}

fn query_escape(value: &str) -> String {
    let encoded = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("q", value)
        .finish();
    encoded.strip_prefix("q=").unwrap_or(&encoded).to_owned()
}

fn parse_destination(raw_url: &str) -> (String, String, String, String) {
    let parsed = Url::parse(raw_url).ok();
    let path = parsed.as_ref().map(Url::path).unwrap_or_default();
    let place = first_segment_after(path, "/place/", &['/', '@', '?', '#'])
        .map(decode_map_part)
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            first_segment_after(path, "/search/", &['/', '?', '#'])
                .map(decode_map_part)
                .filter(|value| !value.trim().is_empty())
        })
        .or_else(|| first_query_value(raw_url))
        .unwrap_or_default();
    let (lat, lng) = parse_coordinates(raw_url);
    let embed_url = if !place.is_empty() {
        format!("https://maps.google.com/maps?q={}&output=embed", query_escape(&place))
    } else if !lat.is_empty() && !lng.is_empty() {
        format!(
            "https://maps.google.com/maps?q={}&output=embed",
            query_escape(&format!("{lat},{lng}"))
        )
    } else {
        String::new()
    };
    (place, lat, lng, embed_url)
}

pub async fn resolve_google_maps_url(raw_url: &str) -> Result<ResolveMapResult, AppError> {
    let original_url = raw_url.trim().to_owned();
    let mut current = validate_initial_url(&original_url)?;
    let mut attempts = 0usize;
    let resolved_url = loop {
        let response = client::get(current.as_str())
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .configure_transport(|transport| transport.redirect(client::reqwest::redirect::Policy::none()))
            .await
            .map_err(|_| AppError::MapUpstreamError)?;
        attempts += 1;
        if response.redirect()
            && let Some(location) = response
                .header("location")
                .map(str::trim)
                .filter(|value| !value.is_empty())
        {
            if attempts >= MAX_REQUESTS {
                break current.to_string();
            }
            let next = current.join(location).map_err(|_| AppError::MapUpstreamError)?;
            validate_redirect_url(&next)?;
            current = next;
            continue;
        }
        break current.to_string();
    };
    let (place_name, lat, lng, embed_url) = parse_destination(&resolved_url);
    Ok(ResolveMapResult {
        success: true,
        original_url,
        resolved_url,
        place_name,
        lat,
        lng,
        embed_url,
    })
}
