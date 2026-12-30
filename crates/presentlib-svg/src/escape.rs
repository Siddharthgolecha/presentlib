//! SVG-safe text escaping and the font-family / asset-href helpers shared by every emitter.

use presentlib_ir::{AssetSource, FontResolver, fonts::css_family};

pub(crate) use presentlib_ir::text::base64_encode;

/// Escape text for SVG/XML. Emits `&#39;` for apostrophes (unlike `presentlib_ir::text::xml_escape`'s `&apos;`)
/// so existing SVG output stays byte-identical.
pub(crate) fn svg_escape(s: &str) -> String {
    presentlib_ir::text::xml_escape_with_apos(s, "&#39;")
}

/// Turns a requested font family into the escaped value of an SVG `font-family` attribute.
///
/// Native SVG prefers the authored family and a compatible fallback. With a resolver,
/// the stack starts with the same installed face that layout measured.
#[derive(Clone, Copy, Default)]
pub(crate) struct FontCss<'a> {
    pub(crate) resolver: Option<&'a dyn FontResolver>,
}

impl FontCss<'_> {
    /// Escaped `font-family` attribute value for `requested`.
    pub(crate) fn family(&self, requested: &str) -> String {
        match self.resolver {
            Some(resolver) => svg_escape(&resolver.resolve(requested).css_stack()),
            None => {
                let fallback = presentlib_fonts::resolve_family(requested);
                let generic = fallback.generic.css();
                if requested.eq_ignore_ascii_case(generic) {
                    svg_escape(requested)
                } else if fallback.substituted
                    && fallback.kind != presentlib_ir::ResolutionKind::Fallback
                {
                    svg_escape(&format!(
                        "{}, {}, {generic}",
                        css_family(requested),
                        css_family(&fallback.actual)
                    ))
                } else {
                    svg_escape(&format!("{}, {generic}", css_family(requested)))
                }
            }
        }
    }

    /// The installed family text is shaped with: what layout measured against.
    pub(crate) fn shaping_family(&self, requested: &str) -> String {
        match self.resolver {
            Some(resolver) => resolver.resolve(requested).actual,
            None => requested.to_string(),
        }
    }
}

/// Escaped value of an `<image href>`.
///
/// With an asset provider, project files become self-contained `data:` URIs (the browser cannot
/// open project paths). Everything else, including every case without a provider, keeps the
/// authored `src`, which is the historical output.
pub(crate) fn image_href(src: &str, assets: AssetSource<'_>) -> String {
    assets
        .image_data_url(src)
        .as_deref()
        .map(svg_escape)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use presentlib_ir::MemoryAssets;

    use super::*;

    #[test]
    fn provider_files_are_embedded_and_unapproved_references_are_skipped() {
        let mut assets = MemoryAssets::new();
        assets.insert("img/a.png", b"\x89PNG\r\n".to_vec()).unwrap();
        let source = AssetSource::Provider(&assets);
        assert!(image_href("img/a.png", source).starts_with("data:image/png;base64,"));
        assert_eq!(image_href("img/none.png", source), "");
        assert_eq!(image_href("https://x/y.png", source), "");
        assert_eq!(image_href("img/a.png", AssetSource::Dir(None)), "");
    }
}
