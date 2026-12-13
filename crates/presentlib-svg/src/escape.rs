//! SVG-safe text escaping and the font-family / asset-href helpers shared by every emitter.

use presentlib_ir::{AssetSource, FontResolver, is_external_reference};

pub(crate) use presentlib_ir::text::base64_encode;

/// Escape text for SVG/XML. Emits `&#39;` for apostrophes (unlike `presentlib_ir::text::xml_escape`'s `&apos;`)
/// so existing SVG output stays byte-identical.
pub(crate) fn svg_escape(s: &str) -> String {
    presentlib_ir::text::xml_escape_with_apos(s, "&#39;")
}

/// Turns a requested font family into the escaped value of an SVG `font-family` attribute.
///
/// Without a resolver the requested family is printed verbatim (the historical output). With one,
/// the value is the stack `resolved, requested, generic` so a browser renders with exactly the
/// face layout measured, and degrades sensibly if that face is unavailable.
#[derive(Clone, Copy, Default)]
pub(crate) struct FontCss<'a> {
    pub(crate) resolver: Option<&'a dyn FontResolver>,
}

impl FontCss<'_> {
    /// Escaped `font-family` attribute value for `requested`.
    pub(crate) fn family(&self, requested: &str) -> String {
        match self.resolver {
            Some(resolver) => svg_escape(&resolver.resolve(requested).css_stack()),
            None => svg_escape(requested),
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
    if let AssetSource::Provider(_) = assets
        && !src.is_empty()
        && !is_external_reference(src)
        && let Some(bytes) = assets.read(src)
    {
        return format!(
            "data:{};base64,{}",
            sniff_mime(&bytes, src),
            base64_encode(&bytes)
        );
    }
    svg_escape(src)
}

/// MIME type of an image: from its magic bytes, else from the file extension.
pub(crate) fn sniff_mime(bytes: &[u8], name: &str) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        match name
            .rsplit('.')
            .next()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            Some("svg") => "image/svg+xml",
            _ => "image/png",
        }
    }
}

#[cfg(test)]
mod tests {
    use presentlib_ir::MemoryAssets;

    use super::*;

    #[test]
    fn mime_comes_from_magic_bytes_then_extension() {
        assert_eq!(sniff_mime(b"\x89PNG....", "x.jpg"), "image/png");
        assert_eq!(sniff_mime(&[0xFF, 0xD8, 0xFF], "x"), "image/jpeg");
        assert_eq!(sniff_mime(b"<svg/>", "logo.SVG"), "image/svg+xml");
        assert_eq!(sniff_mime(b"?", "noext"), "image/png");
    }

    #[test]
    fn provider_files_become_data_uris_and_others_stay_paths() {
        let mut assets = MemoryAssets::new();
        assets.insert("img/a.png", b"\x89PNG\r\n".to_vec()).unwrap();
        let source = AssetSource::Provider(&assets);
        assert!(image_href("img/a.png", source).starts_with("data:image/png;base64,"));
        assert_eq!(image_href("img/none.png", source), "img/none.png");
        assert_eq!(image_href("https://x/y.png", source), "https://x/y.png");
        assert_eq!(image_href("img/a.png", AssetSource::Dir(None)), "img/a.png");
    }
}
