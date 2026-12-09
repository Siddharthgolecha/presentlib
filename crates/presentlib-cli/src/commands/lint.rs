use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;

use crate::pipeline::{CliResult, compile_layout, print_diagnostics};

#[derive(Args)]
pub(crate) struct LintArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Fail with non-zero exit code if any warning is emitted
    #[arg(long)]
    strict: bool,
}

pub(crate) fn run(args: LintArgs) -> CliResult<ExitCode> {
    let laid = compile_layout(&args.input, &args.css)?;
    print_diagnostics(&laid.diagnostics);
    if laid.diagnostics.is_empty() {
        println!("ok: no layout warnings ({} slides)", laid.slides.len());
        return Ok(ExitCode::SUCCESS);
    }
    Ok(if args.strict {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
