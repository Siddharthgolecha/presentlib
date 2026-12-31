pub(crate) mod template_preview;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use crate::commands::build::output::{PngExport, write_pdf, write_pngs};
use clap::Args;
use presentlib_pptx::write_pptx_file;
use presentlib_svg::{DEFAULT_PREVIEW_BYTE_LIMIT, SvgOptions, render_deck_svgs_bounded};

use crate::pipeline::{CliResult, FidelityProfileArg};
use presentlib_layout::LayoutDeck;

pub(crate) struct PrepareArgs<'a> {
    pub(crate) input: &'a std::path::Path,
    pub(crate) css: &'a [PathBuf],
    pub(crate) template: Option<&'a std::path::Path>,
    pub(crate) image_density: f32,
    pub(crate) diagram_config: Option<&'a std::path::Path>,
    pub(crate) strict: bool,
    pub(crate) fail_on_unsupported: bool,
    pub(crate) no_template_fidelity: bool,
    pub(crate) fidelity: Option<FidelityProfileArg>,
}

#[derive(Clone, Copy)]
pub(crate) enum CompileFailure {
    Errors,
    TemplateConformance,
    StrictWarnings,
}

pub(crate) struct PreparedDeck {
    pub(crate) layout: LayoutDeck,
    pub(crate) failure: Option<CompileFailure>,
}

/// Shared compilation and policy checks for native builds and preview-only renders.
pub(crate) fn prepare(args: PrepareArgs<'_>) -> CliResult<PreparedDeck> {
    if !args.image_density.is_finite() || args.image_density <= 0.0 {
        return Err("--image-density must be a finite number greater than zero".into());
    }
    let host = crate::diagrams::DiagramHost::load(args.diagram_config)?;
    let mut layout = crate::pipeline::compile_layout_with(
        crate::pipeline::DeckSource {
            input: args.input,
            extra_css: args.css,
            template: args.template,
        },
        presentlib_layout::LayoutOptions {
            base_dir: args.input.parent(),
            image_density: Some(args.image_density),
            ..Default::default()
        },
        Some(&host),
    )?;

    super::lint::check_slide_links(&mut layout);
    crate::pipeline::check_template_reuse(&mut layout, args.input)?;
    let selected = crate::pipeline::selected_fidelity_profile(
        args.input,
        layout.template_pkg.is_some(),
        args.fidelity,
        args.strict,
        false,
        args.no_template_fidelity,
    )?;
    let conformance = if let Some((profile, explicit, _)) = selected {
        crate::pipeline::run_template_conformance(&mut layout, args.input, explicit, profile)?
    } else {
        None
    };
    if args.fail_on_unsupported {
        crate::pipeline::enforce_compatibility(&mut layout.diagnostics);
    }
    crate::pipeline::print_diagnostics(&layout.diagnostics);
    if let Some(result) = &conformance {
        println!("{}", result.summary);
    }

    let profile_failed = conformance.as_ref().is_some_and(|result| result.failed)
        && selected.is_some_and(|(_, _, gate)| gate);
    let failure = if crate::pipeline::has_errors(&layout.diagnostics) {
        Some(CompileFailure::Errors)
    } else if profile_failed {
        Some(CompileFailure::TemplateConformance)
    } else if args.strict && crate::pipeline::has_strict_diagnostics(&layout.diagnostics) {
        Some(CompileFailure::StrictWarnings)
    } else {
        None
    };
    Ok(PreparedDeck { layout, failure })
}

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
    /// Target density for responsive picture source selection (default: 1)
    #[arg(long, default_value = "1")]
    image_density: f32,
    /// Optional output path for a multi-page vector PDF
    #[arg(long)]
    pdf: Option<PathBuf>,
    /// Draw dashed layout bounding-box overlays in SVG output
    #[arg(long)]
    show_boxes: bool,
    /// Hide entrance-animated objects in SVG, PNG and PDF previews.
    #[arg(long)]
    initial_preview: bool,
    /// Fail with non-zero exit code if any layout overflow or bounds warning is emitted. With a
    /// corporate template, also run the template checks of `lint --template-fidelity`.
    #[arg(long)]
    strict: bool,
    /// Fail if unsupported HTML or CSS inputs are skipped or lowered.
    #[arg(long)]
    fail_on_unsupported: bool,
    /// Skip the template checks that `--strict` runs on a templated deck, as
    /// `<deck template-fidelity="off">` does for one deck.
    #[arg(long, conflicts_with = "fidelity")]
    no_template_fidelity: bool,
    /// Select template checks: strict, guided, or brand-only.
    #[arg(long, value_enum, conflicts_with = "no_template_fidelity")]
    fidelity: Option<FidelityProfileArg>,
    /// Local configuration for optional draw.io, Mermaid and custom diagram providers
    #[arg(long)]
    diagram_config: Option<PathBuf>,
}

