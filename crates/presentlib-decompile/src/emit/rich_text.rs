//! Inline rich text, bullet lists and heading inference.

use std::fmt::Write;

use presentlib_ir::{BulletItem, BulletMarker, OrderedListType, RichSpan};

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
        let value = if item.nested_marker.is_some() {
            item.nested_number
                .map_or_else(String::new, |n| format!(" value=\"{n}\""))
        } else {
            String::new()
        };
        if item.children.is_empty() {
            putln!(out, "{pad}<li{value}>{content}</li>");
        } else {
            putln!(out, "{pad}<li{value}>{content}");
            for children in item.children.chunk_by(|a, b| {
                a.nested_marker == b.nested_marker
                    && a.nested_list_type == b.nested_list_type
                    && a.nested_bullet_char == b.nested_bullet_char
            }) {
                let first = &children[0];
                let (tag, mut attrs) = match first.nested_marker {
                    Some(BulletMarker::Number) => ("ol", String::new()),
                    Some(BulletMarker::Dash) => ("ul", " marker=\"dash\"".into()),
                    Some(BulletMarker::None) => ("ul", " marker=\"none\"".into()),
                    _ => ("ul", String::new()),
                };
                if let Some(kind) = first
                    .nested_list_type
                    .filter(|kind| *kind != OrderedListType::Decimal)
                {
                    let _ = write!(attrs, " type=\"{}\"", kind.html_type());
                }
                if let Some(ch) = &first.nested_bullet_char {
                    let _ = write!(attrs, " bullet-char=\"{}\"", html_attr_escape(ch));
                }
                putln!(out, "{pad}  <{tag}{attrs}>");
                emit_bullet_items(children, indent + 2, out);
                putln!(out, "{pad}  </{tag}>");
            }
            putln!(out, "{pad}</li>");
        }
    }
}

pub(super) fn format_rich_paragraphs(paragraphs: &[Vec<RichSpan>]) -> String {
    if paragraphs.iter().flatten().any(|span| span.display_math) {
        return paragraphs
            .iter()
            .map(|row| {
                if let [span] = row.as_slice()
                    && span.display_math
                    && let Some(latex) = &span.math
                {
                    let size = span
                        .font_size
                        .map(|pt| format!(" size=\"{pt}\""))
                        .unwrap_or_default();
                    let mut attrs = size;
                    for (name, value) in [
                        ("margin-top", span.math_margin_top_pt),
                        ("margin-bottom", span.math_margin_bottom_pt),
                    ] {
                        if value > 0.0 {
                            attrs.push_str(&format!(" {name}=\"{value}pt\""));
                        }
                    }
                    return format!("<math{attrs}>{}</math>", html_text_escape(latex));
                }
                format!("<p>{}</p>", format_rich_spans(row))
            })
            .collect();
    }
    paragraphs
        .iter()
        .map(|p| format_rich_spans(p))
        .collect::<Vec<_>>()
        .join("<br />")
}

pub(super) fn format_rich_spans(spans: &[RichSpan]) -> String {
    spans
        .iter()
        .enumerate()
        .map(|(index, span)| {
            let first = index == 0 || spans[index - 1].text == "\n";
            let last = spans.get(index + 1).is_none_or(|next| next.text == "\n");
            format_span(span, first, last)
        })
        .collect::<String>()
        .replace("{{", "&#123;&#123;")
}

/// Wrap a span's text in the inline tags its formatting calls for (innermost first).
fn format_span(s: &RichSpan, first: bool, last: bool) -> String {
    if s.text == "\n" {
        return "<br soft />".to_string();
    }
    let body = match s.field {
        Some(presentlib_ir::TextField::SlideNumber) => "<slide-number />".to_owned(),
        Some(presentlib_ir::TextField::SlideCount) => "<slide-count />".to_owned(),
        None => s.math.as_ref().map_or_else(
            || html_text_escape(&s.text).replace('\t', "&#9;"),
            |latex| format!("<m>{}</m>", html_text_escape(latex)),
        ),
    };
    let mut inner = wrap_script_and_decorations(s, body);
    if s.math.is_none()
        && s.field.is_none()
        && !s.text.contains('\t')
        && ((first && s.text.starts_with(' '))
            || (last && s.text.ends_with(' '))
            || s.text.contains("  "))
    {
        inner = format!("<span style=\"white-space: pre-wrap\">{inner}</span>");
    }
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
    if let Some(title) = &s.abbr {
        inner = format!("<abbr title=\"{}\">{inner}</abbr>", html_attr_escape(title));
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
