use std::io::{self, Write};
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
    let json = if args.native {
        let templates = deck.template_pkg.as_ref().map(|package| &package.layouts);
        let laid = layout_deck_with(
            &style_deck(&deck),
            LayoutOptions {
                base_dir: args.input.parent(),
                ..Default::default()
            },
        );
        let features = super::native_report::authored_features(&laid);
        let mut result = serde_json::json!({
            "template_layouts": templates,
            "authored_native_attributes": super::native_report::count_authored(&features),
            "features": features,
            "diagnostics": laid.diagnostics,
        });
        let models = super::native_report::model3d::authored(&laid, args.input.parent());
        if !models.is_empty() {
            result["models3d"] = serde_json::to_value(models)?;
        }
        serde_json::to_string_pretty(&result)?
    } else if args.layout {
        let styled = style_deck(&deck);
        let laid = layout_deck_with(
            &styled,
            LayoutOptions {
                base_dir: args.input.parent(),
                ..Default::default()
            },
        );
        serde_json::to_string_pretty(&laid)?
    } else {
        serde_json::to_string_pretty(&deck)?
    };
    let mut stdout = io::stdout().lock();
    if let Err(error) = writeln!(stdout, "{json}").and_then(|()| stdout.flush())
        && error.kind() != io::ErrorKind::BrokenPipe
    {
        return Err(error.into());
    }
    Ok(ExitCode::SUCCESS)
}
