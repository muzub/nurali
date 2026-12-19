use std::collections::{BTreeMap, HashMap, HashSet};

use laravel::db;
use laravel::str::Uuid;

use crate::auth::{AuthUser, PERM_SETTINGS};
use crate::dto::message_templates::{
    MessageTemplatesDocumentDto, SaveMessageTemplatesRequest, TemplateDto, TemplateGroupDto,
};
use crate::support::AppError;

pub const MAX_TEMPLATES: usize = 100;
pub const MAX_NAME_BYTES: usize = 100;
pub const MAX_BODY_BYTES: usize = 5000;
pub const MAX_SUBJECT_BYTES: usize = 200;
pub const TELEGRAM_MAX_CHARACTERS: usize = 4096;

const REPLY_FOOTER: &str = "\n\nGunakan tautan resmi dari petugas untuk membalas.";
const PERSONAL_LINK_FOOTER: &str = "\n\nJangan bagikan tautan pribadi ini kepada orang lain.";

struct GroupDefinition {
    id: &'static str,
    label: &'static str,
    channel: &'static str,
    selectable: bool,
    variables: &'static [&'static str],
    required: &'static [&'static str],
}

const GROUPS: &[GroupDefinition] = &[
    GroupDefinition {
        id: "discussion_reply",
        label: "Balasan diskusi",
        channel: "discussion",
        selectable: true,
        variables: &["receipt_number", "form_title", "officer_name", "status"],
        required: &[],
    },
    GroupDefinition {
        id: "officer_whatsapp",
        label: "WhatsApp petugas",
        channel: "whatsapp",
        selectable: true,
        variables: &[
            "officer_name",
            "form_title",
            "receipt_number",
            "status",
            "response_url",
            "message_body",
        ],
        required: &["response_url", "message_body"],
    },
    GroupDefinition {
        id: "respondent_whatsapp",
        label: "WhatsApp responden",
        channel: "whatsapp",
        selectable: true,
        variables: &[
            "respondent_name",
            "form_title",
            "receipt_number",
            "status",
            "officer_message",
            "reply_url",
        ],
        required: &["officer_message", "reply_url"],
    },
    GroupDefinition {
        id: "respondent_confirmation",
        label: "Konfirmasi responden",
        channel: "whatsapp",
        selectable: false,
        variables: &["respondent_name", "form_title", "receipt_number"],
        required: &["receipt_number"],
    },
    GroupDefinition {
        id: "officer_notification",
        label: "Notifikasi petugas",
        channel: "email",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        required: &["receipt_number", "response_details", "response_url"],
    },
    GroupDefinition {
        id: "channel_whatsapp",
        label: "WhatsApp kanal",
        channel: "whatsapp",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        required: &["receipt_number", "response_details", "response_url"],
    },
    GroupDefinition {
        id: "channel_telegram",
        label: "Telegram kanal",
        channel: "telegram",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "response_url",
        ],
        required: &["receipt_number", "response_details", "response_url"],
    },
    GroupDefinition {
        id: "respondent_receipt",
        label: "Tanda terima responden",
        channel: "email",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "submitted_at",
            "status",
            "response_details",
            "verify_url",
        ],
        required: &["receipt_number", "response_details", "verify_url"],
    },
    GroupDefinition {
        id: "draft_resume",
        label: "Lanjutkan draf",
        channel: "email",
        selectable: false,
        variables: &["form_title", "resume_url", "expires_at"],
        required: &["resume_url", "expires_at"],
    },
    GroupDefinition {
        id: "discussion_link",
        label: "Tautan diskusi",
        channel: "email",
        selectable: false,
        variables: &["form_title", "receipt_number", "status", "response_url", "expires_at"],
        required: &["response_url"],
    },
    GroupDefinition {
        id: "discussion_message",
        label: "Pesan diskusi",
        channel: "email",
        selectable: false,
        variables: &["form_title", "receipt_number", "author_name", "response_url"],
        required: &["response_url"],
    },
    GroupDefinition {
        id: "clarification_dispatched",
        label: "Klarifikasi dikirim",
        channel: "email",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "officer_name",
            "respondent_name",
            "respondent_phone",
            "officer_message",
            "response_url",
        ],
        required: &["receipt_number", "officer_message", "response_url"],
    },
    GroupDefinition {
        id: "clarification_replied",
        label: "Balasan klarifikasi",
        channel: "email",
        selectable: false,
        variables: &[
            "form_title",
            "receipt_number",
            "respondent_name",
            "reply_text",
            "file_count",
            "response_url",
        ],
        required: &["receipt_number", "reply_text", "response_url"],
    },
    GroupDefinition {
        id: "invitation",
        label: "Undangan workspace",
        channel: "email",
        selectable: false,
        variables: &[
            "workspace_name",
            "inviter_name",
            "role_name",
            "invite_url",
            "expires_at",
        ],
        required: &["invite_url", "expires_at"],
    },
];

