//! `presentlib template ...`: describe a corporate template and its sample slides for whoever
//! writes on it.

mod approve;
mod brief;
mod build;
mod diff;
mod extract;
mod inspect;
mod migrate;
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
    /// Turn one of the template's sample slides into starter HTML and CSS
    ExtractSlide(extract::ExtractArgs),
    /// Approve a sample slide for verbatim reuse in template-policy.json
    ApproveSlide(approve::ApproveArgs),
    /// Write a deck's `<layout>` elements as real layouts into a copy of a template
    Build(build::BuildArgs),
    /// Show how one template revision's layouts map onto the next
    Diff(diff::DiffArgs),
    /// Move a deck to a new template revision
    Migrate(migrate::MigrateArgs),
}

pub(crate) fn run(args: TemplateArgs) -> CliResult<ExitCode> {
    match args.command {
        TemplateCommand::Inspect(args) => inspect::run(args),
        TemplateCommand::ExtractSlide(args) => extract::run(args),
        TemplateCommand::ApproveSlide(args) => approve::run(args),
        TemplateCommand::Build(args) => build::run(args),
        TemplateCommand::Diff(args) => diff::run(args),
        TemplateCommand::Migrate(args) => migrate::run(args),
    }
}
