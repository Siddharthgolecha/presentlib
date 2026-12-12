use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Args;
use presentlib_layout::LayoutDeck;
use presentlib_pptx::write_pptx_file;
use presentlib_svg::{SvgOptions, render_deck_svgs};

use crate::diagrams::DiagramHost;
use crate::pipeline::{CliResult, compile_layout_with, has_errors, print_diagnostics};
use presentlib_layout::LayoutOptions;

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
    let host = DiagramHost::load(args.diagram_config.as_deref())?;
    let laid = compile_layout_with(
        &args.input,
        &args.css,
        args.template.as_deref(),
        LayoutOptions {
            base_dir: args.input.parent(),
            ..Default::default()
        },
        Some(&host),
    )?;

    print_diagnostics(&laid.diagnostics);
    if has_errors(&laid.diagnostics) || (args.strict && !laid.diagnostics.is_empty()) {
        return Ok(ExitCode::FAILURE);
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

    if let Some(svg_dir) = args.svg {
        let opts = SvgOptions {
            show_boxes: args.show_boxes,
            base_dir: args.input.parent().map(PathBuf::from),
        };
        write_svgs(&laid, &svg_dir, opts)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn write_svgs(laid: &LayoutDeck, dir: &std::path::Path, opts: SvgOptions) -> CliResult<()> {
    std::fs::create_dir_all(dir)?;
    for (idx, svg) in render_deck_svgs(laid, opts).iter().enumerate() {
        let path = dir.join(format!("slide-{}.svg", idx + 1));
        std::fs::write(&path, svg)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}