pub fn catalog() -> Vec<TemplateGroupDto> {
    GROUPS
        .iter()
        .map(|group| TemplateGroupDto {
            id: group.id.to_owned(),
            label: group.label.to_owned(),
            channel: group.channel.to_owned(),
            selectable: group.selectable,
            variables: group.variables.iter().map(|value| (*value).to_owned()).collect(),
            required: group.required.iter().map(|value| (*value).to_owned()).collect(),
        })
        .collect()
}

fn find_group(id: &str) -> Option<&'static GroupDefinition> {
    GROUPS.iter().find(|group| group.id == id)
}

pub fn stock_templates() -> Vec<TemplateDto> {
    GROUPS
        .iter()
        .map(|group| {
            let (subject, body) = stock_content(group.id);
            TemplateDto {
                id: group.id.to_owned(),
                group: group.id.to_owned(),
                name: group.label.to_owned(),
                subject: subject.to_owned(),
                body: body.to_owned(),
            }
        })
        .collect()
}

fn stock_content(group_id: &str) -> (&'static str, &'static str) {
    match group_id {
        "discussion_reply" => (
            "",
            "Halo {{officer_name}},\n\nAda balasan baru pada diskusi formulir {{form_title}} ({{receipt_number}}) dengan status {{status}}.",
        ),
        "officer_whatsapp" => (
            "",
            "Halo {{officer_name}}, ada balasan untuk {{form_title}} ({{receipt_number}}) dengan status {{status}}:\n\n{{message_body}}\n\nBuka tanggapan: {{response_url}}",
        ),
        "respondent_whatsapp" => (
            "",
            "Halo {{respondent_name}}, ada pesan untuk {{form_title}} ({{receipt_number}}) dengan status {{status}}:\n\n{{officer_message}}\n\nBalas melalui tautan resmi: {{reply_url}}",
        ),
        "respondent_confirmation" => (
            "",
            "Terima kasih {{respondent_name}}. Pengajuan untuk {{form_title}} telah kami terima dengan nomor tanda terima {{receipt_number}}.",
        ),
        "officer_notification" => (
            "Notifikasi pengajuan baru: {{form_title}} (#{{receipt_number}})",
            "Halo petugas,\n\nPengajuan baru untuk {{form_title}} diterima pada {{submitted_at}} dengan status {{status}}.\nNomor tanda terima: {{receipt_number}}\n\nRincian jawaban:\n{{response_details}}\n\nBuka tanggapan: {{response_url}}",
        ),
        "channel_whatsapp" | "channel_telegram" => (
            "",
            "Pengajuan baru {{form_title}} (#{{receipt_number}}) pada {{submitted_at}} dengan status {{status}}.\n\n{{response_details}}\n\nTautan: {{response_url}}",
        ),
        "respondent_receipt" => (
            "Tanda terima pengajuan: {{form_title}} (#{{receipt_number}})",
            "Halo,\n\nTerima kasih telah mengirimkan {{form_title}}. Pengajuan diterima pada {{submitted_at}} dengan status {{status}}.\nNomor tanda terima: {{receipt_number}}\n\nRincian jawaban:\n{{response_details}}\n\nVerifikasi: {{verify_url}}",
        ),
        "draft_resume" => (
            "Lanjutkan draf: {{form_title}}",
            "Halo,\n\nDraf pengisian {{form_title}} belum selesai. Lanjutkan melalui tautan berikut sebelum {{expires_at}}:\n{{resume_url}}",
        ),
        "discussion_link" => (
            "Tautan diskusi: {{form_title}} (#{{receipt_number}})",
            "Halo,\n\nTautan diskusi untuk {{form_title}} (#{{receipt_number}}) dengan status {{status}} tersedia di:\n{{response_url}}\n\nTautan berlaku hingga {{expires_at}}.",
        ),
        "discussion_message" => (
            "Pesan diskusi baru: {{form_title}} (#{{receipt_number}})",
            "Halo,\n\n{{author_name}} menambahkan pesan pada diskusi {{form_title}} (#{{receipt_number}}).\n\nLihat diskusi: {{response_url}}",
        ),
        "clarification_dispatched" => (
            "Permintaan klarifikasi: {{form_title}} (#{{receipt_number}})",
            "Halo {{respondent_name}},\n\nPetugas {{officer_name}} mengirimkan permintaan klarifikasi untuk {{form_title}} (#{{receipt_number}}).\n\nPesan:\n{{officer_message}}\n\nKontak terdaftar: {{respondent_phone}}\n\nTanggapi melalui: {{response_url}}",
        ),
        "clarification_replied" => (
            "Balasan klarifikasi diterima: {{form_title}} (#{{receipt_number}})",
            "Halo,\n\nBalasan klarifikasi dari {{respondent_name}} untuk {{form_title}} (#{{receipt_number}}) telah diterima dengan {{file_count}} berkas.\n\nBalasan:\n{{reply_text}}\n\nLihat di: {{response_url}}",
        ),
        "invitation" => (
            "Undangan bergabung dengan {{workspace_name}}",
            "Halo,\n\n{{inviter_name}} mengundang Anda bergabung dengan workspace {{workspace_name}} sebagai {{role_name}}.\n\nAktifkan akun Anda melalui tautan berikut:\n{{invite_url}}\n\nUndangan berlaku sampai {{expires_at}}.\n\nJika Anda tidak merasa diundang, abaikan email ini.",
        ),
        _ => ("", ""),
    }
}

