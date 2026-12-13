mod commands;
mod diagrams;
mod pipeline;

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use presentlib_ir::security::{CompileOptions, SecurityPolicy};
use std::path::PathBuf;

use commands::{build, decompile, dev, init, inspect, lint, verify};
use pipeline::CliResult;

#[derive(Parser)]
#[command(
    name = "presentlib",
    version,
    about = "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
)]
struct Cli {
    /// Bound deck-authored filesystem, script, and subprocess access.
    #[arg(long, global = true, value_enum, default_value_t = Profile::TrustedLocal)]
    security: Profile,
    /// Additional host-approved local directory for trusted deck assets (repeatable).
    #[arg(long, global = true)]
    asset_root: Vec<PathBuf>,
    /// Allow emitted SVG images to reference HTTP(S) resources when viewed.
    #[arg(long, global = true)]
    allow_network_images: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, ValueEnum)]
enum Profile {
    TrustedLocal,
    Restricted,
    Untrusted,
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
    let mut security = match cli.security {
        Profile::TrustedLocal => SecurityPolicy::trusted_local(),
        Profile::Restricted => SecurityPolicy::restricted(),
        Profile::Untrusted => SecurityPolicy::untrusted(),
    };
    for root in cli.asset_root {
        security = security.with_external_asset_root(root)?;
    }
    if cli.allow_network_images {
        security = security.with_network_image_references()?;
    }
    CompileOptions {
        security,
        ..CompileOptions::default()
    }
    .run(|| match cli.command {
        Commands::Dev(args) => dev::run(args),
        Commands::Build(args) => build::run(args),
        Commands::Lint(args) => lint::run(args),
        Commands::Inspect(args) => inspect::run(args),
        Commands::Init(args) => init::run(args),
        Commands::Verify(args) => verify::run(args),
        Commands::Decompile(args) => decompile::run(args),
    })
}
