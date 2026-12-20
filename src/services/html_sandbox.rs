use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Value, json};

use crate::auth::{AuthUser, PERM_CREATE, PERM_EDIT};
use crate::dto::html_sandbox::{HtmlFieldInfoDto, HtmlValidationResultDto, ValidateHtmlInput};
use crate::services::workspace_settings;
use crate::support::AppError;

const MAX_HTML_BYTES: usize = 512_000;
const MAX_FORM_FIELDS: usize = 100;
const REQUIRED_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'";
pub const SANDBOX_HTML_CSP: &str = "sandbox allow-scripts allow-forms; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; media-src data: blob:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'; frame-ancestors 'self'";
pub const MAX_UPLOAD_HTML_BYTES: usize = 500_000;

const BRIDGE_SCRIPT_TEMPLATE: &str = r#"<script data-tautan-bridge="1">(function(){
  var TOKEN = __TOKEN__;
  var FIELDS = __FIELDS__;
  var byName = {};
  for (var i = 0; i < FIELDS.length; i++) { byName[FIELDS[i].name] = FIELDS[i].id; }
  var SKIP_TYPES = { submit: 1, button: 1, reset: 1, image: 1 };
  var pending = false;
  function post(message) {
    message.token = TOKEN;
    try { window.parent.postMessage(message, '*'); } catch (error) {}
  }
  function randomId() {
    try {
      if (window.crypto && typeof window.crypto.randomUUID === 'function') { return window.crypto.randomUUID(); }
      if (window.crypto && typeof window.crypto.getRandomValues === 'function') {
        var bytes = new Uint8Array(16);
        window.crypto.getRandomValues(bytes);
        return Array.prototype.map.call(bytes, function (byte) { return ('0' + byte.toString(16)).slice(-2); }).join('');
      }
    } catch (error) {}
    return 'html-' + Date.now() + '-' + Math.random().toString(16).slice(2);
  }
  function controls() {
    return document.querySelectorAll('input, select, textarea');
  }
  function fieldIdFor(el, position) {
    if (el.tagName === 'INPUT' && SKIP_TYPES[(el.type || 'text').toLowerCase()]) { return null; }
    var name = (el.getAttribute('name') || '').trim();
    if (!name) { name = (el.getAttribute('id') || '').trim(); }
    if (!name) { name = 'field_' + (position + 1); }
    return byName.hasOwnProperty(name) ? byName[name] : null;
  }
  function collectValues() {
    var result = {};
    var checkboxes = {};
    var list = controls();
    var position = 0;
    for (var index = 0; index < list.length; index++) {
      var el = list[index];
      if (el.tagName === 'INPUT' && SKIP_TYPES[(el.type || 'text').toLowerCase()]) { continue; }
      var pos = position;
      position += 1;
      if (el.disabled) { continue; }
      var fieldId = fieldIdFor(el, pos);
      if (!fieldId) { continue; }
      var tag = el.tagName;
      var type = (el.type || '').toLowerCase();
      if (tag === 'INPUT' && type === 'file') {
        var names = Array.prototype.map.call(el.files || [], function (file) { return file.name; });
        if (names.length === 1) { result[fieldId] = names[0]; }
        else if (names.length > 1) { result[fieldId] = names; }
        continue;
      }
      if (tag === 'INPUT' && type === 'checkbox') {
        if (!checkboxes[fieldId]) { checkboxes[fieldId] = []; }
        if (el.checked) { checkboxes[fieldId].push(el.value); }
        continue;
      }
      if (tag === 'INPUT' && type === 'radio') {
        if (el.checked) { result[fieldId] = el.value; }
        continue;
      }
      if (tag === 'SELECT' && el.multiple) {
        result[fieldId] = Array.prototype.filter.call(el.options, function (option) { return option.selected; }).map(function (option) { return option.value; });
        continue;
      }
      if (tag === 'SELECT' || tag === 'TEXTAREA' || (tag === 'INPUT' && type !== 'file')) {
        result[fieldId] = el.value;
      }
    }
    Object.keys(checkboxes).forEach(function (fieldId) {
      if (checkboxes[fieldId].length > 0) { result[fieldId] = checkboxes[fieldId]; }
    });
    return result;
  }
  function applyValues(values) {
    if (!values || typeof values !== 'object') { return; }
    var list = controls();
    var position = 0;
    for (var index = 0; index < list.length; index++) {
      var el = list[index];
      if (el.tagName === 'INPUT' && SKIP_TYPES[(el.type || 'text').toLowerCase()]) { continue; }
      var pos = position;
      position += 1;
      var fieldId = fieldIdFor(el, pos);
      if (!fieldId || !Object.prototype.hasOwnProperty.call(values, fieldId)) { continue; }
      var value = values[fieldId];
      var tag = el.tagName;
      var type = (el.type || '').toLowerCase();
      if (tag === 'INPUT' && type === 'file') { continue; }
      if (tag === 'INPUT' && type === 'checkbox') {
        el.checked = Array.isArray(value) ? value.indexOf(el.value) >= 0 : String(value) === el.value;
        continue;
      }
      if (tag === 'INPUT' && type === 'radio') {
        el.checked = String(value) === el.value;
        continue;
      }
      if (tag === 'SELECT' && el.multiple) {
        var selected = Array.isArray(value) ? value : [value];
        for (var optionIndex = 0; optionIndex < el.options.length; optionIndex++) {
          el.options[optionIndex].selected = selected.indexOf(el.options[optionIndex].value) >= 0;
        }
        continue;
      }
      if (tag === 'SELECT' || tag === 'TEXTAREA' || tag === 'INPUT') {
        el.value = Array.isArray(value) ? (value.length > 0 ? String(value[0]) : '') : (value == null ? '' : String(value));
      }
    }
  }
  var lastHeight = -1;
  function reportHeight() {
    var height = Math.max(
      document.documentElement ? document.documentElement.scrollHeight : 0,
      document.body ? document.body.scrollHeight : 0
    );
    if (height > 0 && height !== lastHeight) {
      lastHeight = height;
      post({ type: 'tautan:height', height: height });
    }
  }
  var draftTimer = null;
  function scheduleDraft() {
    if (draftTimer) { clearTimeout(draftTimer); }
    draftTimer = setTimeout(function () {
      draftTimer = null;
      post({ type: 'tautan:draft', values: collectValues() });
    }, 250);
  }
  window.addEventListener('message', function (event) {
    var data = event.data;
    if (!data || typeof data !== 'object' || data.token !== TOKEN) { return; }
    if (data.type === 'tautan:restore') {
      applyValues(data.values || {});
      return;
    }
    if (data.type === 'tautan:result') {
      pending = false;
      try {
        window.dispatchEvent(new CustomEvent('tautan:result', {
          detail: { success: data.success === true, message: typeof data.message === 'string' ? data.message : '' }
        }));
      } catch (error) {}
    }
  });
  document.addEventListener('input', function () { scheduleDraft(); reportHeight(); }, true);
  document.addEventListener('change', function () { scheduleDraft(); reportHeight(); }, true);
  document.addEventListener('submit', function (event) {
    event.preventDefault();
    if (pending) { return; }
    pending = true;
    post({ type: 'tautan:submit', values: collectValues(), requestId: randomId() });
  }, true);
  function announceReady() {
    post({ type: 'tautan:ready' });
    reportHeight();
  }
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', announceReady);
  } else {
    announceReady();
  }
  window.addEventListener('load', reportHeight);
  window.addEventListener('resize', reportHeight);
  if (typeof ResizeObserver === 'function' && document.body) {
    try { new ResizeObserver(reportHeight).observe(document.body); } catch (error) {}
  }
})();</script>"#;

