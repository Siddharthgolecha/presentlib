use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::{native_host_options, parse_deck_file_with_options};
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
    /// Print the available template layouts and native authoring attributes.
    #[arg(long, conflicts_with = "layout")]
    native: bool,
}

pub(crate) fn run(args: InspectArgs) -> CliResult<ExitCode> {
    let deck =
        parse_deck_file_with_options(&args.input, &native_host_options(args.template.as_deref()))?;
    if args.native {
        let templates = deck.template_pkg.as_ref().map(|package| &package.layouts);
        let mut features = std::collections::BTreeMap::new();
        for slide in &deck.slides {
            super::native_report::count_authored(&slide.root, &mut features);
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "template_layouts": templates,
                "authored_native_attributes": features,
                "diagnostics": deck.diagnostics,
            }))?
        );
    } else if args.layout {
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
