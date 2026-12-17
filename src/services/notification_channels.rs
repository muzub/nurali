use std::net::{Ipv4Addr, Ipv6Addr};

use laravel::crypt;
use laravel::db;
use laravel::http::client;
use laravel::str::Uuid;
use laravel::time::ToSpan;
use serde_json::json;
use url::Host;

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::services::message_templates;
use crate::support::AppError;

pub const CHANNEL_TELEGRAM: &str = "telegram";
pub const CHANNEL_WHATSAPP: &str = "whatsapp";

const MAX_ERROR_BODY_CHARS: usize = 512;
const MAX_ALERT_ROWS: usize = 15;
const MAX_ALERT_ROW_CHARS: usize = 150;
const TRUNCATION_SUFFIX: &str = "...";

#[derive(db::FromRow)]
struct ChannelSettingsRow {
    telegram_enabled: bool,
    telegram_bot_token_enc: String,
    telegram_chat_id: String,
    telegram_message_thread_id: Option<i64>,
    whatsapp_enabled: bool,
    whatsapp_gateway_url: String,
    whatsapp_target: String,
    whatsapp_api_key_enc: String,
}

#[derive(db::FromRow)]
struct WorkspaceNameRow {
    name: String,
}

#[derive(Clone, Default)]
pub struct ChannelConfig {
    pub telegram_enabled: bool,
    pub telegram_bot_token: Option<String>,
    pub telegram_chat_id: String,
    pub telegram_message_thread_id: Option<i64>,
    pub whatsapp_enabled: bool,
    pub whatsapp_gateway_url: String,
    pub whatsapp_target: String,
    pub whatsapp_api_key: Option<String>,
}

pub async fn load_channel_settings(workspace_id: Uuid) -> Result<ChannelConfig, AppError> {
    let row = db::query!(
        "SELECT telegram_enabled, telegram_bot_token_enc, telegram_chat_id, telegram_message_thread_id,
                whatsapp_enabled, whatsapp_gateway_url, whatsapp_target, whatsapp_api_key_enc
         FROM workspace_notification_settings
         WHERE workspace_id = {workspace_id}"
    )
    .select_one_as::<ChannelSettingsRow>()
    .await?;

    let Some(row) = row else {
        return Ok(ChannelConfig::default());
    };

    Ok(ChannelConfig {
        telegram_enabled: row.telegram_enabled,
        telegram_bot_token: decrypt_secret(&row.telegram_bot_token_enc, CHANNEL_TELEGRAM, "bot token"),
        telegram_chat_id: row.telegram_chat_id.trim().to_owned(),
        telegram_message_thread_id: row.telegram_message_thread_id,
        whatsapp_enabled: row.whatsapp_enabled,
        whatsapp_gateway_url: row.whatsapp_gateway_url.trim().to_owned(),
        whatsapp_target: row.whatsapp_target.trim().to_owned(),
        whatsapp_api_key: decrypt_secret(&row.whatsapp_api_key_enc, CHANNEL_WHATSAPP, "api key"),
    })
}

fn decrypt_secret(encrypted: &str, channel: &str, field: &str) -> Option<String> {
    let encrypted = encrypted.trim();
    if encrypted.is_empty() {
        return None;
    }
    match crypt::decrypt_string(encrypted) {
        Ok(plain) if !plain.trim().is_empty() => Some(plain),
        Ok(_) => {
            tracing::warn!(channel, field, "stored notification channel secret is empty");
            None
        }
        Err(_) => {
            tracing::warn!(
                channel,
                field,
                "stored notification channel secret could not be decrypted"
            );
            None
        }
    }
}

