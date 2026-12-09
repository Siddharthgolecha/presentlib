use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_style::style_deck;

use crate::pipeline::CliResult;

#[derive(Args)]
pub(crate) struct InspectArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Optional corporate .pptx or .potx template to inherit theme, masters, and layouts from
    #[arg(long)]
    template: Option<PathBuf>,
    /// Dump the resolved LayoutTree instead of the pre-layout DocumentIR
    #[arg(long)]
    layout: bool,
}

pub(crate) fn run(args: InspectArgs) -> CliResult<ExitCode> {
    let mut deck = parse_deck_file(&args.input)?;
    crate::pipeline::apply_template_override(&mut deck, args.template.as_deref())?;
    if args.layout {
        let styled = style_deck(&deck);
        let laid = layout_deck_with(
            &styled,
            LayoutOptions {
                base_dir: args.input.parent(),
                ..Default::default()
            },
        );
        println!("{}", serde_json::to_string_pretty(&laid)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&deck)?);
    }
    Ok(ExitCode::SUCCESS)
}
