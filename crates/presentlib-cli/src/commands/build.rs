use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use crate::commands::build::output::{PngExport, write_pdf, write_pngs};
use clap::Args;
use presentlib_pptx::write_pptx_file;
use presentlib_svg::{SvgOptions, render_deck_svgs};

use crate::diagrams::DiagramHost;
use crate::pipeline::{
    CliResult, DeckSource, compile_layout_with, has_errors, has_strict_diagnostics,
    print_diagnostics,
};
use presentlib_layout::{LayoutDeck, LayoutOptions};

#[derive(Args)]
pub(crate) struct BuildArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Output .pptx path (defaults to <input>.pptx)
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Optional corporate .pptx or .potx template to inherit theme, masters, and layouts from
    #[arg(long)]
    template: Option<PathBuf>,
    /// Optional directory to write per-slide SVG previews
    #[arg(long)]
    svg: Option<PathBuf>,
    /// Optional directory to write per-slide PNG previews
    #[arg(long)]
    png: Option<PathBuf>,
    /// PNG raster scale (1 = 96 DPI CSS pixels; default: 1)
    #[arg(long, default_value = "1")]
    png_scale: f32,
    /// Optional output path for a multi-page vector PDF
    #[arg(long)]
    pdf: Option<PathBuf>,
    /// Draw dashed layout bounding-box overlays in SVG output
    #[arg(long)]
    show_boxes: bool,
    /// Fail with non-zero exit code if any layout overflow or bounds warning is emitted
    #[arg(long)]
    strict: bool,
    /// Local configuration for optional draw.io, Mermaid and custom diagram providers
    #[arg(long)]
    diagram_config: Option<PathBuf>,
}