/// Accepts only public HTTPS URLs without credentials, query strings, or fragments.
pub fn is_safe_public_https_url(raw: &str) -> bool {
    if raw.is_empty()
        || raw.chars().count() > 1000
        || raw != raw.trim()
        || raw
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return false;
    }
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" {
        return false;
    }
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    if url.query().is_some() || url.fragment().is_some() {
        return false;
    }
    if url.port() == Some(0) {
        return false;
    }
    match url.host() {
        Some(Host::Domain(domain)) => is_public_domain(domain),
        Some(Host::Ipv4(address)) => is_public_ipv4(address),
        Some(Host::Ipv6(address)) => is_public_ipv6(address),
        None => false,
    }
}

fn is_public_domain(domain: &str) -> bool {
    let domain = domain.trim_end_matches('.').to_ascii_lowercase();
    if domain.is_empty() || !domain.contains('.') {
        return false;
    }
    if domain == "localhost"
        || domain.ends_with(".localhost")
        || domain.ends_with(".local")
        || domain.ends_with(".internal")
    {
        return false;
    }
    true
}

fn is_public_ipv4(address: Ipv4Addr) -> bool {
    let [first, second, third, _] = address.octets();
    if first == 0 || first == 10 || first == 127 || first >= 224 {
        return false;
    }
    if first == 100 && (64..=127).contains(&second) {
        return false;
    }
    if first == 169 && second == 254 {
        return false;
    }
    if first == 172 && (16..=31).contains(&second) {
        return false;
    }
    if first == 192 && second == 168 {
        return false;
    }
    if first == 192 && second == 0 && matches!(third, 0 | 2) {
        return false;
    }
    if first == 198 && matches!(second, 18 | 19) {
        return false;
    }
    if first == 198 && second == 51 && third == 100 {
        return false;
    }
    if first == 203 && second == 0 && third == 113 {
        return false;
    }
    true
}

fn is_public_ipv6(address: Ipv6Addr) -> bool {
    if address.is_loopback() || address.is_unspecified() || address.is_multicast() {
        return false;
    }
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_public_ipv4(mapped);
    }
    let segments = address.segments();
    let first = segments[0];
    if (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80 || (first & 0xffc0) == 0xfec0 {
        return false;
    }
    if segments[..6].iter().all(|segment| *segment == 0) {
        let embedded = Ipv4Addr::new(
            (segments[6] >> 8) as u8,
            (segments[6] & 0xff) as u8,
            (segments[7] >> 8) as u8,
            (segments[7] & 0xff) as u8,
        );
        return is_public_ipv4(embedded);
    }
    true
}

pub fn format_channel_alert(
    title: &str,
    receipt_number: &str,
    submitted_at_text: &str,
    lines: &[String],
    link: Option<&str>,
    html: bool,
) -> String {
    let rows: Vec<String> = lines
        .iter()
        .take(MAX_ALERT_ROWS)
        .map(|line| truncate_chars(&line.replace(['\r', '\n'], " "), MAX_ALERT_ROW_CHARS))
        .collect();
    let rows_text = if rows.is_empty() {
        "-".to_owned()
    } else {
        rows.join("\n")
    };
    let title = title.trim();
    let receipt_number = receipt_number.trim();
    let submitted_at_text = submitted_at_text.trim();
    let link = link.map(str::trim).filter(|value| !value.is_empty());

    if html {
        let mut message = format!(
            "<b>Pengajuan baru:</b> {}\n<b>No. Tanda Terima:</b> {}\n<b>Waktu:</b> {}\n\n{}",
            message_templates::html_escape(title),
            message_templates::html_escape(receipt_number),
            message_templates::html_escape(submitted_at_text),
            message_templates::html_escape(&rows_text),
        );
        if let Some(link) = link {
            let escaped = message_templates::html_escape(link);
            message.push_str(&format!("\n\n<a href=\"{escaped}\">Lihat detail</a>"));
        }
        message
    } else {
        let mut message = format!(
            "Pengajuan baru: {title}\nNo. Tanda Terima: {receipt_number}\nWaktu: {submitted_at_text}\n\n{rows_text}"
        );
        if let Some(link) = link {
            message.push_str(&format!("\n\nLihat detail: {link}"));
        }
        message
    }
}

