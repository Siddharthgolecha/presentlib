//! `presentlib template ...`: describe a corporate template for whoever writes on it.

mod brief;
mod inspect;
mod previews;

use std::process::ExitCode;

use clap::{Args, Subcommand};

use crate::pipeline::CliResult;

pub(crate) use brief::Brief;
pub(crate) use inspect::write_brief;

#[derive(Args)]
pub(crate) struct TemplateArgs {
    #[command(subcommand)]
    command: TemplateCommand,
}

#[derive(Subcommand)]
enum TemplateCommand {
    /// Describe a template's layouts, theme, regions and sample slides
    Inspect(inspect::InspectArgs),
}

pub(crate) fn run(args: TemplateArgs) -> CliResult<ExitCode> {
    match args.command {
        TemplateCommand::Inspect(args) => inspect::run(args),
    }
}