fn json_for_script<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "null".to_owned())
        .replace("</", "<\\/")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

pub fn bridge_token_is_valid(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 100
        && token
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

pub fn html_document(source: &str, fields: &[HtmlFieldInfoDto], bridge_token: Option<&str>) -> String {
    let Some(token) = bridge_token.filter(|value| bridge_token_is_valid(value)) else {
        return source.to_owned();
    };
    let compact_fields: Vec<Value> = fields
        .iter()
        .map(|field| {
            json!({
                "id": field.id,
                "name": field.name,
            })
        })
        .collect();
    let script = BRIDGE_SCRIPT_TEMPLATE
        .replace("__TOKEN__", &json_for_script(&token))
        .replace("__FIELDS__", &json_for_script(&compact_fields));
    let lower = source.to_ascii_lowercase();
    if let Some(position) = lower.rfind("</body>") {
        let mut document = String::with_capacity(source.len() + script.len());
        document.push_str(&source[..position]);
        document.push_str(&script);
        document.push_str(&source[position..]);
        document
    } else {
        format!("{source}{script}")
    }
}

#[derive(Debug, Clone)]
struct HtmlAttr {
    name: String,
    value: String,
}

#[derive(Debug, Clone)]
struct ParsedTag {
    name: String,
    attrs: Vec<HtmlAttr>,
    closing: bool,
    self_closing: bool,
}

fn is_tag_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic()
}

