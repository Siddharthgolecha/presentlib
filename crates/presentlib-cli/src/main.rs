mod commands;
mod diagrams;
mod pipeline;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use commands::{build, decompile, dev, init, inspect, lint, verify};
use pipeline::CliResult;

#[derive(Parser)]
#[command(
    name = "presentlib",
    version,
    about = "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start a live-reloading SVG preview studio with instant hot-reload
    Dev(dev::DevArgs),
    /// Compile an HTML slide deck to native .pptx (and optional SVG previews)
    Build(build::BuildArgs),
    /// Check a slide deck for text overflow or out-of-bounds layout warnings
    Lint(lint::LintArgs),
    /// Inspect the compiled internal IR or resolved LayoutTree as JSON
    Inspect(inspect::InspectArgs),
    /// Scaffold a starter HTML + CSS + JS slide deck project
    Init(init::InitArgs),
    /// Build .pptx and render a PDF via LibreOffice (if installed)
    Verify(verify::VerifyArgs),
    /// Decompile a .pptx file into editable presentlib HTML + CSS + JS source
    Decompile(decompile::DecompileArgs),
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> CliResult<ExitCode> {
    match cli.command {
        Commands::Dev(args) => dev::run(args),
        Commands::Build(args) => build::run(args),
        Commands::Lint(args) => lint::run(args),
        Commands::Inspect(args) => inspect::run(args),
        Commands::Init(args) => init::run(args),
        Commands::Verify(args) => verify::run(args),
        Commands::Decompile(args) => decompile::run(args),
    }
}