pub async fn send_telegram(token: &str, chat_id: &str, thread_id: Option<i64>, text: &str) -> Result<(), AppError> {
    let token = token.trim();
    let chat_id = chat_id.trim();
    if token.is_empty() || chat_id.is_empty() {
        return Err(channel_not_configured(CHANNEL_TELEGRAM));
    }

    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let mut payload = json!({
        "chat_id": chat_id,
        "text": text,
        "parse_mode": "HTML",
        "disable_web_page_preview": true,
    });
    if let Some(thread_id) = thread_id.filter(|value| *value > 0) {
        payload["message_thread_id"] = json!(thread_id);
    }

    let response = client::post(url)
        .timeout(10.seconds())
        .redact_url()
        .json(&payload)
        .await
        .map_err(|error| transport_error("Telegram", CHANNEL_TELEGRAM, &error))?;
    if response.successful() {
        return Ok(());
    }

    let status = response.status().as_u16();
    let body = sanitize_secrets(response.text().trim(), &[token]);
    let snippet = truncate_chars(&body, MAX_ERROR_BODY_CHARS);
    Err(AppError::ChannelDeliveryFailed(format_delivery_failure(
        "Telegram", status, &snippet,
    )))
}

pub async fn send_whatsapp(gateway_url: &str, api_key: Option<&str>, target: &str, text: &str) -> Result<(), AppError> {
    let gateway_url = gateway_url.trim();
    let target = target.trim();
    if target.is_empty() {
        return Err(channel_not_configured(CHANNEL_WHATSAPP));
    }
    if !is_safe_public_https_url(gateway_url) {
        return Err(AppError::Validation {
            field: "whatsapp_gateway_url",
            message: "whatsapp gateway url must be a safe public https url".to_owned(),
        });
    }

    let payload = json!({
        "target": target,
        "phone": target,
        "message": text,
        "text": text,
    });
    let api_key = api_key.map(str::trim).filter(|key| !key.is_empty());
    let mut request = client::post(gateway_url)
        .timeout(10.seconds())
        .redact_url()
        .json(&payload);
    if let Some(api_key) = api_key {
        request = request
            .header("Authorization", format!("Bearer {api_key}"))
            .header("X-API-Key", api_key);
    }

    let response = request
        .await
        .map_err(|error| transport_error("WhatsApp", CHANNEL_WHATSAPP, &error))?;
    if response.successful() {
        return Ok(());
    }

    let status = response.status().as_u16();
    let secrets: Vec<&str> = api_key.into_iter().collect();
    let body = sanitize_secrets(response.text().trim(), &secrets);
    let snippet = truncate_chars(&body, MAX_ERROR_BODY_CHARS);
    Err(AppError::ChannelDeliveryFailed(format_delivery_failure(
        "WhatsApp", status, &snippet,
    )))
}

