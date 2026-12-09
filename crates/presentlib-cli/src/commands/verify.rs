use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::write_pptx_file;
use presentlib_style::style_deck;

use crate::pipeline::{CliResult, file_stem_or_deck, parent_or_cwd, print_diagnostics};

#[derive(Args)]
pub(crate) struct VerifyArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Output directory for .pptx and rendered PNGs
    #[arg(short, long)]
    output: Option<PathBuf>,
}

pub(crate) fn run(args: VerifyArgs) -> CliResult<ExitCode> {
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
    let status = std::process::Command::new("soffice")
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(out_dir)
        .arg(pptx_path)
        .status();

    match status {
        Ok(st) if st.success() => Ok(()),
        Ok(st) => Err(format!("LibreOffice exited with status {st}").into()),
        Err(_) => Err(
            "LibreOffice (`soffice`) not found on PATH. Install via `brew install --cask libreoffice` to run ground-truth verification."
                .into(),
        ),
    }
}
