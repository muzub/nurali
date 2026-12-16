use std::collections::BTreeMap;

use crate::dto::documents::{DocumentBlockDto, DocumentTemplateDto, FieldRowDto};
use crate::services::reports;
use crate::support::AppError;

const XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const DEFAULT_FONT_FAMILY: &str = "Times New Roman";
const DEFAULT_FONT_SIZE_PT: i32 = 12;
const PREVIEW_BLANK_TOKEN: &str = "____________________";

/// Converts millimeters to WordprocessingML twips.
pub fn mm_to_twips(mm: f64) -> i64 {
    (56.7 * mm).round() as i64
}

fn is_valid_placeholder_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | ':' | '-'))
}

fn map_placeholders<F>(text: &str, mut resolve: F) -> String
where
    F: FnMut(&str) -> Option<String>,
{
    let mut output = String::with_capacity(text.len());
    let mut index = 0usize;
    while index < text.len() {
        let Some(offset) = text[index..].find('{') else {
            output.push_str(&text[index..]);
            break;
        };
        let start = index + offset;
        output.push_str(&text[index..start]);
        let rest = &text[start..];
        let (open_len, close, close_len) = if rest.starts_with("{{") {
            (2usize, "}}", 2usize)
        } else {
            (1usize, "}", 1usize)
        };
        let after_open = &rest[open_len..];
        if let Some(end) = after_open.find(close) {
            let key = after_open[..end].trim();
            let token_end = start + open_len + end + close_len;
            if is_valid_placeholder_key(key) {
                let original = &text[start..token_end];
                match resolve(key) {
                    Some(value) => output.push_str(&value),
                    None => output.push_str(original),
                }
                index = token_end;
                continue;
            }
        }
        output.push('{');
        index = start + 1;
    }
    output
}

/// Single-pass placeholder substitution for DOCX rendering.
pub fn docx_substitute_placeholders(text: &str, values: &BTreeMap<String, String>) -> String {
    map_placeholders(text, |key| {
        if let Some(value) = values.get(key) {
            return Some(value.clone());
        }
        if let Some(stripped) = key.strip_prefix("field:")
            && let Some(value) = values.get(stripped)
        {
            return Some(value.clone());
        }
        None
    })
}

fn is_disallowed_xml_char(character: char) -> bool {
    matches!(
        character as u32,
        0x0000..=0x0008 | 0x000B | 0x000C | 0x000E..=0x001F | 0xFFFE | 0xFFFF
    )
}

/// Removes XML-invalid control characters and escapes XML markup characters.
pub fn sanitize_xml_string(s: &str) -> String {
    let mut output = String::with_capacity(s.len());
    for character in s.chars() {
        if is_disallowed_xml_char(character) {
            continue;
        }
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&apos;"),
            other => output.push(other),
        }
    }
    output
}

fn fill_preview_tokens(text: &str, workspace_name: &str) -> String {
    map_placeholders(text, |key| {
        if key == "workspace_name" {
            Some(workspace_name.to_owned())
        } else {
            Some(PREVIEW_BLANK_TOKEN.to_owned())
        }
    })
}

fn transform_optional<F>(value: Option<String>, transform: &mut F) -> Option<String>
where
    F: FnMut(&str) -> String,
{
    value.map(|text| transform(&text))
}

fn transform_block_texts<F>(block: &DocumentBlockDto, transform: &mut F) -> DocumentBlockDto
where
    F: FnMut(&str) -> String,
{
    let mut out = block.clone();
    out.title = transform_optional(out.title.take(), transform);
    out.number_template = transform_optional(out.number_template.take(), transform);
    out.attachment_label = transform_optional(out.attachment_label.take(), transform);
    out.subject = transform_optional(out.subject.take(), transform);
    out.recipient_block = transform_optional(out.recipient_block.take(), transform);
    out.body = transform_optional(out.body.take(), transform);
    out.intro = transform_optional(out.intro.take(), transform);
    out.city_template = transform_optional(out.city_template.take(), transform);
    out.role_title = transform_optional(out.role_title.take(), transform);
    out.signer_name = transform_optional(out.signer_name.take(), transform);
    out.signer_nip = transform_optional(out.signer_nip.take(), transform);
    out.secondary_role_title = transform_optional(out.secondary_role_title.take(), transform);
    out.secondary_signer_name = transform_optional(out.secondary_signer_name.take(), transform);
    out.secondary_signer_nip = transform_optional(out.secondary_signer_nip.take(), transform);
    out.caption = transform_optional(out.caption.take(), transform);
    if let Some(rows) = out.rows.take() {
        out.rows = Some(
            rows.into_iter()
                .map(|mut row| {
                    row.label = transform(&row.label);
                    row.value_template = transform(&row.value_template);
                    row
                })
                .collect(),
        );
    }
    if let Some(columns) = out.columns.take() {
        out.columns = Some(columns.into_iter().map(|column| transform(&column)).collect());
    }
    if let Some(cells) = out.cells.take() {
        out.cells = Some(
            cells
                .into_iter()
                .map(|row| row.into_iter().map(|cell| transform(&cell)).collect())
                .collect(),
        );
    }
    if let Some(items) = out.items.take() {
        out.items = Some(items.into_iter().map(|item| transform(&item)).collect());
    }
    out
}

