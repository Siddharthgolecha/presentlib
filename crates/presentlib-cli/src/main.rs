mod commands;
mod diagrams;
mod pipeline;

use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};
use std::path::PathBuf;

use commands::{build, decompile, dev, init, inspect, lint, render, template, verify};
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
    /// Wall-clock budget in milliseconds for deck scripts and template expansion.
    #[arg(long, global = true, value_parser = clap::value_parser!(u64).range(1..=60_000))]
    script_timeout_ms: Option<u64>,
    /// Maximum number of iterations per p-for, still subject to compiler node and byte budgets.
    #[arg(long, global = true, value_parser = clap::value_parser!(u64).range(1..=100_000))]
    template_iterations: Option<u64>,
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
    /// Render a deck to SVG previews without writing a .pptx
    Render(render::RenderArgs),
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
    /// Describe a corporate template for the decks written on it
    Template(template::TemplateArgs),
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
    let mut limits = ResourceLimits::default();
    if let Some(ms) = cli.script_timeout_ms {
        limits.script_timeout = std::time::Duration::from_millis(ms);
    }
    if let Some(iterations) = cli.template_iterations {
        limits.template_iterations = iterations;
    }
    CompileOptions {
        security,
        limits,
        ..CompileOptions::default()
    }
    .run(|| match cli.command {
        Commands::Dev(args) => dev::run(args),
        Commands::Build(args) => build::run(args),
        Commands::Render(args) => render::run(args),
        Commands::Lint(args) => lint::run(args),
        Commands::Inspect(args) => inspect::run(args),
        Commands::Init(args) => init::run(args),
        Commands::Verify(args) => verify::run(args),
        Commands::Decompile(args) => decompile::run(args),
        Commands::Template(args) => template::run(args),
    })
}
