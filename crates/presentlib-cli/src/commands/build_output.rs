use crate::pipeline::CliResult;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use presentlib_layout::{LayoutDeck, LoadedFont};
use std::collections::HashMap;
use std::path::Path;

const MAX_EXPORT_RASTER_PIXELS: u64 = 64 * 1024 * 1024;

pub(crate) fn allowed_usvg_image_data(mime: &str, bytes: &[u8]) -> bool {
    if mime.to_ascii_lowercase().contains("svg") {
        return std::str::from_utf8(bytes).is_ok_and(presentlib_ir::security::safe_svg);
    }
    if let Some((w, h)) = presentlib_layout::image_dimensions_from_bytes(bytes, "") {
        return u64::from(w).saturating_mul(u64::from(h)) <= MAX_EXPORT_RASTER_PIXELS;
    }
    true
}

/// How slides are rasterised: the scale, where relative images come from, and extra fonts.
#[derive(Clone, Copy)]
pub(super) struct PngExport<'a> {
    pub(super) scale: f32,
    pub(super) asset_dir: Option<&'a Path>,
    pub(super) loaded_fonts: &'a [LoadedFont],
}

pub(super) fn write_pngs(svgs: &[String], dir: &Path, export: PngExport<'_>) -> CliResult<()> {
    let PngExport {
        scale,
        asset_dir,
        loaded_fonts,
    } = export;
    std::fs::create_dir_all(dir)?;
    let mut options = resvg::usvg::Options::default();
    load_export_fonts(&mut options, loaded_fonts);
    let default_data = resvg::usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_data = Box::new(move |mime, data, opts| {
        if !allowed_usvg_image_data(mime, &data) {
            return None;
        }
        default_data(mime, data, opts)
    });
    let default_str_data = resvg::usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_string = Box::new(move |href, opts| {
        let (mime, bytes) = presentlib_ir::security::read_image(asset_dir, href)?;
        if !allowed_usvg_image_data(mime, &bytes) {
            return None;
        }
        default_str_data(mime, bytes.into(), opts)
    });
    for (index, svg) in svgs.iter().enumerate() {
        const MAX_PNG_RGBA_BYTES: u64 = 256 * 1024 * 1024;
        let tree = resvg::usvg::Tree::from_str(svg, &options)?;
        let width = checked_dimension(tree.size().width(), scale)?;
        let height = checked_dimension(tree.size().height(), scale)?;
        if u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4)
            > MAX_PNG_RGBA_BYTES
        {
            return Err("PNG pixel buffer exceeds 256 MiB limit".into());
        }
        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
            .ok_or("PNG dimensions exceed supported allocation limits")?;
        let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, transform, &mut pixmap.as_mut());
        let path = dir.join(format!("slide-{}.png", index + 1));
        pixmap.save_png(&path)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn load_export_fonts<'a>(options: &mut resvg::usvg::Options<'a>, loaded_fonts: &'a [LoadedFont]) {
    presentlib_svg::install_font_aliases(options, loaded_fonts);
    load_base_fonts(options.fontdb_mut());
}

fn load_base_fonts(db: &mut resvg::usvg::fontdb::Database) {
    use cosmic_text::fontdb::Family;
    if presentlib_ir::security::allows_filesystem_assets() {
        db.load_system_fonts();
    }
    let bundled = presentlib_fonts::bundled_database();
    for face in bundled.faces().filter(|face| face.index == 0) {
        bundled.with_face_data(face.id, |bytes, _| db.load_font_data(bytes.to_vec()));
    }
    // usvg attempts the generic serif family when the requested font is absent.
    // Its default family names are unavailable on some platforms.
    db.set_serif_family(bundled.family_name(&Family::Serif));
    db.set_sans_serif_family(bundled.family_name(&Family::SansSerif));
    db.set_monospace_family(bundled.family_name(&Family::Monospace));
}

pub(super) fn checked_dimension(points: f32, scale: f32) -> CliResult<u32> {
    let pixels = points * scale;
    if !pixels.is_finite() || pixels < 1.0 || pixels.ceil() > 32_767.0 {
        return Err(format!(
            "scaled SVG dimension {pixels} is outside supported PNG range 1..=32767"
        )
        .into());
    }
    Ok(pixels.ceil() as u32)
}