/// Prepares template blocks for a blank Word preview: all tokens become 20 underscores
/// except `workspace_name`, which is filled from the actor workspace.
pub fn prepare_preview_blocks(blocks: &[DocumentBlockDto], workspace_name: &str) -> Vec<DocumentBlockDto> {
    blocks
        .iter()
        .map(|block| {
            let mut transform = |text: &str| fill_preview_tokens(text, workspace_name);
            transform_block_texts(block, &mut transform)
        })
        .collect()
}

/// Sanitizes a filename component: lowercase ASCII alphanumerics with hyphen separators.
pub fn sanitize_docx_filename_component(raw: &str) -> String {
    let mut output = String::new();
    let mut pending_separator = false;
    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() {
            if pending_separator && !output.is_empty() {
                output.push('-');
            }
            pending_separator = false;
            output.push(character.to_ascii_lowercase());
        } else {
            pending_separator = true;
        }
    }
    if output.is_empty() {
        "document".to_owned()
    } else {
        output
    }
}

pub fn docx_issue_file_name(template_name: &str, receipt_number: &str) -> String {
    format!(
        "{}-{}.docx",
        sanitize_docx_filename_component(template_name),
        sanitize_docx_filename_component(receipt_number)
    )
}

pub fn docx_preview_file_name(template_name: &str) -> String {
    format!("{}_preview.docx", sanitize_docx_filename_component(template_name))
}

fn margin_twips(value: f64, fallback: f64) -> i64 {
    if value.is_finite() && value > 0.0 {
        mm_to_twips(value)
    } else {
        mm_to_twips(fallback)
    }
}

fn paragraph(align: Option<&str>, spacing: Option<&str>, runs: &str) -> String {
    let mut properties = String::new();
    if align.is_some() || spacing.is_some() {
        properties.push_str("<w:pPr>");
        if let Some(spacing) = spacing {
            properties.push_str(spacing);
        }
        if let Some(align) = align {
            properties.push_str(&format!("<w:jc w:val=\"{align}\"/>"));
        }
        properties.push_str("</w:pPr>");
    }
    format!("<w:p>{properties}{runs}</w:p>")
}

fn page_break_xml() -> String {
    "<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>".to_owned()
}

fn equal_widths(total: i64, count: usize) -> Vec<i64> {
    if count == 0 {
        return Vec::new();
    }
    let count_i64 = i64::try_from(count).unwrap_or(1).max(1);
    let base = (total / count_i64).max(1);
    let mut widths = vec![base; count];
    if let Some(last) = widths.last_mut() {
        *last += total - base * count_i64;
    }
    widths
}

fn filled_or<'a>(value: Option<&'a str>, fallback: &'a str) -> &'a str {
    match value {
        Some(raw) if !raw.trim().is_empty() => raw,
        _ => fallback,
    }
}

fn format_nip(nip: &str) -> String {
    let trimmed = nip.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let mut chars = trimmed.chars();
    let prefix = chars
        .next()
        .is_some_and(|character| character.eq_ignore_ascii_case(&'n'))
        && chars
            .next()
            .is_some_and(|character| character.eq_ignore_ascii_case(&'i'))
        && chars
            .next()
            .is_some_and(|character| character.eq_ignore_ascii_case(&'p'))
        && chars
            .next()
            .is_none_or(|character| !character.is_alphanumeric() && character != '_');
    if prefix {
        trimmed.to_owned()
    } else {
        format!("NIP. {trimmed}")
    }
}