fn is_tag_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':')
}

fn decode_entities(raw: &str) -> String {
    raw.replace("&quot;", "\"")
        .replace("&#34;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn escape_attr(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut quote: Option<u8> = None;
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        match quote {
            Some(active) => {
                if byte == active {
                    quote = None;
                }
            }
            None => {
                if byte == b'"' || byte == b'\'' {
                    quote = Some(byte);
                } else if byte == b'>' {
                    return Some(index);
                }
            }
        }
        index += 1;
    }
    None
}

fn parse_tag(raw: &str) -> Option<ParsedTag> {
    let inner = raw.strip_prefix('<')?.strip_suffix('>')?;
    let bytes = inner.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index >= bytes.len() {
        return None;
    }
    if bytes[index] == b'/' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let start = index;
        while index < bytes.len() && is_tag_name_byte(bytes[index]) {
            index += 1;
        }
        if index == start {
            return None;
        }
        return Some(ParsedTag {
            name: inner[start..index].to_ascii_lowercase(),
            attrs: Vec::new(),
            closing: true,
            self_closing: false,
        });
    }
    if !is_tag_name_start(bytes[index]) {
        return None;
    }
    let start = index;
    while index < bytes.len() && is_tag_name_byte(bytes[index]) {
        index += 1;
    }
    let name = inner[start..index].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut self_closing = false;
    loop {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        if bytes[index] == b'/' {
            self_closing = true;
            index += 1;
            continue;
        }
        let attr_start = index;
        while index < bytes.len() && !bytes[index].is_ascii_whitespace() && !matches!(bytes[index], b'=' | b'/' | b'>')
        {
            index += 1;
        }
        if index == attr_start {
            index += 1;
            continue;
        }
        let attr_name = inner[attr_start..index].to_ascii_lowercase();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut value = String::new();
        if index < bytes.len() && bytes[index] == b'=' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && (bytes[index] == b'"' || bytes[index] == b'\'') {
                let quote = bytes[index];
                index += 1;
                let value_start = index;
                while index < bytes.len() && bytes[index] != quote {
                    index += 1;
                }
                value = decode_entities(&inner[value_start..index]);
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                let value_start = index;
                while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'>' {
                    index += 1;
                }
                value = decode_entities(&inner[value_start..index]);
            }
        }
        attrs.push(HtmlAttr { name: attr_name, value });
    }
    Some(ParsedTag {
        name,
        attrs,
        closing: false,
        self_closing,
    })
}

fn attr_value<'a>(attrs: &'a [HtmlAttr], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|attr| attr.name == name)
        .map(|attr| attr.value.as_str())
}

fn attr_value_trimmed_lower(attrs: &[HtmlAttr], name: &str) -> Option<String> {
    attr_value(attrs, name)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
}

fn skip_element(html: &str, from: usize, tag_name: &str) -> usize {
    if from >= html.len() {
        return html.len();
    }
    let lower = html[from..].to_ascii_lowercase();
    let needle = format!("</{tag_name}");
    let mut search_from = 0usize;
    while let Some(relative) = lower[search_from..].find(&needle) {
        let position = search_from + relative;
        let close_start = from + position;
        let after = close_start + needle.len();
        let bytes = html.as_bytes();
        if after >= bytes.len() || bytes[after].is_ascii_whitespace() || bytes[after] == b'>' {
            if let Some(gt) = find_tag_end(html, close_start) {
                return gt + 1;
            }
            return bytes.len();
        }
        search_from = position + 1;
    }
    from
}

