use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::Args;
use presentlib_pptx::write_pptx_file;

use crate::diagrams::process;
use crate::pipeline::{CliResult, file_stem_or_deck, has_errors, print_diagnostics};

#[derive(Args)]
pub(crate) struct VerifyArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Output directory for .pptx and rendered PDF
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable).
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Corporate .pptx or .potx template used to compile the deck.
    #[arg(long)]
    template: Option<PathBuf>,
    /// Check generated package features and compare a decompile/rebuild.
    #[arg(long)]
    native: bool,
    /// Fail if native signatures, animations, transitions or audio change on rebuild.
    #[arg(long, requires = "native")]
    fail_on_loss: bool,
    /// Print the native package report as JSON.
    #[arg(long, requires = "native")]
    json: bool,
}

pub(crate) fn run(args: VerifyArgs) -> CliResult<ExitCode> {
    if !args.native && !presentlib_ir::security::allows_external_diagrams() {
        return Err(
            "the compiler security profile disables external verification processes".into(),
        );
    }
    let temporary = (args.native && args.output.is_none())
        .then(tempfile::tempdir)
        .transpose()?;
    let dir = args.output.unwrap_or_else(|| {
        temporary.as_ref().map_or_else(
            || PathBuf::from("verify").join(file_stem_or_deck(&args.input)),
            |work| work.path().to_owned(),
        )
    });
    std::fs::create_dir_all(&dir)?;

    let laid = crate::pipeline::compile_layout(&args.input, &args.css, args.template.as_deref())?;
    print_diagnostics(&laid.diagnostics);
    if has_errors(&laid.diagnostics) {
        return Ok(ExitCode::FAILURE);
    }

    let pptx_path = dir.join(format!("{}.pptx", file_stem_or_deck(&args.input)));
    write_pptx_file(&laid, &pptx_path, args.input.parent())?;
    if args.native {
        let report = super::native_report::check(&pptx_path, laid)?;
        if args.json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            super::native_report::print(&report);
        }
        return Ok(
            if report.rebuild_error.is_some() || (args.fail_on_loss && report.has_loss()) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            },
        );
    }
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
