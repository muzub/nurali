use image::codecs::png::PngEncoder;
use image::{ExtendedColorType, ImageEncoder};
use qrcode::{Color, EcLevel, QrCode};
use url::{Position, Url};

use crate::support::AppError;

pub fn normalize_hex_color(value: &str, fallback: &str) -> String {
    let fallback_color = parse_hex_color(fallback).unwrap_or_else(|| "#10b981".to_owned());
    parse_hex_color(value).unwrap_or(fallback_color)
}

pub fn normalize_background_color(value: &str, fallback: &str) -> Option<String> {
    if value.trim().eq_ignore_ascii_case("transparent") {
        return None;
    }
    Some(normalize_hex_color(value, fallback))
}

fn parse_hex_color(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let raw = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if raw.len() == 3 && raw.chars().all(|character| character.is_ascii_hexdigit()) {
        let mut expanded = String::with_capacity(7);
        expanded.push('#');
        for character in raw.chars() {
            let lower = character.to_ascii_lowercase();
            expanded.push(lower);
            expanded.push(lower);
        }
        return Some(expanded);
    }
    if raw.len() == 6 && raw.chars().all(|character| character.is_ascii_hexdigit()) {
        return Some(format!("#{}", raw.to_ascii_lowercase()));
    }
    None
}

fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let raw = hex.trim_start_matches('#');
    let parse = |start: usize| u8::from_str_radix(&raw[start..start + 2], 16).unwrap_or(0);
    [parse(0), parse(2), parse(4)]
}

pub fn render_qr_svg(url: &str, _size: i32, fg: &str, bg: &str) -> Result<String, AppError> {
    render_qr_svg_with_title(url, url, fg, bg)
}

pub fn render_qr_svg_with_title(url: &str, title: &str, fg: &str, bg: &str) -> Result<String, AppError> {
    if url.trim().is_empty() {
        return Err(AppError::QrError);
    }
    let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::M).map_err(|_| AppError::QrError)?;
    let width = code.width();
    let side = width + 8;
    let colors = code.to_colors();
    let foreground = normalize_hex_color(fg, "#10b981");
    let background = normalize_background_color(bg, "#ffffff");

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {side}\" shape-rendering=\"crispEdges\">"
    );
    svg.push_str(&format!("<title>{}</title>", escape_xml(title)));
    if let Some(background) = background {
        svg.push_str(&format!(
            "<rect width=\"{side}\" height=\"{side}\" fill=\"{background}\"/>"
        ));
    }
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if colors[y * width + x] == Color::Dark {
                path.push_str(&format!("M{} {}h1v1h-1z", x + 4, y + 4));
            }
        }
    }
    if !path.is_empty() {
        svg.push_str(&format!("<path d=\"{path}\" fill=\"{foreground}\"/>"));
    }
    svg.push_str("</svg>");
    Ok(svg)
}

pub fn render_qr_png(url: &str, size: i32, fg: &str, bg: &str) -> Result<Vec<u8>, AppError> {
    if url.trim().is_empty() {
        return Err(AppError::QrError);
    }
    let size = if size <= 0 { 512 } else { size.min(2048) } as u32;
    let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::M).map_err(|_| AppError::QrError)?;
    let width = code.width() as u32;
    let total = width + 8;
    let colors = code.to_colors();
    let foreground = hex_to_rgb(&normalize_hex_color(fg, "#10b981"));
    let background = match normalize_background_color(bg, "#ffffff") {
        Some(hex) => {
            let [red, green, blue] = hex_to_rgb(&hex);
            [red, green, blue, 255]
        }
        None => [0, 0, 0, 0],
    };

    let mut buffer = vec![0_u8; (size as usize) * (size as usize) * 4];
    for py in 0..size {
        let module_y = (u64::from(py) * u64::from(total) / u64::from(size)) as u32;
        for px in 0..size {
            let module_x = (u64::from(px) * u64::from(total) / u64::from(size)) as u32;
            let dark = module_x >= 4
                && module_y >= 4
                && module_x < width + 4
                && module_y < width + 4
                && colors[((module_y - 4) * width + (module_x - 4)) as usize] == Color::Dark;
            let index = ((py as usize) * (size as usize) + px as usize) * 4;
            if dark {
                buffer[index] = foreground[0];
                buffer[index + 1] = foreground[1];
                buffer[index + 2] = foreground[2];
                buffer[index + 3] = 255;
            } else {
                buffer[index..index + 4].copy_from_slice(&background);
            }
        }
    }

    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(&buffer, size, size, ExtendedColorType::Rgba8)
        .map_err(|_| AppError::QrError)?;
    Ok(png)
}

pub fn resolve_public_url(base: Option<&str>, request_host: &str, request_scheme_tls: bool, slug: &str) -> String {
    let path = format!("/s/{}", slug.trim());
    resolve_public_url_for_path(base, request_host, request_scheme_tls, &path)
}

pub fn resolve_public_url_with_base(base: &str, request_host: &str, request_scheme_tls: bool, slug: &str) -> String {
    resolve_public_url(Some(base), request_host, request_scheme_tls, slug)
}

pub fn resolve_public_url_for_path(
    base: Option<&str>,
    request_host: &str,
    request_scheme_tls: bool,
    path: &str,
) -> String {
    let request_host = request_host.trim();
    let fallback_host = if request_host.is_empty() {
        "localhost"
    } else {
        request_host
    };
    let fallback_scheme = if request_scheme_tls { "https" } else { "http" };
    let path = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    let fallback = format!("{fallback_scheme}://{fallback_host}{path}");

    let Some(base) = base.map(str::trim).filter(|value| !value.is_empty()) else {
        return fallback;
    };
    let Ok(parsed) = Url::parse(base) else {
        return fallback;
    };
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return fallback;
    }

    let base_path = parsed.path().trim_end_matches('/');
    let base_host = parsed.host_str().unwrap_or_default();
    let base_port = parsed.port_or_known_default();

    if !request_host.is_empty()
        && is_loopback_host(base_host)
        && let Ok(request_url) = Url::parse(&format!("{}://{}", parsed.scheme(), request_host))
        && request_url.host_str().is_some_and(is_loopback_host)
        && base_port.is_some()
        && base_port == request_url.port_or_known_default()
    {
        return format!("{}://{}{}{}", parsed.scheme(), request_host, base_path, path);
    }

    let prefix = &parsed[..Position::BeforePath];
    format!("{prefix}{base_path}{path}")
}

fn is_loopback_host(host: &str) -> bool {
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    host.parse::<std::net::IpAddr>()
        .map(|address| address.is_loopback())
        .unwrap_or(false)
}

fn escape_xml(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(character),
        }
    }
    escaped
}