fn render_form_tag(tag: &ParsedTag) -> String {
    let mut rendered = String::from("<form");
    for attr in &tag.attrs {
        if attr.name == "action" {
            continue;
        }
        rendered.push(' ');
        rendered.push_str(&attr.name);
        rendered.push_str("=\"");
        rendered.push_str(&escape_attr(&attr.value));
        rendered.push('"');
    }
    rendered.push_str(" action=\"about:blank\"");
    if tag.self_closing {
        rendered.push_str(" />");
    } else {
        rendered.push('>');
    }
    rendered
}

fn find_open_tag(lower: &str, html: &str, tag_name: &str) -> Option<usize> {
    let needle = format!("<{tag_name}");
    let mut search_from = 0usize;
    while let Some(relative) = lower[search_from..].find(&needle) {
        let start = search_from + relative;
        let after = start + needle.len();
        let bytes = html.as_bytes();
        if (after >= bytes.len() || bytes[after].is_ascii_whitespace() || bytes[after] == b'>' || bytes[after] == b'/')
            && let Some(gt) = find_tag_end(html, start)
        {
            return Some(gt + 1);
        }
        search_from = start + 1;
    }
    None
}

fn inject_metas_into_head(html: String, metas: &str, synthesize_head: bool) -> String {
    let lower = html.to_ascii_lowercase();
    if let Some(position) = find_open_tag(&lower, &html, "head") {
        let mut result = String::with_capacity(html.len() + metas.len());
        result.push_str(&html[..position]);
        result.push_str(metas);
        result.push_str(&html[position..]);
        return result;
    }
    if synthesize_head && let Some(position) = find_open_tag(&lower, &html, "html") {
        let mut result = String::with_capacity(html.len() + metas.len() + 15);
        result.push_str(&html[..position]);
        result.push_str("<head>");
        result.push_str(metas);
        result.push_str("</head>");
        result.push_str(&html[position..]);
        return result;
    }
    html
}

pub async fn validate_html_for_page_editor(
    auth: &AuthUser,
    input: &ValidateHtmlInput,
) -> Result<HtmlValidationResultDto, AppError> {
    workspace_settings::require_feature(auth.workspace_id, "pages").await?;
    if !(auth.has_permission(PERM_CREATE) || auth.has_permission(PERM_EDIT)) {
        return Err(AppError::Forbidden);
    }
    validate_html(input)
}

