//! SVG-safe text escaping.

/// Escape text for SVG/XML. Emits `&#39;` for apostrophes (unlike `presentlib_ir::text::xml_escape`'s `&apos;`)
/// so existing SVG output stays byte-identical.
pub(crate) fn svg_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