pub(crate) fn run(args: BuildArgs) -> CliResult<ExitCode> {
    let started = Instant::now();
    validate_png_scale(args.png_scale)?;
    let host = DiagramHost::load(args.diagram_config.as_deref())?;
    let laid = compile_layout_with(
        DeckSource {
            input: &args.input,
            extra_css: &args.css,
            template: args.template.as_deref(),
        },
        LayoutOptions {
            base_dir: args.input.parent(),
            ..Default::default()
        },
        Some(&host),
    )?;

    print_diagnostics(&laid.diagnostics);
    if has_errors(&laid.diagnostics) || (args.strict && has_strict_diagnostics(&laid.diagnostics)) {
        return Ok(ExitCode::FAILURE);
    }

    let render_previews = args.svg.is_some() || args.png.is_some() || args.pdf.is_some();
    if render_previews {
        check_reused_previews(&laid, args.input.parent())?;
    }

    let out_path = args
        .output
        .unwrap_or_else(|| args.input.with_extension("pptx"));
    write_pptx_file(&laid, &out_path, args.input.parent())?;
    println!(
        "wrote {} ({} slides in {:.1}ms)",
        out_path.display(),
        laid.slides.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );

    if render_previews {
        let opts = SvgOptions {
            show_boxes: args.show_boxes,
            base_dir: args.input.parent().map(PathBuf::from),
            ..Default::default()
        };
        let svgs = render_deck_svgs(&laid, opts);
        if let Some(svg_dir) = args.svg {
            write_svgs(&svgs, &svg_dir)?;
        }
        let asset_dir = args.input.parent().map(PathBuf::from);
        if let Some(png_dir) = args.png {
            let export = PngExport {
                scale: args.png_scale,
                asset_dir: asset_dir.as_deref(),
                loaded_fonts: &laid.loaded_fonts,
            };
            write_pngs(&svgs, &png_dir, export)?;
        }
        if let Some(pdf_path) = args.pdf {
            write_pdf(&laid, &svgs, &pdf_path, asset_dir.as_deref())?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn check_reused_previews(laid: &LayoutDeck, base_dir: Option<&std::path::Path>) -> CliResult<()> {
    let base_dir = base_dir.unwrap_or_else(|| std::path::Path::new("."));
    for slide in &laid.slides {
        let attrs = &slide.root.node.attrs;
        if let Some(source) = attrs.get("pptx") {
            let valid_preview = attrs.get("preview").is_some_and(|preview| {
                presentlib_ir::security::image_data_url(Some(base_dir), preview)
                    .is_some_and(|uri| uri.starts_with("data:"))
            });
            if !valid_preview {
                let num = slide.index + 1;
                return Err(format!("slide {num} from {source:?} needs preview= with a readable PNG, JPEG, WebP, or SVG for direct export").into());
            }
        }
    }
    Ok(())
}

fn write_svgs(svgs: &[String], dir: &std::path::Path) -> CliResult<()> {
    std::fs::create_dir_all(dir)?;
    for (idx, svg) in svgs.iter().enumerate() {
        let path = dir.join(format!("slide-{}.svg", idx + 1));
        std::fs::write(&path, svg)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn validate_png_scale(scale: f32) -> CliResult<()> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err("--png-scale must be a finite positive number".into());
    }
    Ok(())
}

pub(crate) mod output {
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
        load_export_fonts(options.fontdb_mut(), loaded_fonts);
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

    fn load_export_fonts(db: &mut resvg::usvg::fontdb::Database, loaded_fonts: &[LoadedFont]) {
        use cosmic_text::fontdb::Family;

        for font in loaded_fonts {
            db.load_font_data(font.bytes.clone());
        }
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
        load_export_fonts(options.fontdb_mut(), &deck.loaded_fonts);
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
            let (chunk, xobject_ref) =
                svg2pdf::to_chunk(&tree, svg2pdf::ConversionOptions::default()).map_err(
                    |error| {
                        format!(
                            "failed to convert slide {} to PDF: {error}",
                            slide.index + 1
                        )
                    },
                )?;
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
            assert!(
                presentlib_ir::security::read_asset(Some(&root), Path::new("inside.png")).is_ok()
            );
            assert!(
                presentlib_ir::security::read_asset(Some(&root), Path::new("../outside.png"))
                    .is_err()
            );
            assert!(presentlib_ir::security::read_asset(Some(&root), &outside).is_err());
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&outside, root.join("link.png")).unwrap();
                assert!(
                    presentlib_ir::security::read_asset(Some(&root), Path::new("link.png"))
                        .is_err()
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use presentlib_layout::LayoutOptions;
    use tempfile::tempdir;

    #[test]
    fn direct_png_and_pdf_exports_preserve_contract_assets_and_vectors() {
        let temp = tempdir().unwrap();
        let asset_dir = temp.path().join("assets");
        std::fs::create_dir_all(&asset_dir).unwrap();
        ImageBuffer::from_pixel(2, 2, Rgba([255_u8, 0, 0, 255]))
            .save(asset_dir.join("marker.png"))
            .unwrap();
        let input = temp.path().join("deck.html");
        std::fs::write(&input, r#"
            <deck title="Direct export">
              <slide><h1 style="font-family: 'Presentlib Missing Release Test Font'">Selectable text</h1><img src="assets/marker.png" width="24pt" height="24pt" /></slide>
              <slide><h1>Second slide</h1><rect width="48pt" height="24pt" fill="red" /></slide>
            </deck>
        "#).unwrap();
        let deck = compile_layout_with(
            DeckSource {
                input: &input,
                extra_css: &[],
                template: None,
            },
            LayoutOptions {
                base_dir: Some(temp.path()),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        let svg = render_deck_svgs(
            &deck,
            SvgOptions {
                base_dir: Some(temp.path().to_path_buf()),
                ..Default::default()
            },
        );
        assert_eq!(svg.len(), 2);
        assert!(svg[0].contains("Selectable text"));
        assert!(svg[0].contains("data:image/png;base64,"));

        let baseline_dir = temp.path().join("png-1x");
        let png_dir = temp.path().join("png");
        let export = |scale| PngExport {
            scale,
            asset_dir: Some(temp.path()),
            loaded_fonts: &deck.loaded_fonts,
        };
        write_pngs(&svg, &baseline_dir, export(1.0)).unwrap();
        write_pngs(&svg, &png_dir, export(2.0)).unwrap();
        for slide in 1..=2 {
            assert!(png_dir.join(format!("slide-{slide}.png")).is_file());
        }
        let png = image::open(png_dir.join("slide-1.png")).unwrap();
        let baseline = image::open(baseline_dir.join("slide-1.png")).unwrap();
        assert_eq!(png.width(), baseline.width() * 2);
        assert_eq!(png.height(), baseline.height() * 2);
        assert!(
            png.to_rgba8()
                .pixels()
                .any(|pixel| { pixel[0] > 240 && pixel[1] < 16 && pixel[2] < 16 }),
            "relative red image asset should be painted in PNG output"
        );

        let pdf_path = temp.path().join("deck.pdf");
        write_pdf(&deck, &svg, &pdf_path, Some(temp.path())).unwrap();
        let pdf = std::fs::read(&pdf_path).unwrap();
        let pdf_text = String::from_utf8_lossy(&pdf);
        assert!(
            pdf_text.contains("/Count 2"),
            "expected one PDF page per slide"
        );
        assert!(
            pdf_text.contains("/Subtype /Form"),
            "SVG should remain vector form content"
        );
        assert!(
            pdf_text.contains("/Type /Font"),
            "text should remain represented by PDF font objects"
        );
        assert!(
            pdf_text.contains("LiberationSerif"),
            "the bundled serif fallback must render the unavailable font"
        );
    }

    #[test]
    fn png_export_does_not_read_images_outside_asset_directory() {
        let temp = tempdir().unwrap();
        let assets = temp.path().join("assets");
        std::fs::create_dir(&assets).unwrap();
        ImageBuffer::from_pixel(2, 2, Rgba([255_u8, 0, 0, 255]))
            .save(temp.path().join("private.png"))
            .unwrap();
        ImageBuffer::from_pixel(2, 2, Rgba([0_u8, 255, 0, 255]))
            .save(assets.join("allowed.png"))
            .unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"
          xmlns:xlink="http://www.w3.org/1999/xlink" width="40" height="20">
          <image xlink:href="../private.png" width="20" height="20"/>
          <image xlink:href="allowed.png" x="20" width="20" height="20"/>
        </svg>"#;
        let png_dir = temp.path().join("output");
        let export = PngExport {
            scale: 1.0,
            asset_dir: Some(&assets),
            loaded_fonts: &[],
        };
        write_pngs(&[svg.to_owned()], &png_dir, export).unwrap();
        let png = image::open(png_dir.join("slide-1.png")).unwrap().to_rgba8();
        assert_eq!(png.get_pixel(10, 10)[3], 0);
        assert_eq!(png.get_pixel(30, 10).0, [0, 255, 0, 255]);
    }

    #[test]
    fn invalid_scale_and_malformed_deck_are_rejected() {
        assert!(validate_png_scale(0.0).is_err());
        assert!(validate_png_scale(f32::NAN).is_err());
        assert!(validate_png_scale(f32::INFINITY).is_err());
        assert!(output::checked_dimension(40.0, 1000.0).is_err());
        let temp = tempdir().unwrap();
        let input = temp.path().join("broken.html");
        std::fs::write(&input, [0xff, 0xfe, 0xfd]).unwrap();
        let source = DeckSource {
            input: &input,
            extra_css: &[],
            template: None,
        };
        assert!(compile_layout_with(source, LayoutOptions::default(), None).is_err());
    }
}