struct DocxRenderContext<'a> {
    font_family: String,
    base_size: i32,
    content_width: i64,
    variables: &'a BTreeMap<String, String>,
}

impl DocxRenderContext<'_> {
    fn run_properties(&self, size: i32, bold: bool, underline: bool) -> String {
        let font = sanitize_xml_string(&self.font_family);
        let mut output = format!("<w:rPr><w:rFonts w:ascii=\"{font}\" w:hAnsi=\"{font}\" w:cs=\"{font}\"/>");
        if bold {
            output.push_str("<w:b/><w:bCs/>");
        }
        output.push_str(&format!("<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"));
        if underline {
            output.push_str("<w:u w:val=\"single\"/>");
        }
        output.push_str("</w:rPr>");
        output
    }

    fn run(&self, text: &str, bold: bool, underline: bool, size: i32) -> String {
        format!(
            "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
            self.run_properties(size, bold, underline),
            sanitize_xml_string(text)
        )
    }

    fn paragraph_styled(&self, text: &str, align: &str, bold: bool, underline: bool, size: i32) -> String {
        let run = self.run(text, bold, underline, size);
        paragraph(Some(align), None, &run)
    }

    fn text_paragraph(&self, text: &str, align: &str) -> String {
        self.paragraph_styled(text, align, false, false, self.base_size)
    }

    fn variable(&self, key: &str) -> &str {
        self.variables.get(key).map(String::as_str).unwrap_or("")
    }

    fn table_xml(&self, rows: &[Vec<String>], widths: &[i64], borders: bool) -> String {
        let total_width: i64 = widths.iter().sum();
        let mut xml = String::from("<w:tbl><w:tblPr>");
        xml.push_str(&format!("<w:tblW w:w=\"{total_width}\" w:type=\"dxa\"/>"));
        if borders {
            xml.push_str("<w:tblBorders>");
            for edge in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                xml.push_str(&format!(
                    "<w:{edge} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>"
                ));
            }
            xml.push_str("</w:tblBorders>");
        }
        xml.push_str("<w:tblLayout w:type=\"fixed\"/></w:tblPr><w:tblGrid>");
        for width in widths {
            xml.push_str(&format!("<w:gridCol w:w=\"{width}\"/>"));
        }
        xml.push_str("</w:tblGrid>");
        for row in rows {
            xml.push_str("<w:tr>");
            for (index, width) in widths.iter().enumerate() {
                xml.push_str("<w:tc><w:tcPr>");
                xml.push_str(&format!("<w:tcW w:w=\"{width}\" w:type=\"dxa\"/>"));
                if borders {
                    xml.push_str("<w:tcBorders>");
                    for edge in ["top", "left", "bottom", "right"] {
                        xml.push_str(&format!(
                            "<w:{edge} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>"
                        ));
                    }
                    xml.push_str("</w:tcBorders>");
                }
                xml.push_str("</w:tcPr>");
                match row.get(index) {
                    Some(content) if !content.is_empty() => xml.push_str(content),
                    _ => xml.push_str(&self.text_paragraph("", "left")),
                }
                xml.push_str("</w:tc>");
            }
            xml.push_str("</w:tr>");
        }
        xml.push_str("</w:tbl>");
        xml
    }

    fn render_block(&self, block: &DocumentBlockDto) -> String {
        match block.block_type.trim() {
            "title_number" => self.render_title_number(block),
            "letter_meta" => self.render_letter_meta(block),
            "paragraph" => self.render_paragraph(block),
            "grid_table" => self.render_grid_table(block),
            "field_table" => self.render_field_table(block),
            "signature" => self.render_signature(block),
            "image" => self.render_image(block),
            "tembusan" => self.render_tembusan(block),
            "spacer" => self.render_spacer(block),
            _ => String::new(),
        }
    }

    fn render_title_number(&self, block: &DocumentBlockDto) -> String {
        let title = block.title.as_deref().unwrap_or("").trim();
        let number = filled_or(block.number_template.as_deref(), self.variable("letter_number")).trim();
        let attachment = block.attachment_label.as_deref().unwrap_or("").trim();
        if title.is_empty() && number.is_empty() && attachment.is_empty() {
            return String::new();
        }
        let mut output = String::new();
        if !title.is_empty() {
            output.push_str(&self.paragraph_styled(
                &title.to_uppercase(),
                "center",
                true,
                false,
                self.base_size.saturating_add(4),
            ));
        }
        if !number.is_empty() {
            output.push_str(&self.paragraph_styled(number, "center", true, false, self.base_size));
        }
        if !attachment.is_empty() {
            output.push_str(&self.paragraph_styled(
                attachment,
                "center",
                false,
                false,
                self.base_size.saturating_sub(2).max(2),
            ));
        }
        output
    }

    fn render_letter_meta(&self, block: &DocumentBlockDto) -> String {
        let subject = block.subject.as_deref().unwrap_or("").trim();
        let recipient = block.recipient_block.as_deref().unwrap_or("").trim();
        let city = self.variable("issue_city").trim();
        let date = self.variable("letter_date").trim();
        let date_line = [city, date]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let show_date = block.show_date_right == Some(true) && !date_line.is_empty();
        if subject.is_empty() && recipient.is_empty() && !show_date {
            return String::new();
        }
        let mut output = String::new();
        if !subject.is_empty() {
            let label = self.run("Perihal: ", true, false, self.base_size);
            let value = self.run(subject, false, false, self.base_size);
            output.push_str(&paragraph(Some("left"), None, &format!("{label}{value}")));
        }
        if !recipient.is_empty() {
            output.push_str(&self.text_paragraph(recipient, "left"));
        }
        if show_date {
            output.push_str(&self.text_paragraph(&date_line, "right"));
        }
        output
    }

    fn render_paragraph(&self, block: &DocumentBlockDto) -> String {
        let body = block.body.as_deref().unwrap_or("");
        if body.trim().is_empty() {
            return String::new();
        }
        let align = match block
            .align
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "left" => "left",
            "right" => "right",
            "center" => "center",
            _ => "both",
        };
        self.text_paragraph(body, align)
    }

    fn render_grid_table(&self, block: &DocumentBlockDto) -> String {
        let columns = block.columns.as_deref().unwrap_or(&[]);
        let cells = block.cells.as_deref().unwrap_or(&[]);
        if columns.is_empty() && cells.is_empty() {
            return String::new();
        }
        let column_count = if columns.is_empty() {
            cells.first().map(Vec::len).unwrap_or(0)
        } else {
            columns.len()
        };
        if column_count == 0 {
            return String::new();
        }
        let mut rows: Vec<Vec<String>> = Vec::new();
        if !columns.is_empty() {
            rows.push(
                columns
                    .iter()
                    .map(|column| self.paragraph_styled(column, "left", true, false, self.base_size))
                    .collect(),
            );
        }
        for row in cells {
            let mut rendered_row = Vec::with_capacity(column_count);
            for index in 0..column_count {
                let cell = row.get(index).map(String::as_str).unwrap_or("");
                rendered_row.push(self.text_paragraph(cell, "left"));
            }
            rows.push(rendered_row);
        }
        let widths = equal_widths(self.content_width, column_count);
        self.table_xml(&rows, &widths, true)
    }

    fn render_field_table(&self, block: &DocumentBlockDto) -> String {
        let intro = block.intro.as_deref().unwrap_or("").trim();
        let rows: Vec<&FieldRowDto> = block
            .rows
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|row| !row.label.trim().is_empty() || !row.value_template.trim().is_empty())
            .collect();
        if intro.is_empty() && rows.is_empty() {
            return String::new();
        }
        let mut output = String::new();
        if !intro.is_empty() {
            output.push_str(&self.text_paragraph(intro, "left"));
        }
        if !rows.is_empty() {
            let table_rows: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    vec![
                        self.paragraph_styled(&row.label, "left", true, false, self.base_size),
                        self.text_paragraph(&row.value_template, "left"),
                    ]
                })
                .collect();
            let label_width = (self.content_width * 34 / 100).max(100);
            let value_width = (self.content_width - label_width).max(100);
            output.push_str(&self.table_xml(&table_rows, &[label_width, value_width], true));
        }
        output
    }

    fn signature_column_xml(
        &self,
        role_title: &str,
        signer_name: &str,
        signer_nip: &str,
        has_image: bool,
        align: &str,
    ) -> String {
        let has_content =
            !role_title.trim().is_empty() || !signer_name.trim().is_empty() || !signer_nip.trim().is_empty();
        if !has_content {
            return String::new();
        }
        let mut output = String::new();
        if !role_title.trim().is_empty() {
            output.push_str(&self.text_paragraph(role_title, align));
        }
        let space_mm = if has_image { 20.0 } else { 18.0 };
        let spacing = format!(
            "<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{}\" w:lineRule=\"exact\"/>",
            mm_to_twips(space_mm)
        );
        output.push_str(&paragraph(Some(align), Some(&spacing), ""));
        if !signer_name.trim().is_empty() {
            output.push_str(&self.paragraph_styled(signer_name, align, true, true, self.base_size));
        }
        let nip = format_nip(signer_nip);
        if !nip.is_empty() {
            output.push_str(&self.paragraph_styled(&nip, align, false, false, self.base_size.saturating_sub(2).max(2)));
        }
        output
    }

    fn render_signature(&self, block: &DocumentBlockDto) -> String {
        let layout = block.layout.as_deref().unwrap_or("").trim();
        let layout = match layout {
            "left" => "left",
            "dual" => "dual",
            _ => "right",
        };
        let role_title = filled_or(block.role_title.as_deref(), self.variable("signer_title"));
        let signer_name = filled_or(block.signer_name.as_deref(), self.variable("signer_name"));
        let signer_nip = filled_or(block.signer_nip.as_deref(), self.variable("signer_nip"));
        let has_image = block
            .signature_image_asset_id
            .as_deref()
            .is_some_and(|value| !value.trim().is_empty());
        let city = filled_or(block.city_template.as_deref(), self.variable("issue_city"));
        let date = self.variable("letter_date").trim();
        let date_line = [city.trim(), date]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let show_date = block.omit_signature_date != Some(true) && !date_line.is_empty();

        if layout == "dual" {
            let second_role = block.secondary_role_title.as_deref().unwrap_or("");
            let second_name = block.secondary_signer_name.as_deref().unwrap_or("");
            let second_nip = block.secondary_signer_nip.as_deref().unwrap_or("");
            let second_has_image = !second_name.trim().is_empty() && has_image;
            if role_title.trim().is_empty()
                && signer_name.trim().is_empty()
                && signer_nip.trim().is_empty()
                && second_role.trim().is_empty()
                && second_name.trim().is_empty()
                && second_nip.trim().is_empty()
            {
                return String::new();
            }
            let mut output = String::new();
            if show_date {
                output.push_str(&self.text_paragraph(&date_line, "right"));
            }
            let left = self.signature_column_xml(role_title, signer_name, signer_nip, has_image, "left");
            let right = self.signature_column_xml(second_role, second_name, second_nip, second_has_image, "left");
            let widths = equal_widths(self.content_width, 2);
            output.push_str(&self.table_xml(&[vec![left, right]], &widths, false));
            return output;
        }

        if role_title.trim().is_empty() && signer_name.trim().is_empty() && signer_nip.trim().is_empty() && !show_date {
            return String::new();
        }
        let align = if layout == "left" { "left" } else { "right" };
        let mut output = String::new();
        if show_date {
            output.push_str(&self.text_paragraph(&date_line, align));
        }
        output.push_str(&self.signature_column_xml(role_title, signer_name, signer_nip, has_image, align));
        output
    }

    fn render_image(&self, block: &DocumentBlockDto) -> String {
        let align = match block
            .align
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "left" => "left",
            "right" => "right",
            _ => "center",
        };
        let caption = block.caption.as_deref().unwrap_or("").trim();
        let placeholder = if caption.is_empty() {
            "[Gambar]".to_owned()
        } else {
            format!("[Gambar: {caption}]")
        };
        self.text_paragraph(&placeholder, align)
    }

    fn render_tembusan(&self, block: &DocumentBlockDto) -> String {
        let items: Vec<&str> = block
            .items
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|item| item.trim())
            .filter(|item| !item.is_empty())
            .collect();
        if items.is_empty() {
            return String::new();
        }
        let size = self.base_size.saturating_sub(2).max(2);
        let mut output = self.paragraph_styled("Tembusan:", "left", true, false, size);
        for (index, item) in items.iter().enumerate() {
            let line = format!("{}. {item}", index + 1);
            output.push_str(&self.paragraph_styled(&line, "left", false, false, size));
        }
        output
    }

    fn render_spacer(&self, block: &DocumentBlockDto) -> String {
        let size_mm = block
            .size_mm
            .filter(|value| value.is_finite())
            .map(|value| value.clamp(2.0, 60.0))
            .unwrap_or(8.0);
        let spacing = format!(
            "<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"{}\" w:lineRule=\"exact\"/>",
            mm_to_twips(size_mm).max(1)
        );
        paragraph(None, Some(&spacing), "")
    }
}

