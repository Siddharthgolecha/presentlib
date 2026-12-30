//! Small text helpers shared by every emitter crate.

use crate::document::{BulletItem, RichSpan};
use crate::{Color, Theme};

/// Resolve a run's highlight, including theme-aware fallback for unknown mark colors.
pub fn span_highlight_color(span: &RichSpan, theme: &Theme) -> Option<Color> {
    if let Some(authored) = &span.highlight {
        let explicit = if authored.eq_ignore_ascii_case("mark") {
            None
        } else {
            theme.resolve_color(authored)
        };
        return Some(explicit.unwrap_or_else(|| default_mark_highlight(theme)));
    }
    span.code.then(|| {
        theme
            .resolve_color("surface")
            .unwrap_or(Color::rgb(240, 242, 245))
    })
}

fn default_mark_highlight(theme: &Theme) -> Color {
    let bg = theme.background;
    let luminance = 0.2126 * (bg.r as f32 / 255.0)
        + 0.7152 * (bg.g as f32 / 255.0)
        + 0.0722 * (bg.b as f32 / 255.0);
    if luminance < 0.5 {
        Color::rgb(102, 85, 0)
    } else {
        Color::rgb(255, 243, 163)
    }
}

/// Inline code is slightly smaller than its surrounding text, with a 6 pt floor.
pub fn inline_code_font_size(base_pt: f32) -> f32 {
    (base_pt * 0.92).max(6.0)
}

/// Escape `&`, `<`, `>`, `"` and `'` for use in XML text or attribute values.
pub fn xml_escape(s: &str) -> String {
    xml_escape_with_apos(s, "&apos;")
}

/// Like [`xml_escape`], but writes apostrophes as `apos_entity` (e.g. `&#39;` for HTML-safe SVG).
pub fn xml_escape_with_apos(s: &str, apos_entity: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str(apos_entity),
            _ => out.push(ch),
        }
    }
    out
}

/// Standard base64 (RFC 4648, with `=` padding).
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Flatten nested bullet items depth-first into `(depth, spans)` rows.
pub fn flatten_bullets<'a>(
    items: &'a [BulletItem],
    depth: usize,
    out: &mut Vec<(usize, &'a [RichSpan])>,
) {
    for item in items {
        out.push((depth, &item.spans));
        if !item.children.is_empty() {
            flatten_bullets(&item.children, depth + 1, out);
        }
    }
}

/// Visit list items in presentation order while preserving their marker metadata.
pub fn flatten_list_items<'a>(items: &'a [BulletItem], indent: f32, gap: f32) -> Vec<ListRow<'a>> {
    fn visit<'a>(
        items: &'a [BulletItem],
        depth: usize,
        parent_margin: f32,
        indent: f32,
        gap: f32,
        rows: &mut Vec<ListRow<'a>>,
    ) {
        for item in items {
            let indent = item.nested_indent_pt.unwrap_or(indent);
            let gap = item.nested_item_gap_pt.unwrap_or(gap);
            let margin = parent_margin + indent;
            rows.push(ListRow {
                depth,
                item,
                margin,
                indent,
                gap,
            });
            visit(&item.children, depth + 1, margin, indent, gap, rows);
        }
    }
    let mut rows = Vec::new();
    visit(items, 0, 0.0, indent, gap, &mut rows);
    rows
}

pub struct ListRow<'a> {
    pub depth: usize,
    pub item: &'a BulletItem,
    pub margin: f32,
    pub indent: f32,
    pub gap: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_all_xml_specials() {
        assert_eq!(
            xml_escape(r#"a&b<c>"d"'e'"#),
            "a&amp;b&lt;c&gt;&quot;d&quot;&apos;e&apos;"
        );
    }

    #[test]
    fn custom_apostrophe_entity() {
        assert_eq!(
            xml_escape_with_apos("it's <b>", "&#39;"),
            "it&#39;s &lt;b&gt;"
        );
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(input.as_bytes()), expected);
        }
    }
}