pub(super) fn write_pdf(
    deck: &LayoutDeck,
    svgs: &[String],
    path: &Path,
    asset_dir: Option<&Path>,
) -> CliResult<()> {
    let mut alloc = Ref::new(1);
    let catalog_ref = alloc.bump();
    let pages_ref = alloc.bump();
    let page_refs: Vec<_> = deck.slides.iter().map(|_| alloc.bump()).collect();
    let mut pdf = Pdf::new();
    pdf.catalog(catalog_ref).pages(pages_ref);
    let page_count = i32::try_from(page_refs.len()).map_err(|_| "too many slides for PDF")?;
    pdf.pages(pages_ref)
        .count(page_count)
        .kids(page_refs.iter().copied());
    let mut options = svg2pdf::usvg::Options::default();
    for font in &deck.loaded_fonts {
        options.fontdb_mut().load_font_data(font.bytes.clone());
    }
    load_base_fonts(options.fontdb_mut());
    let default_data = svg2pdf::usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_data = Box::new(move |mime, data, opts| {
        if !allowed_usvg_image_data(mime, &data) {
            return None;
        }
        default_data(mime, data, opts)
    });
    let default_str_data = svg2pdf::usvg::ImageHrefResolver::default_data_resolver();
    options.image_href_resolver.resolve_string = Box::new(move |href, opts| {
        let (mime, bytes) = presentlib_ir::security::read_image(asset_dir, href)?;
        if !allowed_usvg_image_data(mime, &bytes) {
            return None;
        }
        default_str_data(mime, bytes.into(), opts)
    });
    for ((slide, svg), page_ref) in deck.slides.iter().zip(svgs).zip(page_refs) {
        let tree = svg2pdf::usvg::Tree::from_str(svg, &options)?;
        let (chunk, xobject_ref) = svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default())
            .map_err(|error| {
                format!(
                    "failed to convert slide {} to PDF: {error}",
                    slide.index + 1
                )
            })?;
        let mut mapping = HashMap::new();
        let chunk = chunk.renumber(|old| *mapping.entry(old).or_insert_with(|| alloc.bump()));
        let xobject_ref = *mapping
            .get(&xobject_ref)
            .ok_or("PDF backend omitted slide form object")?;
        pdf.extend(&chunk);
        let content_ref = alloc.bump();
        let mut page = pdf.page(page_ref);
        page.parent(pages_ref)
            .media_box(Rect::new(0.0, 0.0, slide.width_pt, slide.height_pt))
            .contents(content_ref);
        let mut resources = page.resources();
        resources.x_objects().pair(Name(b"Slide"), xobject_ref);
        resources.finish();
        page.finish();
        let mut content = Content::new();
        let sx = slide.width_pt / (tree.size().width() * 0.75);
        let sy = slide.height_pt / (tree.size().height() * 0.75);
        content
            .transform([sx, 0.0, 0.0, sy, 0.0, 0.0])
            .x_object(Name(b"Slide"));
        pdf.stream(content_ref, &content.finish());
    }
    std::fs::write(path, pdf.finish())?;
    println!("wrote {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_paths_cannot_escape_asset_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("assets");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("inside.png"), b"inside").unwrap();
        let outside = temp.path().join("outside.png");
        std::fs::write(&outside, b"outside").unwrap();
        let root = root.canonicalize().unwrap();
        assert!(presentlib_ir::security::read_asset(Some(&root), Path::new("inside.png")).is_ok());
        assert!(
            presentlib_ir::security::read_asset(Some(&root), Path::new("../outside.png")).is_err()
        );
        assert!(presentlib_ir::security::read_asset(Some(&root), &outside).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("link.png")).unwrap();
            assert!(
                presentlib_ir::security::read_asset(Some(&root), Path::new("link.png")).is_err()
            );
        }
    }

    #[test]
    fn export_raster_guard_rejects_oversized_png_and_unsafe_svg() {
        // Minimal valid PNG signature + IHDR chunk (20000x20000 px = 400M px > 64M limit)
        let mut png = Vec::from(*b"\x89PNG\r\n\x1a\n");
        png.extend_from_slice(&13u32.to_be_bytes());
        let mut ihdr = Vec::from(*b"IHDR");
        ihdr.extend_from_slice(&20_000u32.to_be_bytes());
        ihdr.extend_from_slice(&20_000u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        let mut crc = !0u32;
        for &b in &ihdr {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&(!crc).to_be_bytes());
        assert!(!allowed_usvg_image_data("image/png", &png));
        assert!(!allowed_usvg_image_data(
            "image/svg+xml",
            br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#
        ));
    }
}