/// Renders a deterministic, minimal WordprocessingML document packaged as a DOCX archive.
pub fn render_docx(
    template: &DocumentTemplateDto,
    rendered_blocks: &[DocumentBlockDto],
    variables: &BTreeMap<String, String>,
) -> Result<Vec<u8>, AppError> {
    render_docx_inner(template, rendered_blocks, variables, true)
}

/// Renders a DOCX from blocks whose placeholders were already resolved.
///
/// Used by issuance and template previews so a second substitution pass cannot
/// expand tokens that were literal values in the caller's variables.
pub fn render_prepared_docx(
    template: &DocumentTemplateDto,
    rendered_blocks: &[DocumentBlockDto],
    variables: &BTreeMap<String, String>,
) -> Result<Vec<u8>, AppError> {
    render_docx_inner(template, rendered_blocks, variables, false)
}

fn render_docx_inner(
    template: &DocumentTemplateDto,
    rendered_blocks: &[DocumentBlockDto],
    variables: &BTreeMap<String, String>,
    substitute_blocks: bool,
) -> Result<Vec<u8>, AppError> {
    let is_f4 = template.page_size.trim().eq_ignore_ascii_case("F4");
    let (page_width, page_height) = if is_f4 {
        (12240_i64, 18720_i64)
    } else {
        (11906_i64, 16838_i64)
    };
    let margins = &template.margins_mm;
    let margin_top = margin_twips(margins.top, 20.0);
    let margin_right = margin_twips(margins.right, 20.0);
    let margin_bottom = margin_twips(margins.bottom, 20.0);
    let margin_left = margin_twips(margins.left, 25.0);
    let font_family = {
        let trimmed = template.font_family.trim();
        if trimmed.is_empty() {
            DEFAULT_FONT_FAMILY.to_owned()
        } else {
            trimmed.to_owned()
        }
    };
    let font_pt = if template.font_size_pt > 0 {
        template.font_size_pt
    } else {
        DEFAULT_FONT_SIZE_PT
    };
    let base_size = font_pt.saturating_mul(2);
    let content_width = (page_width - margin_left - margin_right).max(1000);
    let context = DocxRenderContext {
        font_family: font_family.clone(),
        base_size,
        content_width,
        variables,
    };

    let mut body = String::new();
    for (index, block) in rendered_blocks.iter().enumerate() {
        let substituted = if substitute_blocks {
            let mut substitute = |text: &str| docx_substitute_placeholders(text, variables);
            transform_block_texts(block, &mut substitute)
        } else {
            block.clone()
        };
        let content = context.render_block(&substituted);
        if content.is_empty() {
            continue;
        }
        if index > 0 && substituted.start_new_page == Some(true) {
            body.push_str(&page_break_xml());
        }
        body.push_str(&content);
    }

    let escaped_font = sanitize_xml_string(&font_family);
    let content_types = format!(
        "{XML_DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/></Types>"
    );
    let root_rels = format!(
        "{XML_DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    let document_rels = format!(
        "{XML_DECL}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>"
    );
    let styles = format!(
        "{XML_DECL}<w:styles xmlns:w=\"{WORD_NS}\"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"{escaped_font}\" w:hAnsi=\"{escaped_font}\" w:cs=\"{escaped_font}\"/><w:sz w:val=\"{base_size}\"/><w:szCs w:val=\"{base_size}\"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style></w:styles>"
    );
    let document = format!(
        "{XML_DECL}<w:document xmlns:w=\"{WORD_NS}\"><w:body>{body}<w:sectPr><w:pgSz w:w=\"{page_width}\" w:h=\"{page_height}\"/><w:pgMar w:top=\"{margin_top}\" w:right=\"{margin_right}\" w:bottom=\"{margin_bottom}\" w:left=\"{margin_left}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let entries: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", content_types.into_bytes()),
        ("_rels/.rels", root_rels.into_bytes()),
        ("word/document.xml", document.into_bytes()),
        ("word/_rels/document.xml.rels", document_rels.into_bytes()),
        ("word/styles.xml", styles.into_bytes()),
    ];
    Ok(reports::build_zip(&entries))
}
