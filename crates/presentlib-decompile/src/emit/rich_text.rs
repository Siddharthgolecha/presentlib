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
    let mut inner = html_text_escape(&s.text);
    if s.superscript {
        inner = format!("<sup>{inner}</sup>");
    }
    if s.subscript {
        inner = format!("<sub>{inner}</sub>");
    }
    if s.code {
        inner = format!("<code>{inner}</code>");
    }
    if s.underline == Some(true) {
        inner = format!("<u>{inner}</u>");
    }
    if s.strikethrough == Some(true) {
        inner = format!("<s>{inner}</s>");
    }
    if let Some(hl) = &s.highlight {
        inner = format!("<mark bg=\"{}\">{inner}</mark>", html_attr_escape(hl));
    }
    if s.italic == Some(true) {
        inner = format!("<i>{inner}</i>");
    }
    if s.bold == Some(true) {
        inner = format!("<b>{inner}</b>");
    }
    if let Some(c) = &s.color {
        inner = format!("<span color=\"{}\">{inner}</span>", html_attr_escape(c));
    }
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
    if !styles.is_empty() {
        inner = format!(
            "<span style=\"{}\">{inner}</span>",
            html_attr_escape(&styles.join("; "))
        );
    }
    if let Some(href) = &s.href {
        inner = format!("<a href=\"{}\">{inner}</a>", html_attr_escape(href));
    }
    inner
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
