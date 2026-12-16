mod support;

use std::collections::BTreeMap;

use app::dto::documents::{DocumentBlockDto, DocumentTemplateDto, DocumentTemplateInput, FieldRowDto};
use app::services::document_issuance::{docx_substitute_placeholders, mm_to_twips, render_docx, sanitize_xml_string};
use app::services::{document_docx, documents};
use laravel::str::Uuid;
use serde_json::{Value, json};
use support::zip_stored_entries;

fn normalize_template(body: Value) -> DocumentTemplateDto {
    let input: DocumentTemplateInput = serde_json::from_value(body).expect("valid template input");
    documents::normalize_and_validate_template(input, &documents::default_settings(), Uuid::nil(), &[])
        .expect("template passes validation")
}

fn values(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

fn assert_well_formed_xml(xml: &str) {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = xml.trim();
    if rest.starts_with("<?xml") {
        let end = rest.find("?>").expect("xml declaration closes");
        rest = &rest[end + 2..];
    }
    let mut cursor = 0usize;
    while let Some(offset) = rest[cursor..].find('<') {
        let start = cursor + offset;
        let tail = &rest[start..];
        assert!(!tail.starts_with("<!"), "unexpected declaration in XML: {tail}");
        let end = tail.find('>').expect("tag closes");
        let tag = &tail[1..end];
        cursor = start + end + 1;
        if let Some(closing) = tag.strip_prefix('/') {
            let opened = stack
                .pop()
                .unwrap_or_else(|| panic!("unexpected closing tag {closing}"));
            assert_eq!(opened, closing, "mismatched XML closing tag");
        } else if !tag.ends_with('/') {
            let name = tag.split_whitespace().next().expect("tag has a name");
            assert!(!name.is_empty(), "empty XML tag name");
            stack.push(name.to_owned());
        }
    }
    assert!(stack.is_empty(), "unclosed XML tags: {stack:?}");
}

fn render(
    template: &DocumentTemplateDto,
    variables: &BTreeMap<String, String>,
) -> (Vec<u8>, BTreeMap<String, Vec<u8>>, String) {
    let bytes = render_docx(template, &template.blocks, variables).expect("docx renders");
    assert!(
        bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]),
        "docx archive starts with local file header magic"
    );
    let entries = zip_stored_entries(&bytes);
    for name in ["[Content_Types].xml", "_rels/.rels", "word/document.xml"] {
        assert!(entries.contains_key(name), "missing archive entry {name}");
    }
    for (name, data) in &entries {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let xml = String::from_utf8(data.clone()).expect("XML entry is UTF-8");
            assert_well_formed_xml(&xml);
        }
    }
    let document = String::from_utf8(entries["word/document.xml"].clone()).expect("document XML is UTF-8");
    (bytes, entries, document)
}