pub(crate) fn run(args: BuildArgs) -> CliResult<ExitCode> {
    let started = Instant::now();
    validate_png_scale(args.png_scale)?;
    let mut prepared = prepare(PrepareArgs {
        input: &args.input,
        css: &args.css,
        template: args.template.as_deref(),
        image_density: args.image_density,
        diagram_config: args.diagram_config.as_deref(),
        strict: args.strict,
        fail_on_unsupported: args.fail_on_unsupported,
        no_template_fidelity: args.no_template_fidelity,
        fidelity: args.fidelity,
    })?;
    let laid = &mut prepared.layout;
    let out_path = args
        .output
        .unwrap_or_else(|| args.input.with_extension("pptx"));
    if let Some(failure) = prepared.failure {
        let reason = failure.message();
        eprintln!(
            "error: build stopped ({reason}); no new PPTX was written to {}. Any existing file there is from a previous build.",
            out_path.display()
        );
        return Ok(ExitCode::FAILURE);
    }

    let render_previews = args.svg.is_some() || args.png.is_some() || args.pdf.is_some();
    if render_previews {
        check_reused_previews(&laid, args.input.parent())?;
    }

    write_pptx_file(&laid, &out_path, args.input.parent())?;
    println!(
        "wrote {} ({} slides in {:.1}ms)",
        out_path.display(),
        laid.slides.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );

    if render_previews {
        if laid.template_pkg.is_some() {
            template_preview::add_artwork(laid, &out_path)?;
        }
        let opts = SvgOptions {
            show_boxes: args.show_boxes,
            initial_animation_state: args.initial_preview,
            base_dir: args.input.parent().map(PathBuf::from),
            ..Default::default()
        };
        let svgs = render_deck_svgs_bounded(&laid, opts, DEFAULT_PREVIEW_BYTE_LIMIT)?;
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

impl CompileFailure {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Errors => "errors",
            Self::TemplateConformance => "template conformance failed",
            Self::StrictWarnings => "--strict rejected warnings",
        }
    }
}

pub(crate) fn check_reused_previews(
    laid: &LayoutDeck,
    base_dir: Option<&std::path::Path>,
) -> CliResult<()> {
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

pub(crate) fn write_svgs(svgs: &[String], dir: &std::path::Path) -> CliResult<()> {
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

#[path = "build_output.rs"]
pub(crate) mod output;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{DeckSource, compile_layout_with};
    use image::{ImageBuffer, Rgba};
    use presentlib_layout::LayoutOptions;
    use presentlib_svg::render_deck_svgs;
    use tempfile::tempdir;

    #[test]
    fn png_export_resolves_css_face_aliases() {
        let temp = tempdir().unwrap();
        let fonts = presentlib_fonts::bundled_database();
        let face = fonts
            .faces()
            .find(|face| {
                face.families
                    .iter()
                    .any(|(name, _)| name == "Liberation Mono")
                    && face.weight.0 == 400
                    && face.style == cosmic_text::fontdb::Style::Normal
            })
            .unwrap();
        let font = presentlib_layout::LoadedFont {
            family: "Presentlib PNG Alias".into(),
            weight: presentlib_ir::Weight::Regular,
            italic: false,
            embed: false,
            ext: "ttf".into(),
            bytes: fonts
                .with_face_data(face.id, |bytes, _| bytes.to_vec())
                .unwrap(),
        };
        let svg = |name: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="60"><text x="5" y="40" font-size="28" font-family="{name}">iiiiMMMM</text></svg>"#
            )
        };
        let render = |path: &str, name: &str, loaded_fonts: &[presentlib_layout::LoadedFont]| {
            let path = temp.path().join(path);
            write_pngs(
                &[svg(name)],
                &path,
                PngExport {
                    scale: 1.0,
                    asset_dir: None,
                    loaded_fonts,
                },
            )
            .unwrap();
            std::fs::read(path.join("slide-1.png")).unwrap()
        };
        let alias = render("alias", &font.family, std::slice::from_ref(&font));
        assert_eq!(
            alias,
            render("canonical", "Liberation Mono", std::slice::from_ref(&font))
        );
        assert_ne!(alias, render("fallback", &font.family, &[]));
    }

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
            pdf_text.contains("LiberationSans"),
            "the bundled sans-serif fallback must render the unavailable font"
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
