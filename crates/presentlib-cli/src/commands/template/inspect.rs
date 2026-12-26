//! `presentlib template inspect`: the template brief, printed or written to a directory.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use super::brief::Brief;
use super::previews;
use crate::pipeline::CliResult;

#[derive(Args)]
pub(crate) struct InspectArgs {
    /// The corporate .potx or .pptx template
    template: PathBuf,
    /// Print the brief as JSON instead of Markdown
    #[arg(long)]
    json: bool,
    /// Write TEMPLATE.md, template.json and previews/ (a contact sheet) to this directory
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// With --out, skip the previews
    #[arg(long)]
    no_previews: bool,
}

pub(crate) fn run(args: InspectArgs) -> CliResult<ExitCode> {
    let tpl = presentlib_parse::load_template(&args.template)?;
    let mut policy = crate::pipeline::load_template_policy(&args.template)?;
    if policy.is_none()
        && let Some(project) = args.template.parent().and_then(Path::parent)
        && args
            .template
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == "template")
    {
        policy = crate::pipeline::load_template_policy(&project.join("deck.html"))?;
    }
    let brief = Brief::with_policy(&file_name(&args.template), &tpl, policy.as_ref());
    brief.announce_guidance();
    match &args.out {
        Some(out) => {
            for path in write_brief(&brief, &args.template, out, !args.no_previews)? {
                println!("wrote {}", path.display());
            }
        }
        None if args.json => println!("{}", serde_json::to_string_pretty(&brief)?),
        None => print!("{}", brief.to_markdown()),
    }
    Ok(ExitCode::SUCCESS)
}

/// Write `TEMPLATE.md`, `template.json` and, with `previews`, the contact sheet to `out`.
pub(crate) fn write_brief(
    brief: &Brief,
    template: &Path,
    out: &Path,
    previews: bool,
) -> CliResult<Vec<PathBuf>> {
    std::fs::create_dir_all(out)?;
    let mut written = vec![out.join("TEMPLATE.md"), out.join("template.json")];
    std::fs::write(&written[0], brief.to_markdown())?;
    std::fs::write(&written[1], serde_json::to_string_pretty(brief)? + "\n")?;
    if previews {
        written.extend(previews::write(brief, template, out)?);
    }
    Ok(written)
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