#[laravel::test]
fn docx_margin_conversion_and_placeholder_substitution_follow_fixtures() {
    // Fixture DOCUMENT-RENDERING-001.
    assert_eq!(mm_to_twips(20.0), 1134);
    assert_eq!(app::services::document_issuance::mm_to_twips(20.0), 1134);
    assert_eq!(mm_to_twips(25.0), 1418);
    assert_eq!(mm_to_twips(0.0), 0);
    assert_eq!(mm_to_twips(20.5), 1162);
    assert_eq!(mm_to_twips(10.0), 567);

    // Fixture DOCUMENT-RENDERING-002: field alias resolves to the base key.
    assert_eq!(
        docx_substitute_placeholders("{{field:x}}", &values(&[("x", "Alpha")])),
        "Alpha"
    );
    assert_eq!(
        docx_substitute_placeholders("{{field:x}}", &values(&[("field:x", "Alpha")])),
        "Alpha"
    );
    // Fixture DOCUMENT-RENDERING-003: missing keys stay intact.
    assert_eq!(
        docx_substitute_placeholders("{{missing}}", &BTreeMap::new()),
        "{{missing}}"
    );
    assert_eq!(
        docx_substitute_placeholders("Hi {{missing}}!", &BTreeMap::new()),
        "Hi {{missing}}!"
    );

    let vars = values(&[("x", "Alpha"), ("field:x", "Exact"), ("a.b-c_d:1", "Dotted")]);
    // Exact key wins over stripped field prefix.
    assert_eq!(docx_substitute_placeholders("{{field:x}}", &vars), "Exact");
    assert_eq!(docx_substitute_placeholders("{{ x }}", &vars), "Alpha");
    assert_eq!(docx_substitute_placeholders("{x}", &vars), "Alpha");
    assert_eq!(docx_substitute_placeholders("{{   x   }}", &vars), "Alpha");
    assert_eq!(
        docx_substitute_placeholders("{{field:x}}", &values(&[("x", "Alpha")])),
        "Alpha"
    );
    assert_eq!(docx_substitute_placeholders("{{a.b-c_d:1}}", &vars), "Dotted");
    assert_eq!(
        docx_substitute_placeholders("{{field:missing}}", &values(&[("x", "Alpha")])),
        "{{field:missing}}"
    );
    // Invalid placeholder keys are preserved.
    assert_eq!(docx_substitute_placeholders("{{bad key}}", &vars), "{{bad key}}");
    assert_eq!(docx_substitute_placeholders("{}", &vars), "{}");

    // Single pass: values containing tokens are never expanded again.
    let nested = values(&[("a", "{{b}}"), ("b", "Beta")]);
    assert_eq!(docx_substitute_placeholders("{{a}}", &nested), "{{b}}");
    assert_eq!(docx_substitute_placeholders("x {{a}} y", &nested), "x {{b}} y");
}

#[laravel::test]
fn docx_xml_sanitization_strips_invalid_controls_and_escapes_markup() {
    assert_eq!(
        sanitize_xml_string("\u{0000}A\u{0001}\u{0008}\u{000B}\u{000C}\u{000E}\u{001F}\u{FFFE}\u{FFFF}B"),
        "AB"
    );
    assert_eq!(sanitize_xml_string("tab\tline\ncarriage\r"), "tab\tline\ncarriage\r");
    assert_eq!(sanitize_xml_string("& < > \" '"), "&amp; &lt; &gt; &quot; &apos;");
    assert_eq!(sanitize_xml_string("é & <é> \u{0007}ok"), "é &amp; &lt;é&gt; ok");
}

