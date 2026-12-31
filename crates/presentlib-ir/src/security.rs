//! Shared input validation and bounded reads for presentation compilation.

use std::io::{self, Read};

mod assets;
mod policy;
mod xml;

pub use assets::{
    asset_text, image_data_url, image_mime, is_virtual_asset, read_asset, read_asset_from,
    read_bounded, read_image, read_input,
};
pub use policy::{
    CompileOptions, ResourceLimits, SecurityPolicy, allows_external_diagrams,
    allows_filesystem_assets, allows_scripts, compile_options, limits,
};
pub use xml::{
    SVG_FALLBACK_ELEMENT_LIMIT, SVG_FALLBACK_PATH_BYTES, invalid_template_part, parse_safe_svg,
    safe_raster_data_url, safe_svg, svg_fallback_notes, validate_package_part,
    validate_package_part_with_mime, validate_package_relationships,
};

/// Authored links may target a slide anchor or an explicit, approved URI scheme.
pub fn safe_hyperlink(href: &str) -> bool {
    if href.is_empty()
        || href.trim() != href
        || href
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\'' | '<' | '>'))
    {
        return false;
    }
    if href.starts_with('#') {
        return href.len() > 1;
    }
    if href.chars().any(|c| c.is_ascii_whitespace()) {
        return false;
    }
    let Some((scheme, rest)) = href.split_once(':') else {
        return false;
    };
    !rest.is_empty()
        && ["http", "https", "mailto", "tel"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
}

pub const MAX_ZIP_PART_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ZIP_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

/// Shared decompressed-byte budget. Charge actual reads, not only ZIP metadata.
pub fn read_zip_part(reader: impl Read, declared: u64, remaining: &mut u64) -> io::Result<Vec<u8>> {
    let limit = limits().zip_part_bytes.min(*remaining);
    if declared > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ZIP decompression limit exceeded",
        ));
    }
    let mut bytes = Vec::with_capacity(declared.min(4 * 1024 * 1024) as usize);
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ZIP decompression limit exceeded",
        ));
    }
    *remaining -= bytes.len() as u64;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyperlink_scheme_is_allowlisted() {
        for href in [
            "https://example.org",
            "HTTP://example.org",
            "mailto:a@b.test",
            "#slide-2",
        ] {
            assert!(safe_hyperlink(href));
        }
        for href in [
            "javascript:alert(1)",
            "data:text/html,test",
            "file:///tmp/a",
            "//host/a",
            " javaScript:x",
            "java\nscript:x",
            "https://example.org/\"onload=\"alert(1)",
            "https://example.org/'><script>",
            "https://example.org/with space",
            "",
        ] {
            assert!(!safe_hyperlink(href));
        }
    }

    #[test]
    fn zip_budget_checks_actual_bytes_and_metadata() {
        let mut remaining = 4;
        assert!(read_zip_part(&b"abc"[..], 3, &mut remaining).is_ok());
        assert_eq!(remaining, 1);
        assert!(read_zip_part(&b"ab"[..], 0, &mut remaining).is_err());
        assert!(read_zip_part(&b""[..], 2, &mut remaining).is_err());
    }

    #[test]
    fn none_root_does_not_read_cwd_on_disk() {
        assert!(read_asset(None, std::path::Path::new("Cargo.toml")).is_err());
        assert!(safe_hyperlink("#Code Blocks"));
    }

    #[test]
    fn slide_size_rejects_non_finite_and_extreme_dimensions() {
        use crate::document::SlideSize;
        for raw in ["NaNxInf", "-100x500", "0x540", "20000x20000"] {
            assert_eq!(SlideSize::parse(raw), SlideSize::WIDESCREEN_16_9, "{raw}");
        }
        assert_eq!(
            SlideSize::parse("1x1"),
            SlideSize {
                width_pt: 1.0,
                height_pt: 1.0
            }
        );
    }
}