pub fn validate_document(templates: &[TemplateDto]) -> Result<(), AppError> {
    if templates.len() > MAX_TEMPLATES {
        return Err(invalid(format!(
            "template list may not contain more than {MAX_TEMPLATES} entries"
        )));
    }

    let mut seen_ids: HashSet<&str> = HashSet::new();
    let mut group_counts: HashMap<&str, usize> = HashMap::new();

    for template in templates {
        if !valid_id(&template.id) {
            return Err(invalid(format!("template id is invalid: {}", template.id)));
        }
        if !seen_ids.insert(template.id.as_str()) {
            return Err(invalid(format!("duplicate template id: {}", template.id)));
        }

        let group = find_group(&template.group)
            .ok_or_else(|| invalid(format!("unknown template group: {}", template.group)))?;
        if find_group(&template.id).is_some() && template.group != template.id {
            return Err(invalid(format!(
                "built-in template id cannot change group: {}",
                template.id
            )));
        }

        if template.name.trim().is_empty() {
            return Err(invalid(format!("template name is required: {}", template.id)));
        }
        if template.name.len() > MAX_NAME_BYTES {
            return Err(invalid(format!("template name is too long: {}", template.id)));
        }
        if template.body.trim().is_empty() {
            return Err(invalid(format!("template body is required: {}", template.id)));
        }
        if template.body.len() > MAX_BODY_BYTES {
            return Err(invalid(format!("template body is too long: {}", template.id)));
        }
        if template.subject.len() > MAX_SUBJECT_BYTES {
            return Err(invalid(format!("template subject is too long: {}", template.id)));
        }
        if template
            .subject
            .chars()
            .any(|character| character == '\r' || character == '\n')
        {
            return Err(invalid(format!(
                "template subject must not contain line breaks: {}",
                template.id
            )));
        }
        if group.channel == "email" {
            if template.subject.trim().is_empty() {
                return Err(invalid(format!("email template subject is required: {}", template.id)));
            }
        } else if !template.subject.is_empty() {
            return Err(invalid(format!(
                "non-email template subject must be empty: {}",
                template.id
            )));
        }
        if group.channel == "telegram" && template.body.chars().count() > TELEGRAM_MAX_CHARACTERS {
            return Err(invalid(format!(
                "telegram template body may not exceed {TELEGRAM_MAX_CHARACTERS} characters: {}",
                template.id
            )));
        }

        let subject_keys = extract_placeholders(&template.subject)?;
        let body_keys = extract_placeholders(&template.body)?;
        for key in subject_keys.iter().chain(body_keys.iter()) {
            if !group.variables.contains(&key.as_str()) {
                return Err(invalid(format!(
                    "template uses unknown variable {key}: {}",
                    template.id
                )));
            }
        }
        for required in group.required {
            if !body_keys.iter().any(|key| key == required) {
                return Err(invalid(format!(
                    "required variable {required} is missing from body: {}",
                    template.id
                )));
            }
        }

        if !group.selectable && template.id != group.id {
            return Err(invalid(format!(
                "automatic template group does not allow additional templates: {}",
                group.id
            )));
        }
        *group_counts.entry(group.id).or_insert(0) += 1;
    }

    for group in GROUPS {
        if group.selectable {
            continue;
        }
        let count = group_counts.get(group.id).copied().unwrap_or(0);
        if count != 1 {
            return Err(invalid(format!(
                "automatic template group requires exactly one template: {}",
                group.id
            )));
        }
    }

    Ok(())
}

