use std::collections::BTreeMap;

use app::services::message_templates;

fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

#[laravel::test]
fn render_template_is_single_pass_and_handles_unknown_multiple_and_unclosed_tokens() {
    let fixture = values(&[("a", "{{b}}"), ("b", "sample")]);
    assert_eq!(message_templates::render_template("{{a}}", &fixture), "{{b}}");
    assert_eq!(
        message_templates::render_template("{{a}} {{b}} {{a}}", &fixture),
        "{{b}} sample {{b}}"
    );
    assert_eq!(
        message_templates::render_template("Hello {{missing}}!", &fixture),
        "Hello !"
    );
    assert_eq!(
        message_templates::render_template("No tokens {single}", &fixture),
        "No tokens {single}"
    );
    assert_eq!(
        message_templates::render_template("Prefix {{a}} {{open", &fixture),
        "Prefix {{b}} {{open"
    );
    assert_eq!(message_templates::render_template("{{", &fixture), "{{");
    assert_eq!(message_templates::render_template("{{a}}}}", &fixture), "{{b}}}}");

    let nested = values(&[("x", "{{y}}"), ("y", "value")]);
    assert_eq!(message_templates::render_template("{{x}}", &nested), "{{y}}");
}

#[laravel::test]
fn render_subject_replaces_cr_and_lf_with_spaces_after_rendering() {
    let subject_values = values(&[("name", "Alice\nBob"), ("title", "Form\r\nTitle")]);
    assert_eq!(
        message_templates::render_subject("Hi {{name}} - {{title}}", &subject_values),
        "Hi Alice Bob - Form  Title"
    );
    assert_eq!(
        message_templates::render_subject("Line1\nLine2\rLine3", &BTreeMap::new()),
        "Line1 Line2 Line3"
    );
    assert_eq!(
        message_templates::render_subject("No breaks", &BTreeMap::new()),
        "No breaks"
    );
}

#[laravel::test]
fn render_body_appends_exact_footers_only_for_documented_template_ids() {
    let body_values = values(&[("name", "World")]);
    assert_eq!(
        message_templates::render_body("respondent_whatsapp", "Hello {{name}}", &body_values),
        "Hello World\n\nGunakan tautan resmi dari petugas untuk membalas."
    );

    for id in ["discussion_link", "discussion_message", "draft_resume", "invitation"] {
        assert_eq!(
            message_templates::render_body(id, "Hello {{name}}", &body_values),
            "Hello World\n\nJangan bagikan tautan pribadi ini kepada orang lain.",
            "personal link footer for {id}"
        );
    }

    let mut checked = 0;
    for group in message_templates::catalog() {
        if matches!(
            group.id.as_str(),
            "respondent_whatsapp" | "discussion_link" | "discussion_message" | "draft_resume" | "invitation"
        ) {
            continue;
        }

        assert_eq!(
            message_templates::render_body(&group.id, "Hello {{name}}", &body_values),
            "Hello World",
            "unexpected footer for {}",
            group.id
        );
        checked += 1;
    }
    assert_eq!(checked, 9);
    assert_eq!(
        message_templates::render_body("custom_id", "Hello {{name}}", &body_values),
        "Hello World"
    );
}

#[laravel::test]
fn html_escape_and_email_html_wrap_rendered_body() {
    assert_eq!(
        message_templates::html_escape("& < > \" '"),
        "&amp; &lt; &gt; &quot; &#39;"
    );
    assert_eq!(message_templates::html_escape("plain é —"), "plain é —");

    let rendered = "Hi <b>\"Alice\" & 'Bob'</b>\nNext line";
    assert_eq!(
        message_templates::render_email_html(rendered),
        "<div style=\"white-space:pre-wrap\">Hi &lt;b&gt;&quot;Alice&quot; &amp; &#39;Bob&#39;&lt;/b&gt;\nNext line</div>"
    );
}

#[laravel::test]
fn render_telegram_returns_short_rendered_text_and_counts_code_points() {
    let telegram_values = values(&[("form_title", "Form A"), ("response_details", "details")]);
    assert_eq!(
        message_templates::render_telegram("Hello {{form_title}}", &telegram_values).expect("short message"),
        "Hello Form A"
    );
    assert_eq!(
        message_templates::render_telegram("Hello {{missing}}", &telegram_values).expect("unknown placeholder"),
        "Hello "
    );

    let exactly_limit = "é".repeat(4096);
    let rendered = message_templates::render_telegram(&exactly_limit, &BTreeMap::new()).expect("exact limit");
    assert_eq!(rendered, exactly_limit);
    assert_eq!(rendered.chars().count(), 4096);
}