pub async fn send_test_channel(auth: &AuthUser, channel: &str) -> Result<String, AppError> {
    if !auth.has_permission(PERM_SETTINGS) {
        return Err(AppError::Forbidden);
    }
    let channel = channel.trim().to_ascii_lowercase();
    if channel != CHANNEL_TELEGRAM && channel != CHANNEL_WHATSAPP {
        return Err(AppError::Validation {
            field: "channel",
            message: "unknown channel".to_owned(),
        });
    }

    let workspace_id = auth.workspace_id;
    let workspace = db::query!("SELECT name FROM workspaces WHERE id = {workspace_id}")
        .select_one_as::<WorkspaceNameRow>()
        .await?
        .ok_or(AppError::WorkspaceNotFound)?;
    let config = load_channel_settings(workspace_id).await?;
    let workspace_name = workspace.name.trim();

    if channel == CHANNEL_TELEGRAM {
        let Some(token) = config
            .telegram_bot_token
            .as_deref()
            .filter(|token| !token.trim().is_empty())
        else {
            return Err(channel_not_configured(CHANNEL_TELEGRAM));
        };
        if config.telegram_chat_id.trim().is_empty() {
            return Err(channel_not_configured(CHANNEL_TELEGRAM));
        }
        let text = format!("Tes notifikasi Telegram dari Nuralink ({workspace_name}).");
        let html_text = message_templates::html_escape(&text);
        send_telegram(
            token,
            &config.telegram_chat_id,
            config.telegram_message_thread_id,
            &html_text,
        )
        .await?;
        Ok("Pesan tes Telegram terkirim.".to_owned())
    } else {
        if config.whatsapp_gateway_url.trim().is_empty() || config.whatsapp_target.trim().is_empty() {
            return Err(channel_not_configured(CHANNEL_WHATSAPP));
        }
        let text = format!("Tes notifikasi WhatsApp dari Nuralink ({workspace_name}).");
        send_whatsapp(
            &config.whatsapp_gateway_url,
            config.whatsapp_api_key.as_deref(),
            &config.whatsapp_target,
            &text,
        )
        .await?;
        Ok("Pesan tes WhatsApp terkirim.".to_owned())
    }
}

pub async fn deliver_channel_alert(workspace_id: Uuid, channel: &str, text: &str) {
    let channel = channel.trim().to_ascii_lowercase();
    let config = match load_channel_settings(workspace_id).await {
        Ok(config) => config,
        Err(error) => {
            tracing::warn!(%error, %workspace_id, channel = %channel, "channel alert settings could not be loaded");
            return;
        }
    };

    let result = match channel.as_str() {
        CHANNEL_TELEGRAM => {
            if !config.telegram_enabled {
                return;
            }
            let Some(token) = config
                .telegram_bot_token
                .as_deref()
                .filter(|token| !token.trim().is_empty())
            else {
                return;
            };
            if config.telegram_chat_id.trim().is_empty() {
                return;
            }
            send_telegram(token, &config.telegram_chat_id, config.telegram_message_thread_id, text).await
        }
        CHANNEL_WHATSAPP => {
            if !config.whatsapp_enabled {
                return;
            }
            if config.whatsapp_gateway_url.trim().is_empty() || config.whatsapp_target.trim().is_empty() {
                return;
            }
            send_whatsapp(
                &config.whatsapp_gateway_url,
                config.whatsapp_api_key.as_deref(),
                &config.whatsapp_target,
                text,
            )
            .await
        }
        _ => return,
    };

    if let Err(error) = result {
        tracing::warn!(%error, %workspace_id, channel = %channel, "channel alert delivery failed");
    }
}

fn channel_not_configured(channel: &'static str) -> AppError {
    AppError::Validation {
        field: channel,
        message: "channel is not configured".to_owned(),
    }
}

fn transport_error(label: &str, channel: &'static str, error: &client::Error) -> AppError {
    tracing::warn!(channel, timeout = error.is_timeout(), "channel delivery request failed");
    let reason = if error.is_timeout() {
        "request timed out"
    } else {
        "request failed"
    };
    AppError::ChannelDeliveryFailed(format!("{label} delivery failed: {reason}"))
}

fn format_delivery_failure(label: &str, status: u16, snippet: &str) -> String {
    if snippet.is_empty() {
        format!("{label} delivery failed (status {status})")
    } else {
        format!("{label} delivery failed (status {status}): {snippet}")
    }
}

fn sanitize_secrets(detail: &str, secrets: &[&str]) -> String {
    let mut sanitized = detail.to_owned();
    for secret in secrets {
        let secret = secret.trim();
        if !secret.is_empty() {
            sanitized = sanitized.replace(secret, "[REDACTED]");
        }
    }
    sanitized
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }
    let keep = max_chars.saturating_sub(TRUNCATION_SUFFIX.len());
    let mut truncated: String = value.chars().take(keep).collect();
    truncated.push_str(TRUNCATION_SUFFIX);
    truncated
}