fn invalid(message: impl Into<String>) -> AppError {
    AppError::InvalidRequest(message.into())
}

fn valid_id(id: &str) -> bool {
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn extract_placeholders(text: &str) -> Result<Vec<String>, AppError> {
    let mut keys = Vec::new();
    let mut rest = text;
    loop {
        let Some(start) = rest.find("{{") else {
            if rest.contains("}}") {
                return Err(invalid("template contains unmatched double braces"));
            }
            break;
        };
        if rest[..start].contains("}}") {
            return Err(invalid("template contains unmatched double braces"));
        }
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            return Err(invalid("template contains unmatched double braces"));
        };
        keys.push(after_open[..end].to_owned());
        rest = &after_open[end + 2..];
    }

    Ok(keys)
}

pub fn render_template(text: &str, values: &BTreeMap<String, String>) -> String {
    let mut rendered = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        rendered.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = after_open.find("}}") else {
            rendered.push_str(&rest[start..]);
            return rendered;
        };
        let key = &after_open[..end];
        if let Some(value) = values.get(key) {
            rendered.push_str(value);
        }
        rest = &after_open[end + 2..];
    }
    rendered.push_str(rest);
    rendered
}

pub fn render_subject(text: &str, values: &BTreeMap<String, String>) -> String {
    render_template(text, values)
        .chars()
        .map(|character| {
            if character == '\r' || character == '\n' {
                ' '
            } else {
                character
            }
        })
        .collect()
}

pub fn render_body(template_id: &str, text: &str, values: &BTreeMap<String, String>) -> String {
    let mut rendered = render_template(text, values);
    match template_id {
        "respondent_whatsapp" => rendered.push_str(REPLY_FOOTER),
        "discussion_link" | "discussion_message" | "draft_resume" | "invitation" => {
            rendered.push_str(PERSONAL_LINK_FOOTER);
        }
        _ => {}
    }
    rendered
}

pub fn html_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

pub fn render_email_html(rendered_body: &str) -> String {
    format!(
        "<div style=\"white-space:pre-wrap\">{}</div>",
        html_escape(rendered_body)
    )
}

pub fn render_telegram(template_body: &str, values: &BTreeMap<String, String>) -> Result<String, String> {
    let mut rendered = render_template(template_body, values);
    if rendered.chars().count() <= TELEGRAM_MAX_CHARACTERS {
        return Ok(rendered);
    }

    let url = values.get("response_url").cloned().unwrap_or_default();
    if url.chars().count() > TELEGRAM_MAX_CHARACTERS {
        return Err("telegram message too long".to_owned());
    }

    let token_count = template_body.matches("{{response_details}}").count();
    if token_count > 0 {
        let mut updated = values.clone();
        let details: Vec<char> = values
            .get("response_details")
            .map(|value| value.chars().collect())
            .unwrap_or_default();
        let overflow = rendered.chars().count() - TELEGRAM_MAX_CHARACTERS;
        let cut = overflow.div_ceil(token_count);
        let keep = details.len().saturating_sub(cut);
        let truncated = if keep > 0 {
            let mut value: String = details[..keep - 1].iter().collect();
            value.push('…');
            value
        } else {
            String::new()
        };
        updated.insert("response_details".to_owned(), truncated);
        rendered = render_template(template_body, &updated);
        if rendered.chars().count() <= TELEGRAM_MAX_CHARACTERS {
            return Ok(rendered);
        }
    }

    let reservation = if url.is_empty() {
        "\n…".to_owned()
    } else {
        format!("\n{url}\n…")
    };
    if reservation.chars().count() > TELEGRAM_MAX_CHARACTERS {
        return Ok(url);
    }

    let prefix_limit = TELEGRAM_MAX_CHARACTERS - reservation.chars().count();
    let prefix: String = rendered.chars().take(prefix_limit).collect();
    let prefix = prefix.trim_end();
    Ok(format!("{prefix}{reservation}"))
}

