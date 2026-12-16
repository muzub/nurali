use laravel::db;
use laravel::str::Uuid;
use sha2::{Digest, Sha256};

use crate::support::AppError;

#[derive(Debug, Clone, Default)]
pub struct TrafficContext {
    pub referrer: String,
    pub user_agent: String,
    pub client_ip: String,
}

pub fn parse_user_agent(raw: &str) -> (String, String, String) {
    let ua = raw.to_lowercase();
    if ua.trim().is_empty() {
        return ("Desktop".to_owned(), "Unknown".to_owned(), "Unknown".to_owned());
    }

    let device = if ua.contains("ipad") || (ua.contains("android") && !ua.contains("mobile")) || ua.contains("tablet") {
        "Tablet"
    } else if ua.contains("mobile") || ua.contains("iphone") || ua.contains("ipod") || ua.contains("android") {
        "Mobile"
    } else {
        "Desktop"
    };

    let browser = if ua.contains("edg/") || ua.contains("edge/") || ua.contains("edgios") || ua.contains("edga") {
        "Edge"
    } else if ua.contains("chrome/") || ua.contains("crios") {
        "Chrome"
    } else if ua.contains("safari/") {
        "Safari"
    } else if ua.contains("firefox/") || ua.contains("fxios") {
        "Firefox"
    } else if ua.contains("curl/")
        || ua.contains("powershell/")
        || ua.contains("postmanruntime")
        || ua.contains("postman")
    {
        "API Client"
    } else {
        "Other"
    };

    let os = if ua.contains("iphone") || ua.contains("ipad") || ua.contains("ipod") {
        "iOS"
    } else if ua.contains("windows") {
        "Windows"
    } else if ua.contains("macintosh") || ua.contains("mac os x") || ua.contains("darwin") {
        "macOS"
    } else if ua.contains("android") {
        "Android"
    } else if ua.contains("linux") || ua.contains("x11") {
        "Linux"
    } else {
        "Other"
    };

    (device.to_owned(), browser.to_owned(), os.to_owned())
}

pub fn categorize_referrer(referrer: &str) -> String {
    let trimmed = referrer.trim();
    if trimmed.is_empty() {
        return "direct".to_owned();
    }
    let Ok(url) = url::Url::parse(trimmed) else {
        return "direct".to_owned();
    };
    let Some(host) = url.host_str() else {
        return "direct".to_owned();
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return "direct".to_owned();
    }
    if matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]") {
        return "internal".to_owned();
    }

    if matches_any_domain(
        &host,
        &["google.com", "google.co.id", "google.co.uk", "google.fr", "google.de"],
    ) {
        return "google".to_owned();
    }
    if matches_any_domain(&host, &["twitter.com", "t.co", "x.com"]) {
        return "twitter".to_owned();
    }
    if matches_any_domain(&host, &["facebook.com", "fb.com"]) {
        return "facebook".to_owned();
    }
    if matches_any_domain(&host, &["youtube.com", "youtu.be"]) {
        return "youtube".to_owned();
    }
    if matches_domain(&host, "instagram.com") {
        return "instagram".to_owned();
    }
    if matches_domain(&host, "linkedin.com") {
        return "linkedin".to_owned();
    }
    if matches_domain(&host, "tiktok.com") {
        return "tiktok".to_owned();
    }
    if matches_domain(&host, "whatsapp.com") {
        return "whatsapp".to_owned();
    }

    host
}

fn matches_any_domain(host: &str, domains: &[&str]) -> bool {
    domains.iter().any(|domain| matches_domain(host, domain))
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn hash_ip(workspace_id: Uuid, client_ip: &str) -> String {
    let ip = client_ip.trim();
    if ip.is_empty() {
        return String::new();
    }
    let salt = std::env::var("TRAFFIC_HASH_SALT")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "nuralink".to_owned());
    let mut hasher = Sha256::new();
    hasher.update(format!("{workspace_id}:{salt}:{ip}").as_bytes());
    hex::encode(hasher.finalize()).chars().take(16).collect()
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_traffic_event(
    workspace_id: Uuid,
    project_id: Option<Uuid>,
    asset_id: Uuid,
    event_type: &str,
    target_url: &str,
    context: &TrafficContext,
) -> Result<(), AppError> {
    let id = laravel::str::uuid7();
    let channel = categorize_referrer(&context.referrer);
    let (device, browser, os) = parse_user_agent(&context.user_agent);
    let ip_hash = hash_ip(workspace_id, &context.client_ip);
    let referrer = context.referrer.trim();

    db::query!(
        "INSERT INTO traffic_events
         (id, workspace_id, project_id, asset_id, event_type, target_url, block_id, channel, device, browser, os,
          referrer, ip_hash, source, created_at)
         VALUES ({id}, {workspace_id}, {project_id}, {asset_id}, {event_type}, {target_url}, '', {channel}, {device},
                 {browser}, {os}, {referrer}, {ip_hash}, 'real', now())"
    )
    .insert()
    .await?;
    Ok(())
}
