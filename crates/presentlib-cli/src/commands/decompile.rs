use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Args;
use presentlib_decompile::{
    DecompileOptions, DecompileReport, LayoutMode, RoundTripReport, decompile_pptx_file,
};

use crate::pipeline::{CliResult, file_stem_or_deck, parent_or_cwd};

#[derive(Args)]
pub(crate) struct DecompileArgs {
    /// Path to the input .pptx file
    input: PathBuf,
    /// Output project directory (defaults to `<input-stem>-decompiled`)
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Emit each slide into its own file under slides/slide-NN.html
    #[arg(long)]
    split_slides: bool,
    /// Use pure absolute positioning (skip flex/grid layout inference)
    #[arg(long)]
    exact: bool,
    /// Emit semantic flex/grid HTML plus an exact-overrides.css layer for 1:1 positioning
    #[arg(long)]
    exact_overrides: bool,
    /// Optional path to write a JSON fidelity & warning report
    #[arg(long)]
    report: Option<PathBuf>,
    /// Re-compile the emitted deck and report parse, layout, and geometry fidelity
    #[arg(long)]
    verify_roundtrip: bool,
    /// Fail with non-zero exit code if any unsupported OOXML warning is emitted
    #[arg(long)]
    strict: bool,
}

impl DecompileArgs {
    fn layout_mode(&self) -> LayoutMode {
        if self.exact {
            LayoutMode::Exact
        } else if self.exact_overrides {
            LayoutMode::HybridWithExactOverrides
        } else {
            LayoutMode::Hybrid
        }
    }

    fn output_dir(&self) -> PathBuf {
        self.output.clone().unwrap_or_else(|| {
            parent_or_cwd(&self.input)
                .join(format!("{}-decompiled", file_stem_or_deck(&self.input)))
        })
    }
}

pub(crate) fn run(args: DecompileArgs) -> CliResult<ExitCode> {
    let started = Instant::now();
    let out_dir = args.output_dir();
    let opts = DecompileOptions {
        split_slides: args.split_slides,
        layout_mode: args.layout_mode(),
        extract_data_js: true,
        verify_roundtrip: args.verify_roundtrip,
    };

    let report = decompile_pptx_file(&args.input, &out_dir, &opts)?;

    print_summary(
        &args,
        &out_dir,
        &report,
        started.elapsed().as_secs_f64() * 1000.0,
    );
    print_warnings(&report);
    if let Some(roundtrip) = &report.roundtrip {
        print_roundtrip(roundtrip);
    }
    if let Some(report_path) = &args.report {
        write_report(report_path, &report)?;
    }
    println!(
        "\nNext steps:\n  presentlib dev {}\n  presentlib build {}",
        out_dir.join("deck.html").display(),
        out_dir.join("deck.html").display()
    );

    let has_blocking_warnings = args.strict && !report.warnings.is_empty();
    let roundtrip_failed = report.roundtrip.as_ref().is_some_and(|rt| !rt.compile_ok);
    Ok(if has_blocking_warnings || roundtrip_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn print_summary(
    args: &DecompileArgs,
    out_dir: &std::path::Path,
    rep: &DecompileReport,
    elapsed_ms: f64,
) {
    println!(
        "decompiled {} -> {} ({} slides, {:.0}x{:.0}pt in {:.1}ms)",
        args.input.display(),
        out_dir.display(),
        rep.slide_count,
        rep.slide_size_pt.0,
        rep.slide_size_pt.1,
        elapsed_ms
    );
    println!(
        "  elements: {} text, {} shapes, {} images, {} tables, {} charts, {} groups ({} transitions, {} animations)",
        rep.stats.text_boxes,
        rep.stats.shapes,
        rep.stats.images,
        rep.stats.tables,
        rep.stats.charts,
        rep.stats.groups,
        rep.stats.transitions,
        rep.stats.animations
    );
}

fn print_warnings(rep: &DecompileReport) {
    for w in &rep.warnings {
        let prefix = match (w.slide, &w.element) {
            (Some(s), Some(el)) => format!("[slide {s} · {el}]"),
            (Some(s), None) => format!("[slide {s}]"),
            _ => "[deck]".to_string(),
        };
        eprintln!("warning {prefix} ({}): {}", w.ooxml_tag, w.message);
    }
}

fn print_roundtrip(rt: &RoundTripReport) {
    if rt.compile_ok {
        let status = if rt.original_slides == rt.recompiled_slides
            && rt.overall_text_retention_pct >= 99.0
            && rt.per_slide.iter().all(|slide| {
                slide.original_elements == slide.recompiled_elements
                    && slide.max_pos_drift_pt <= 5.0
            }) {
            "OK"
        } else {
            "DIFFERS"
        };
        println!(
            "  round-trip: {status} ({} slides, {} bytes .pptx, {:.1}% text retention, {:.1}pt mean drift, {} layout warnings)",
            rt.recompiled_slides,
            rt.recompiled_pptx_bytes,
            rt.overall_text_retention_pct,
            rt.overall_mean_pos_drift_pt,
            rt.layout_warnings.len()
        );
    } else {
        eprintln!(
            "  round-trip: FAILED ({})",
            rt.error.as_deref().unwrap_or("unknown error")
        );
    }
}

fn write_report(report_path: &std::path::Path, report: &DecompileReport) -> CliResult<()> {
    if let Some(parent) = report_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(report_path, serde_json::to_string_pretty(report)?)?;
    println!("  wrote report: {}", report_path.display());
    Ok(())
}