#[laravel::test]
fn render_telegram_truncates_response_details_to_fit_fixture_004() {
    let padding = "p".repeat(1960);
    let details = "d".repeat(3000);
    let url_prefix = "https://nuralink.test/r/";
    let url = format!("{url_prefix}{}", "u".repeat(40 - url_prefix.chars().count()));
    assert_eq!(url.chars().count(), 40);

    let template = format!("{padding}{}{}", "{{response_details}}", "{{response_url}}");
    let telegram_values = values(&[("response_details", details.as_str()), ("response_url", url.as_str())]);

    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("shortened message");
    assert_eq!(rendered.chars().count(), 4096);
    assert!(rendered.contains(&url));
    assert!(rendered.starts_with(&padding));
    assert_eq!(rendered.matches('d').count(), 2095);
    assert!(rendered.contains('…'));
}

#[laravel::test]
fn render_telegram_truncation_uses_unicode_code_points() {
    let padding = "é".repeat(1960);
    let details = "ö".repeat(3000);
    let url_prefix = "https://nuralink.test/r/";
    let url = format!("{url_prefix}{}", "u".repeat(40 - url_prefix.chars().count()));

    let template = format!("{padding}{}{}", "{{response_details}}", "{{response_url}}");
    let telegram_values = values(&[("response_details", details.as_str()), ("response_url", url.as_str())]);

    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("shortened message");
    assert_eq!(rendered.chars().count(), 4096);
    assert!(rendered.contains(&url));
    assert_eq!(rendered.matches('ö').count(), 2095);
}

#[laravel::test]
fn render_telegram_truncates_multiple_details_tokens() {
    let url_prefix = "https://nuralink.test/r/";
    let url = format!("{url_prefix}{}", "u".repeat(40 - url_prefix.chars().count()));
    let template = format!(
        "{}{}{}{}",
        "p".repeat(100),
        "{{response_details}}",
        "{{response_details}}",
        "{{response_url}}"
    );
    let details = "d".repeat(3000);
    let telegram_values = values(&[("response_details", details.as_str()), ("response_url", url.as_str())]);

    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("shortened message");
    assert_eq!(rendered.chars().count(), 4096);
    assert!(rendered.contains(&url));
    assert_eq!(rendered.matches('d').count(), 1977 * 2);
}

#[laravel::test]
fn render_telegram_rejects_response_url_longer_than_limit() {
    let url = "u".repeat(4097);
    let telegram_values = values(&[("response_details", "details"), ("response_url", url.as_str())]);
    assert!(message_templates::render_telegram("{{response_details}} {{response_url}}", &telegram_values).is_err());
}

#[laravel::test]
fn render_telegram_preserves_response_url_when_truncating_without_details_token() {
    let url_prefix = "https://nuralink.test/r/";
    let url = format!("{url_prefix}{}", "u".repeat(40 - url_prefix.chars().count()));
    let template = format!("{}{}", "p".repeat(4200), "{{response_url}}");
    let telegram_values = values(&[("response_url", url.as_str())]);

    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("truncated message");
    assert!(rendered.chars().count() <= 4096);
    assert!(rendered.contains(&url));
    assert!(rendered.ends_with(&format!("\n{url}\n…")));
}

#[laravel::test]
fn render_telegram_falls_back_to_prefix_when_details_truncation_is_not_enough() {
    let url_prefix = "https://nuralink.test/r/";
    let url = format!("{url_prefix}{}", "u".repeat(40 - url_prefix.chars().count()));
    let template = format!("{}{}{}", "p".repeat(4500), "{{response_details}}", "{{response_url}}");
    let details = "d".repeat(3000);
    let telegram_values = values(&[("response_details", details.as_str()), ("response_url", url.as_str())]);

    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("truncated message");
    assert!(rendered.chars().count() <= 4096);
    assert!(rendered.contains(&url));
    assert!(rendered.ends_with(&format!("\n{url}\n…")));
}

#[laravel::test]
fn render_telegram_handles_empty_url_and_reservation_overflow() {
    let template = format!("{}{}", "p".repeat(5000), "{{response_url}}");
    let telegram_values = values(&[("response_url", "")]);
    let rendered = message_templates::render_telegram(&template, &telegram_values).expect("truncated message");
    assert!(rendered.chars().count() <= 4096);
    assert_eq!(rendered.chars().count(), 4096);
    assert!(rendered.ends_with("\n…"));

    let url = "u".repeat(4095);
    let telegram_values = values(&[("response_url", url.as_str())]);
    let rendered = message_templates::render_telegram("xx{{response_url}}", &telegram_values).expect("url alone");
    assert_eq!(rendered, url);
    assert!(rendered.chars().count() <= 4096);
}