#[laravel::test]
fn docx_render_package_page_setup_fonts_and_page_breaks_follow_template() {
    let a4 = normalize_template(json!({
        "name": "A4 Document",
        "blocks": [{ "type": "paragraph", "body": "Isi A4" }]
    }));
    let (first_bytes, a4_entries, a4_doc) = render(&a4, &BTreeMap::new());
    for name in [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
    ] {
        assert!(a4_entries.contains_key(name), "missing entry {name}");
    }
    let content_types = String::from_utf8(a4_entries["[Content_Types].xml"].clone()).expect("content types utf-8");
    assert!(content_types.contains("application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"));
    assert!(a4_doc.starts_with("<?xml"));
    assert!(a4_doc.contains("<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">"));
    assert!(a4_doc.ends_with("</w:document>"));
    assert!(a4_doc.contains("<w:pgSz w:w=\"11906\" w:h=\"16838\"/>"));
    assert!(a4_doc.contains(
        "<w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1418\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>"
    ));
    let a4_styles = String::from_utf8(a4_entries["word/styles.xml"].clone()).expect("styles utf-8");
    assert!(a4_styles.contains("w:ascii=\"Times New Roman\""));
    assert!(a4_styles.contains("<w:sz w:val=\"24\"/>"));
    assert!(a4_doc.contains("Isi A4"));
    assert!(a4_doc.contains("w:ascii=\"Times New Roman\""));
    assert!(a4_doc.contains("<w:sz w:val=\"24\"/>"));

    let f4 = normalize_template(json!({
        "name": "F4 Document",
        "page_size": "F4",
        "font_family": "Arial",
        "font_size_pt": 11,
        "margins_mm": { "top": 10, "right": 11, "bottom": 12, "left": 13 },
        "blocks": [
            { "type": "paragraph", "body": "Halaman satu" },
            { "type": "paragraph", "body": "Halaman dua", "start_new_page": true }
        ]
    }));
    let (_, f4_entries, f4_doc) = render(&f4, &BTreeMap::new());
    assert!(f4_doc.contains("<w:pgSz w:w=\"12240\" w:h=\"18720\"/>"));
    assert!(f4_doc.contains(
        "<w:pgMar w:top=\"567\" w:right=\"624\" w:bottom=\"680\" w:left=\"737\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>"
    ));
    let f4_styles = String::from_utf8(f4_entries["word/styles.xml"].clone()).expect("styles utf-8");
    assert!(f4_styles.contains("w:ascii=\"Arial\""));
    assert!(f4_styles.contains("<w:sz w:val=\"22\"/>"));
    assert_eq!(f4_doc.matches("<w:br w:type=\"page\"/>").count(), 1);
    let first_pos = f4_doc.find("Halaman satu").expect("first paragraph present");
    let break_pos = f4_doc.find("<w:br w:type=\"page\"/>").expect("page break present");
    let second_pos = f4_doc.find("Halaman dua").expect("second paragraph present");
    assert!(first_pos < break_pos && break_pos < second_pos);

    // A start_new_page flag on the first rendered block does not emit a leading page break.
    let leading_break = normalize_template(json!({
        "name": "Leading Break",
        "blocks": [{ "type": "paragraph", "body": "Pertama", "startNewPage": true }]
    }));
    let (_, _, leading_doc) = render(&leading_break, &BTreeMap::new());
    assert!(!leading_doc.contains("<w:br w:type=\"page\"/>"));
    assert!(leading_doc.contains("Pertama"));

    // Defensive defaults and XML escaping of the font family.
    let mut fallback = f4.clone();
    fallback.font_family = String::new();
    fallback.font_size_pt = 0;
    fallback.page_size = " f4 ".to_owned();
    fallback.margins_mm = app::dto::documents::MarginsMm::default();
    let (_, fallback_entries, fallback_doc) = render(&fallback, &BTreeMap::new());
    assert!(fallback_doc.contains("<w:pgSz w:w=\"12240\" w:h=\"18720\"/>"));
    assert!(fallback_doc.contains(
        "<w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1418\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>"
    ));
    let fallback_styles = String::from_utf8(fallback_entries["word/styles.xml"].clone()).expect("styles utf-8");
    assert!(fallback_styles.contains("w:ascii=\"Times New Roman\""));
    assert!(fallback_styles.contains("<w:sz w:val=\"24\"/>"));

    let mut escaped_font = f4.clone();
    escaped_font.font_family = "Arial & \"Bad\" <x>".to_owned();
    let (_, escaped_entries, escaped_doc) = render(&escaped_font, &BTreeMap::new());
    let escaped_styles = String::from_utf8(escaped_entries["word/styles.xml"].clone()).expect("styles utf-8");
    for xml in [escaped_styles.as_str(), escaped_doc.as_str()] {
        assert!(xml.contains("Arial &amp; &quot;Bad&quot; &lt;x&gt;"));
        assert!(!xml.contains("\"Arial & \""));
    }

    // Deterministic archive bytes (required for DOCX replay render digests).
    let (second_bytes, _, _) = render(&a4, &BTreeMap::new());
    assert_eq!(first_bytes, second_bytes);
}

#[laravel::test]
fn docx_render_all_blocks_tables_signature_tembusan_and_escaping() {
    let template = normalize_template(json!({
        "name": "All Blocks",
        "blocks": [
            {
                "type": "title_number",
                "title": "surat keputusan",
                "numberTemplate": "{{letter_number}}",
                "attachmentLabel": "Lampiran {{attachment}}"
            },
            {
                "type": "letter_meta",
                "subject": "Perihal & <Uji>",
                "recipientBlock": "Kepada Yth.\nBapak/Ibu",
                "showDateRight": true
            },
            {
                "type": "paragraph",
                "body": "Isi & <teks> \"kutip\" 'tunggal' \u{0007}bersih",
                "align": "center"
            },
            {
                "type": "field_table",
                "intro": "Data:",
                "rows": [
                    { "label": "Kode", "valueTemplate": "{{field:x}}" },
                    { "label": "Nama", "valueTemplate": "Budi" }
                ]
            },
            {
                "type": "grid_table",
                "columns": ["No", "Nama"],
                "cells": [["1", "Alice"], ["2", "Bob"]]
            },
            {
                "type": "signature",
                "layout": "right",
                "roleTitle": "Dekan",
                "signerName": "Prof. Satu",
                "signerNip": "12345",
                "cityTemplate": "Depok"
            },
            {
                "type": "image",
                "caption": "Foto & <Uji>",
                "align": "left",
                "widthMm": 50
            },
            {
                "type": "tembusan",
                "items": ["Satu", "Dua & Tiga"]
            },
            { "type": "spacer", "sizeMm": 10 }
        ]
    }));
    let vars = values(&[
        ("letter_number", "001/X/2026"),
        ("attachment", "Satu"),
        ("issue_city", "Jakarta"),
        ("letter_date", "17 Desember 2026"),
        ("x", "A&B"),
    ]);

    let (_, _, doc) = render(&template, &vars);
    assert!(doc.contains("SURAT KEPUTUSAN"));
    assert!(doc.contains("001/X/2026"));
    assert!(doc.contains("Lampiran Satu"));
    assert!(doc.contains("Perihal: "));
    assert!(doc.contains("Perihal &amp; &lt;Uji&gt;"));
    assert!(doc.contains("Kepada Yth.\nBapak/Ibu"));
    assert!(doc.contains("Jakarta, 17 Desember 2026"));
    assert!(doc.contains("Isi &amp; &lt;teks&gt; &quot;kutip&quot; &apos;tunggal&apos; bersih"));
    assert!(!doc.contains("<teks>"));
    assert!(!doc.contains('\u{0007}'));

    assert!(doc.contains("Data:"));
    assert!(doc.contains("Kode"));
    assert!(doc.contains("A&amp;B"));
    assert!(doc.contains("Nama"));
    assert!(doc.contains("Budi"));
    assert!(doc.contains("<w:tbl>"));
    assert!(doc.contains("<w:gridCol"));
    assert!(doc.contains("Alice"));
    assert!(doc.contains("Bob"));
    assert!(doc.contains("w:w=\"3180\""));
    assert!(doc.contains("w:w=\"6174\""));

    assert!(doc.contains("Dekan"));
    assert!(doc.contains("Prof. Satu"));
    assert!(doc.contains("<w:u w:val=\"single\"/>"));
    assert!(doc.contains("NIP. 12345"));
    assert!(doc.contains("Depok, 17 Desember 2026"));
    assert!(doc.contains("<w:jc w:val=\"right\"/>"));

    assert!(doc.contains("[Gambar: Foto &amp; &lt;Uji&gt;]"));
    assert!(doc.contains("<w:jc w:val=\"left\"/>"));

    assert!(doc.contains("Tembusan:"));
    assert!(doc.contains("1. Satu"));
    assert!(doc.contains("2. Dua &amp; Tiga"));

    assert!(doc.contains("<w:spacing w:before=\"0\" w:after=\"0\" w:line=\"567\" w:lineRule=\"exact\"/>"));
    let (second_bytes, _, _) = render(&template, &vars);
    let entries = zip_stored_entries(&second_bytes);
    assert_eq!(
        entries["word/document.xml"],
        zip_stored_entries(&render(&template, &vars).0)["word/document.xml"]
    );
}

#[laravel::test]
fn docx_render_dual_signature_omission_and_signature_image_spacing() {
    let id = "01900000-0000-7000-8000-0000000000d1";
    let template = normalize_template(json!({
        "name": "Dual Signature",
        "blocks": [{
            "type": "signature",
            "layout": "dual",
            "cityTemplate": "Bandung",
            "roleTitle": "Ketua",
            "signerName": "Penandatangan Satu",
            "signerNip": "111",
            "signatureImageAssetId": id,
            "secondaryRoleTitle": "Sekretaris",
            "secondarySignerName": "Penandatangan Dua",
            "secondarySignerNip": "NIP. 222"
        }]
    }));
    let vars = values(&[("letter_date", "1 Mei 2026")]);
    let (_, _, doc) = render(&template, &vars);
    assert!(doc.contains("Bandung, 1 Mei 2026"));
    assert!(doc.contains("Ketua"));
    assert!(doc.contains("Sekretaris"));
    assert!(doc.contains("Penandatangan Satu"));
    assert!(doc.contains("Penandatangan Dua"));
    assert!(doc.contains("NIP. 111"));
    assert!(doc.contains("NIP. 222"));
    assert_eq!(doc.matches("<w:u w:val=\"single\"/>").count(), 2);
    assert!(doc.contains("<w:tbl>"));
    assert!(!doc.contains("<w:tblBorders>"));
    assert!(doc.contains("w:line=\"1134\""));

    let omitted = normalize_template(json!({
        "name": "Omitted Date",
        "blocks": [{
            "type": "signature",
            "layout": "right",
            "roleTitle": "Dekan",
            "signerName": "Tanpa Tanggal",
            "signerNip": "999",
            "cityTemplate": "Jakarta",
            "omitSignatureDate": true
        }]
    }));
    let (_, _, omitted_doc) = render(&omitted, &values(&[("letter_date", "1 Mei 2026")]));
    assert!(omitted_doc.contains("Tanpa Tanggal"));
    assert!(omitted_doc.contains("NIP. 999"));
    assert!(omitted_doc.contains("w:line=\"1021\""));
    assert!(!omitted_doc.contains("Jakarta, 1 Mei 2026"));
}

#[laravel::test]
fn docx_preview_blocks_and_filename_helpers_normalize_tokens_and_names() {
    let blank = "____________________";
    assert_eq!(blank.len(), 20);
    let block = DocumentBlockDto {
        block_type: "paragraph".to_owned(),
        title: Some("T {{x}} {{ workspace_name }}".to_owned()),
        body: Some("Hi {{x}} / {{ workspace_name }} / {field:y}".to_owned()),
        rows: Some(vec![FieldRowDto {
            label: "L {{x}}".to_owned(),
            value_template: "V {{workspace_name}}".to_owned(),
            ..Default::default()
        }]),
        columns: Some(vec!["C {{x}}".to_owned()]),
        cells: Some(vec![vec!["Cell {{workspace_name}}".to_owned()]]),
        items: Some(vec!["Item {{x}}".to_owned()]),
        ..Default::default()
    };
    let prepared = document_docx::prepare_preview_blocks(std::slice::from_ref(&block), "PSB FEB UI");
    assert_eq!(prepared.len(), 1);
    assert_eq!(
        prepared[0].title.as_deref(),
        Some(format!("T {blank} PSB FEB UI").as_str())
    );
    assert_eq!(
        prepared[0].body.as_deref(),
        Some(format!("Hi {blank} / PSB FEB UI / {blank}").as_str())
    );
    let rows = prepared[0].rows.as_ref().expect("rows preserved");
    assert_eq!(rows[0].label, format!("L {blank}"));
    assert_eq!(rows[0].value_template, "V PSB FEB UI");
    assert_eq!(
        prepared[0].columns.as_deref(),
        Some(vec![format!("C {blank}")].as_slice())
    );
    assert_eq!(
        prepared[0].cells.as_deref(),
        Some(vec![vec!["Cell PSB FEB UI".to_owned()]].as_slice())
    );
    assert_eq!(
        prepared[0].items.as_deref(),
        Some(vec![format!("Item {blank}")].as_slice())
    );
    // Original blocks are untouched.
    assert_eq!(block.title.as_deref(), Some("T {{x}} {{ workspace_name }}"));

    assert_eq!(
        document_docx::sanitize_docx_filename_component("Surat Keterangan (Aktif) — 2026"),
        "surat-keterangan-aktif-2026"
    );
    assert_eq!(document_docx::sanitize_docx_filename_component("A__B  C"), "a-b-c");
    assert_eq!(document_docx::sanitize_docx_filename_component("--"), "document");
    assert_eq!(document_docx::sanitize_docx_filename_component("  "), "document");
    assert_eq!(
        document_docx::sanitize_docx_filename_component("  Surat/Resmi  "),
        "surat-resmi"
    );
    assert_eq!(
        document_docx::docx_issue_file_name("Surat Resmi", "RCP-2026-0001"),
        "surat-resmi-rcp-2026-0001.docx"
    );
    assert_eq!(
        document_docx::docx_preview_file_name("Surat Resmi"),
        "surat-resmi_preview.docx"
    );
}