pub async fn load(auth: &AuthUser) -> Result<MessageTemplatesDocumentDto, AppError> {
    let workspace_id = auth.workspace_id;
    let stored: Option<String> = db::query!(
        "SELECT message_templates::text AS message_templates
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await
    .map_err(|_| AppError::TemplatesUnavailable)?;
    let raw = stored.ok_or(AppError::TemplatesUnavailable)?;
    let value: serde_json::Value = serde_json::from_str(&raw).map_err(|_| AppError::TemplatesUnavailable)?;
    let revision = value
        .get("revision")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let templates = if revision <= 0 {
        stock_templates()
    } else {
        let raw_templates = value.get("templates").cloned().ok_or(AppError::TemplatesUnavailable)?;
        serde_json::from_value::<Vec<TemplateDto>>(raw_templates).map_err(|_| AppError::TemplatesUnavailable)?
    };

    Ok(MessageTemplatesDocumentDto {
        revision,
        groups: catalog(),
        templates,
    })
}

/// Loads the workspace's saved email templates, falling back to the stock
/// templates when the workspace has not saved any or the stored document is
/// unreadable. Used by automatic email triggers, which must never fail on
/// template storage problems.
pub async fn templates_for_workspace(workspace_id: Uuid) -> Vec<TemplateDto> {
    let stored: Option<String> = match db::query!(
        "SELECT message_templates::text AS message_templates
         FROM workspaces
         WHERE id = {workspace_id}"
    )
    .select_one_as::<String>()
    .await
    {
        Ok(stored) => stored,
        Err(error) => {
            tracing::warn!(%error, "workspace message templates could not be loaded; using stock templates");
            return stock_templates();
        }
    };
    let Some(raw) = stored else {
        return stock_templates();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return stock_templates();
    };
    let revision = value
        .get("revision")
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
        .max(0);
    if revision <= 0 {
        return stock_templates();
    }
    let Some(raw_templates) = value.get("templates").cloned() else {
        return stock_templates();
    };
    match serde_json::from_value::<Vec<TemplateDto>>(raw_templates) {
        Ok(templates) if !templates.is_empty() => templates,
        _ => stock_templates(),
    }
}

pub fn ensure_save_permission(auth: &AuthUser) -> Result<(), AppError> {
    if auth.has_permission(PERM_SETTINGS) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

pub async fn save(
    auth: &AuthUser,
    request: SaveMessageTemplatesRequest,
) -> Result<MessageTemplatesDocumentDto, AppError> {
    ensure_save_permission(auth)?;
    if request.revision < 0 {
        return Err(AppError::InvalidRequest("revision must not be negative".to_owned()));
    }
    validate_document(&request.templates)?;

    let next_revision = request
        .revision
        .checked_add(1)
        .ok_or_else(|| AppError::InvalidRequest("revision is too large".to_owned()))?;
    let templates_json = serde_json::to_value(&request.templates).map_err(|_| AppError::TemplatesUnavailable)?;
    let document_json = serde_json::json!({
        "revision": next_revision,
        "templates": templates_json,
    });
    let workspace_id = auth.workspace_id;
    let expected_revision = request.revision;

    let affected = db::query!(
        "UPDATE workspaces
         SET message_templates = {document_json}, updated_at = clock_timestamp()
         WHERE id = {workspace_id}
           AND COALESCE((message_templates->>'revision')::bigint, 0) = {expected_revision}"
    )
    .update()
    .await
    .map_err(|_| AppError::TemplatesUnavailable)?;

    if affected == 0 {
        let existing: Option<Uuid> = db::query!("SELECT id FROM workspaces WHERE id = {workspace_id}")
            .select_one_as::<Uuid>()
            .await
            .map_err(|_| AppError::TemplatesUnavailable)?;
        return Err(if existing.is_some() {
            AppError::TemplatesNotSaved
        } else {
            AppError::TemplatesUnavailable
        });
    }

    Ok(MessageTemplatesDocumentDto {
        revision: next_revision,
        groups: catalog(),
        templates: request.templates,
    })
}
