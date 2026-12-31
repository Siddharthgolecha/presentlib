//! Render an HTML deck to SVG previews without writing a PowerPoint package.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Args;
use presentlib_pptx::write_pptx_file;
use presentlib_svg::{DEFAULT_PREVIEW_BYTE_LIMIT, SvgOptions, render_deck_svgs_bounded};

use super::build::{self, CompileFailure, PrepareArgs};
use crate::pipeline::{CliResult, FidelityProfileArg, file_stem_or_deck};

#[derive(Args)]
pub(crate) struct RenderArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Directory for slide-N.svg files (defaults to <input-stem>-preview)
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Optional corporate .pptx or .potx template
    #[arg(long)]
    template: Option<PathBuf>,
    /// Target density for responsive picture source selection (default: 1)
    #[arg(long, default_value = "1")]
    image_density: f32,
    /// Draw dashed layout bounding-box overlays in SVG output
    #[arg(long)]
    show_boxes: bool,
    /// Hide entrance-animated objects in the SVG previews
    #[arg(long)]
    initial_preview: bool,
    /// Fail if any layout overflow or bounds warning is emitted
    #[arg(long)]
    strict: bool,
    /// Fail if unsupported HTML or CSS inputs are skipped or lowered
    #[arg(long)]
    fail_on_unsupported: bool,
    /// Skip the template checks that --strict runs on a templated deck
    #[arg(long, conflicts_with = "fidelity")]
    no_template_fidelity: bool,
    /// Select template checks: strict, guided, or brand-only
    #[arg(long, value_enum, conflicts_with = "no_template_fidelity")]
    fidelity: Option<FidelityProfileArg>,
    /// Local configuration for optional draw.io, Mermaid and custom diagram providers
    #[arg(long)]
    diagram_config: Option<PathBuf>,
}

pub(crate) fn run(args: RenderArgs) -> CliResult<ExitCode> {
    let started = Instant::now();
    let output = args
        .output
        .unwrap_or_else(|| default_output_dir(&args.input));
    let mut prepared = build::prepare(PrepareArgs {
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
    if let Some(failure) = prepared.failure {
        report_failure(failure, &output);
        return Ok(ExitCode::FAILURE);
    }

    let layout = &mut prepared.layout;
    build::check_reused_previews(layout, args.input.parent())?;
    if layout.template_pkg.is_some() {
        // Template preview artwork is read back from a generated package. Keep that package
        // private to this command and let the temporary directory remove it after rendering.
        let scratch = tempfile::tempdir()?;
        let package = scratch.path().join("template-preview.pptx");
        write_pptx_file(layout, &package, args.input.parent())?;
        build::template_preview::add_artwork(layout, &package)?;
        write_previews(
            layout,
            &args.input,
            &output,
            args.show_boxes,
            args.initial_preview,
        )?;
    } else {
        write_previews(
            layout,
            &args.input,
            &output,
            args.show_boxes,
            args.initial_preview,
        )?;
    }
    println!(
        "rendered {} slides in {:.1}ms",
        layout.slides.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(ExitCode::SUCCESS)
}

fn write_previews(
    layout: &presentlib_layout::LayoutDeck,
    input: &Path,
    output: &Path,
    show_boxes: bool,
    initial_preview: bool,
) -> CliResult<()> {
    let options = SvgOptions {
        show_boxes,
        initial_animation_state: initial_preview,
        base_dir: input.parent().map(PathBuf::from),
        ..Default::default()
    };
    let svgs = render_deck_svgs_bounded(layout, options, DEFAULT_PREVIEW_BYTE_LIMIT)?;
    build::write_svgs(&svgs, output)
}

fn default_output_dir(input: &Path) -> PathBuf {
    input.with_file_name(format!("{}-preview", file_stem_or_deck(input)))
}

fn report_failure(failure: CompileFailure, output: &Path) {
    eprintln!(
        "error: render stopped ({}); no new SVG previews were written to {}. Existing files there may be from a previous render.",
        failure.message(),
        output.display()
    );
}
