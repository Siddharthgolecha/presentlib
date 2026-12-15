use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::Args;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::write_pptx_file;
use presentlib_style::style_deck;

use crate::diagrams::process;
use crate::pipeline::{CliResult, file_stem_or_deck, has_errors, parent_or_cwd, print_diagnostics};

#[derive(Args)]
pub(crate) struct VerifyArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Output directory for .pptx and rendered PDF
    #[arg(short, long)]
    output: Option<PathBuf>,
}

pub(crate) fn run(args: VerifyArgs) -> CliResult<ExitCode> {
    if !presentlib_ir::security::allows_external_diagrams() {
        return Err(
            "the compiler security profile disables external verification processes".into(),
        );
    }
    let dir = args
        .output
        .unwrap_or_else(|| parent_or_cwd(&args.input).join("verify"));
    std::fs::create_dir_all(&dir)?;

    let deck = parse_deck_file(&args.input)?;
    let styled = style_deck(&deck);
    let laid = layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir: args.input.parent(),
            ..Default::default()
        },
    );
    print_diagnostics(&laid.diagnostics);
    if has_errors(&laid.diagnostics) {
        return Ok(ExitCode::FAILURE);
    }

    let pptx_path = dir.join(format!("{}.pptx", file_stem_or_deck(&args.input)));
    write_pptx_file(&laid, &pptx_path, args.input.parent())?;
    println!("wrote {}", pptx_path.display());

    render_pdf_with_libreoffice(&pptx_path, &dir)?;
    println!("rendered ground-truth PDF in {}", dir.display());
    Ok(ExitCode::SUCCESS)
}

fn render_pdf_with_libreoffice(
    pptx_path: &std::path::Path,
    out_dir: &std::path::Path,
) -> CliResult<()> {
    // Absolute paths cannot be interpreted as command-line options.
    let pptx_path = pptx_path.canonicalize()?;
    let out_dir = out_dir.canonicalize()?;
    let work = tempfile::tempdir()?;
    let staged_pdf = work
        .path()
        .join(pptx_path.file_name().ok_or("PPTX input has no filename")?)
        .with_extension("pdf");
    let mut cmd = Command::new("soffice");
    cmd.args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(work.path())
        .arg(&pptx_path);
    let invocation = process::Invocation {
        work: work.path(),
        input: None,
        output_file: Some(&staged_pdf),
    };
    process::run_with_timeout(
        cmd,
        invocation,
        presentlib_ir::security::limits().verifier_timeout,
    )
    .map_err(|error| format!("LibreOffice verification failed: {error}"))?;
    if !staged_pdf.is_file() {
        return Err("LibreOffice did not produce a PDF".into());
    }
    let name = staged_pdf.file_name().ok_or("PDF output has no filename")?;
    std::fs::copy(&staged_pdf, out_dir.join(name))?;
    Ok(())
}
