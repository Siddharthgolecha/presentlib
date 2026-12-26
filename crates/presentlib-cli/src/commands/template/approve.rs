//! `presentlib template approve-slide`: record that a template's sample slide may be reused
//! verbatim, tied to the template revision and the slide's content.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_ir::{ApprovedSlide, TemplatePolicy};

use crate::pipeline::CliResult;

#[derive(Args)]
pub(crate) struct ApproveArgs {
    /// The template, as the deck's `<slide pptx="...">` names it
    template: PathBuf,
    /// The sample slide's number, as `template inspect` lists it
    slide: usize,
    /// What the slide is approved for, in the approver's words
    #[arg(long)]
    purpose: String,
    /// The project's policy file
    #[arg(long, default_value = "template-policy.json")]
    policy: PathBuf,
}

pub(crate) fn run(args: ApproveArgs) -> CliResult<ExitCode> {
    if args.purpose.trim().is_empty() {
        return Err("--purpose must say what the slide is approved for".into());
    }
    let tpl = presentlib_parse::load_template(&args.template)?;
    let Some(sample) = tpl.samples.iter().find(|s| s.number == args.slide) else {
        return Err(format!(
            "the template has {} sample slides; there is no slide {}",
            tpl.samples.len(),
            args.slide
        )
        .into());
    };
    let mut policy: TemplatePolicy = if args.policy.is_file() {
        let bytes = presentlib_ir::security::read_input(&args.policy)?;
        serde_json::from_slice(&bytes)
            .map_err(|error| format!("{}: {error}", args.policy.display()))?
    } else {
        TemplatePolicy::default()
    };
    let approval = ApprovedSlide {
        template_sha256: tpl.sha256.clone(),
        slide: sample.part.clone(),
        content_sha256: sample.content_sha256.clone(),
        purpose: args.purpose.trim().to_owned(),
    };
    // Approving what is already approved leaves the file as it is.
    if !policy.approved_slides.contains(&approval) {
        policy
            .approved_slides
            .retain(|a| !(a.template_sha256 == tpl.sha256 && a.slide == sample.part));
        policy.approved_slides.push(approval);
        std::fs::write(&args.policy, serde_json::to_string_pretty(&policy)? + "\n")?;
    }
    println!(
        "approved slide {} ({}) of {} in {}\nreuse it with: <slide pptx=\"{}\" slide-number=\"{}\" />",
        args.slide,
        sample.part,
        args.template.display(),
        args.policy.display(),
        args.template.display(),
        args.slide
    );
    Ok(ExitCode::SUCCESS)
}