pub fn validate_html(input: &ValidateHtmlInput) -> Result<HtmlValidationResultDto, AppError> {
    let Some(html) = input.html.as_deref() else {
        return Err(AppError::InvalidPayload);
    };
    if html.len() > MAX_HTML_BYTES {
        return Err(AppError::HtmlTooLarge);
    }
    if html.trim().is_empty() {
        return Err(AppError::HtmlValidationFailed);
    }

    let bytes = html.as_bytes();
    let length = bytes.len();
    let mut sanitized = String::with_capacity(length + 320);
    let mut fields: Vec<HtmlFieldInfoDto> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut form_count: i64 = 0;
    let mut control_position: usize = 0;
    let mut has_html_tag = false;
    let mut index = 0usize;

    while index < length {
        if bytes[index] != b'<' {
            let next = html[index..].find('<').map(|offset| index + offset).unwrap_or(length);
            sanitized.push_str(&html[index..next]);
            index = next;
            continue;
        }
        if html[index..].starts_with("<!--") {
            if let Some(relative) = html[index + 4..].find("-->") {
                let end = index + 4 + relative + 3;
                sanitized.push_str(&html[index..end]);
                index = end;
            } else {
                sanitized.push_str(&html[index..]);
                index = length;
            }
            continue;
        }
        let Some(gt) = find_tag_end(html, index) else {
            sanitized.push_str(&html[index..]);
            index = length;
            continue;
        };
        let raw = &html[index..=gt];
        if html[index..].starts_with("<!") || html[index..].starts_with("<?") {
            sanitized.push_str(raw);
            index = gt + 1;
            continue;
        }
        let Some(tag) = parse_tag(raw) else {
            sanitized.push_str(raw);
            index = gt + 1;
            continue;
        };
        if tag.closing {
            sanitized.push_str(raw);
            index = gt + 1;
            continue;
        }
        if tag.name == "html" {
            has_html_tag = true;
        }
        match tag.name.as_str() {
            "base" | "embed" => {
                index = gt + 1;
            }
            "meta" => {
                if attr_value(&tag.attrs, "http-equiv").is_none() {
                    sanitized.push_str(raw);
                }
                index = gt + 1;
            }
            "object" | "iframe" => {
                index = skip_element(html, gt + 1, &tag.name);
            }
            "form" => {
                form_count += 1;
                sanitized.push_str(&render_form_tag(&tag));
                index = gt + 1;
            }
            "input" | "select" | "textarea" => {
                if tag.name == "input" {
                    let input_type = attr_value_trimmed_lower(&tag.attrs, "type").unwrap_or_else(|| "text".to_owned());
                    if matches!(input_type.as_str(), "submit" | "button" | "reset" | "image") {
                        sanitized.push_str(raw);
                        index = gt + 1;
                        continue;
                    }
                }
                let position = control_position;
                control_position += 1;
                let name_attr = attr_value(&tag.attrs, "name").map(str::trim).unwrap_or("");
                let id_attr = attr_value(&tag.attrs, "id").map(str::trim).unwrap_or("");
                let name = if !name_attr.is_empty() {
                    name_attr.to_owned()
                } else if !id_attr.is_empty() {
                    id_attr.to_owned()
                } else {
                    format!("field_{}", position + 1)
                };
                let lower_name = name.to_ascii_lowercase();
                if matches!(lower_name.as_str(), "__proto__" | "constructor" | "prototype") {
                    return Err(AppError::PrototypePollution);
                }
                if !seen_names.contains(&name) {
                    if fields.len() >= MAX_FORM_FIELDS {
                        return Err(AppError::TooManyHtmlFields);
                    }
                    let field_type = if tag.name == "input" {
                        attr_value_trimmed_lower(&tag.attrs, "type").unwrap_or_else(|| "text".to_owned())
                    } else {
                        tag.name.clone()
                    };
                    let required = tag.attrs.iter().any(|attr| attr.name == "required");
                    let sensitive = matches!(field_type.as_str(), "password" | "hidden")
                        || lower_name.contains("token")
                        || lower_name.contains("pin")
                        || lower_name.contains("secret")
                        || lower_name.contains("password");
                    let id = format!("html-{}", fields.len());
                    seen_names.insert(name.clone());
                    fields.push(HtmlFieldInfoDto {
                        id,
                        name,
                        field_type,
                        required,
                        sensitive,
                    });
                }
                sanitized.push_str(raw);
                index = gt + 1;
            }
            _ => {
                sanitized.push_str(raw);
                index = gt + 1;
            }
        }
    }

    let metas = format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{REQUIRED_CSP}\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
    );
    let lower_sanitized = sanitized.to_ascii_lowercase();
    let clean_html = if has_html_tag {
        inject_metas_into_head(sanitized, &metas, true)
    } else if find_open_tag(&lower_sanitized, &sanitized, "head").is_some() {
        let document = format!("<html>{sanitized}</html>");
        inject_metas_into_head(document, &metas, true)
    } else {
        let trimmed_start = sanitized.trim_start();
        let (prefix, body) = if trimmed_start.to_ascii_lowercase().starts_with("<!doctype") {
            let lead = sanitized.len() - trimmed_start.len();
            if let Some(gt) = find_tag_end(&sanitized, lead) {
                (sanitized[..=gt].to_owned(), sanitized[gt + 1..].to_owned())
            } else {
                (String::new(), sanitized.clone())
            }
        } else {
            (String::new(), sanitized.clone())
        };
        format!("{prefix}<html><head>{metas}</head><body>{body}</body></html>")
    };

    let has_inputs = !fields.is_empty() || form_count > 0;
    let size_bytes = clean_html.len() as i64;
    Ok(HtmlValidationResultDto {
        clean_html,
        fields,
        form_count,
        has_inputs,
        size_bytes,
        warnings: Vec::new(),
    })
}
