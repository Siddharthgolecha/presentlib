//! SVG-safe text escaping.

pub(crate) use presentlib_ir::text::base64_encode;

/// Escape text for SVG/XML. Emits `&#39;` for apostrophes (unlike `presentlib_ir::text::xml_escape`'s `&apos;`)
/// so existing SVG output stays byte-identical.
pub(crate) fn svg_escape(s: &str) -> String {
    presentlib_ir::text::xml_escape_with_apos(s, "&#39;")
}
