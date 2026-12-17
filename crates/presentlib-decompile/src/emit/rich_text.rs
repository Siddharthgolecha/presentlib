//! Inline rich text, bullet lists and heading inference.

use std::fmt::Write;

use presentlib_ir::{BulletItem, RichSpan};

use super::format::{css_escape, html_attr_escape, html_text_escape, indent_pad};
use crate::text::ParsedTextBody;

/// Default body font size (pt) assumed when a text body carries none.
const DEFAULT_FONT_SIZE_PT: f32 = 14.0;
/// Minimum bold font sizes (pt) for `h1`, `h2` and `h3` respectively.
const H1_MIN_PT: f32 = 26.0;
const H2_MIN_PT: f32 = 19.0;
const H3_MIN_PT: f32 = 15.5;

pub(super) fn emit_bullet_items(items: &[BulletItem], indent: usize, out: &mut String) {
    let pad = indent_pad(indent);
    for item in items {
        let content = format_rich_spans(&item.spans);
        if item.children.is_empty() {
            putln!(out, "{pad}<li>{content}</li>");
        } else {
            putln!(out, "{pad}<li>{content}");
            putln!(out, "{pad}  <ul>");
            emit_bullet_items(&item.children, indent + 2, out);
            putln!(out, "{pad}  </ul>");
            putln!(out, "{pad}</li>");
        }
    }
}

pub(super) fn format_rich_paragraphs(paragraphs: &[Vec<RichSpan>]) -> String {
    paragraphs
        .iter()
        .map(|p| format_rich_spans(p))
        .collect::<Vec<_>>()
        .join("<br />")
}

pub(super) fn format_rich_spans(spans: &[RichSpan]) -> String {
    spans
        .iter()
        .map(format_span)
        .collect::<String>()
        .replace("{{", "&#123;&#123;")
}

/// Wrap a span's text in the inline tags its formatting calls for (innermost first).
fn format_span(s: &RichSpan) -> String {
    if s.text == "\n" {
        return "<br />".to_string();
    }
    let body = s.math.as_ref().map_or_else(
        || html_text_escape(&s.text),
        |latex| format!("<m>{}</m>", html_text_escape(latex)),
    );
    let mut inner = wrap_script_and_decorations(s, body);
    if let Some(hl) = &s.highlight {
        inner = format!("<mark bg=\"{}\">{inner}</mark>", html_attr_escape(hl));
    }
    inner = wrap_emphasis(s, inner);
    if let Some(c) = &s.color {
        inner = format!("<span color=\"{}\">{inner}</span>", html_attr_escape(c));
    }
    if let Some(styles) = inline_style_declarations(s) {
        inner = format!(
            "<span style=\"{}\">{inner}</span>",
            html_attr_escape(&styles)
        );
    }
    if let Some(href) = &s.href {
        inner = format!("<a href=\"{}\">{inner}</a>", html_attr_escape(href));
    }
    inner
}

/// `<sup>`, `<sub>`, `<code>`, `<u>` and `<s>` wrappers, innermost first.
fn wrap_script_and_decorations(s: &RichSpan, text: String) -> String {
    let wrappers = [
        (s.superscript, "sup"),
        (s.subscript, "sub"),
        (s.code, "code"),
        (s.underline == Some(true), "u"),
        (s.strikethrough == Some(true), "s"),
    ];
    wrap_tags(text, &wrappers)
}

/// `<i>` and `<b>` wrappers, innermost first.
fn wrap_emphasis(s: &RichSpan, text: String) -> String {
    let wrappers = [(s.italic == Some(true), "i"), (s.bold == Some(true), "b")];
    wrap_tags(text, &wrappers)
}

/// Wraps `text` in each enabled `(enabled, tag)` pair, in order.
fn wrap_tags(text: String, wrappers: &[(bool, &str)]) -> String {
    wrappers
        .iter()
        .filter(|(enabled, _)| *enabled)
        .fold(text, |inner, (_, tag)| format!("<{tag}>{inner}</{tag}>"))
}

/// Font and weight/style resets of a span as `;`-joined CSS declarations, if any.
fn inline_style_declarations(s: &RichSpan) -> Option<String> {
    let mut styles = Vec::new();
    if let Some(family) = &s.font_family {
        styles.push(format!("font-family: \"{}\"", css_escape(family)));
    }
    if let Some(size) = s.font_size {
        styles.push(format!("font-size: {size}pt"));
    }
    if s.bold == Some(false) {
        styles.push("font-weight: normal".to_owned());
    }
    if s.italic == Some(false) {
        styles.push("font-style: normal".to_owned());
    }
    (!styles.is_empty()).then(|| styles.join("; "))
}

/// Pick `h1`/`h2`/`h3` for large bold text, otherwise `p`.
pub(super) fn infer_heading_tag(tx: &ParsedTextBody) -> &'static str {
    let size = tx.font_size_pt.unwrap_or(DEFAULT_FONT_SIZE_PT);
    let is_bold = tx.font_weight.is_some_and(|w| w.is_bold());
    match (is_bold, size) {
        (true, s) if s >= H1_MIN_PT => "h1",
        (true, s) if s >= H2_MIN_PT => "h2",
        (true, s) if s >= H3_MIN_PT => "h3",
        _ => "p",
    }
}
