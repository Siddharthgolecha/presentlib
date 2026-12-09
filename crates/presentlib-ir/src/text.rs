//! Small text helpers shared by every emitter crate.

use crate::document::{BulletItem, RichSpan};

/// Escape `&`, `<`, `>`, `"` and `'` for use in XML text or attribute values.
pub fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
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
}
