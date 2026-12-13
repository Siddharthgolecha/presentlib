use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_ir::{Diagnostic, DiagnosticLevel, NodeKind};
use presentlib_layout::LayoutNode;

use crate::pipeline::{CliResult, compile_layout, has_strict_diagnostics, print_diagnostics};

#[derive(Args)]
pub(crate) struct LintArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Optional corporate .pptx or .potx template to inherit theme, masters, and layouts from
    #[arg(long)]
    template: Option<PathBuf>,
    /// Check that informative visuals have accessibility descriptions.
    #[arg(long)]
    accessibility: bool,
    /// Fail with non-zero exit code if any warning is emitted
    #[arg(long)]
    strict: bool,
}

pub(crate) fn run(args: LintArgs) -> CliResult<ExitCode> {
    let mut laid = compile_layout(&args.input, &args.css, args.template.as_deref())?;
    for slide in &laid.slides {
        for node in &slide.root.children {
            check_accessibility(node, slide.index, args.accessibility, &mut laid.diagnostics);
        }
    }
    print_diagnostics(&laid.diagnostics);
    if !has_strict_diagnostics(&laid.diagnostics) {
        println!("ok: no layout warnings ({} slides)", laid.slides.len());
        return Ok(ExitCode::SUCCESS);
    }
    Ok(if args.strict {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn check_accessibility(
    node: &LayoutNode,
    slide: usize,
    check_missing: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if node.style.display == presentlib_style::Display::None {
        return;
    }
    let authored = &node.node;
    let message = if authored.is_decorative() && authored.alt_text().is_some() {
        Some("decorative objects should omit alt text")
    } else if check_missing
        && !authored.is_decorative()
        && authored.alt_text().is_none()
        && matches!(
            authored.kind,
            NodeKind::Image { .. }
                | NodeKind::Svg { .. }
                | NodeKind::Icon { .. }
                | NodeKind::Diagram { .. }
                | NodeKind::SmartArt(_)
                | NodeKind::Chart(_)
                | NodeKind::Media { .. }
        )
    {
        Some("informative visuals need alt text or a decorative attribute")
    } else {
        None
    };
    if let Some(message) = message {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(slide + 1),
            node_id: authored.id.clone(),
            span: authored.span,
            message: format!("<{}> {message}", authored.tag),
        });
    }
    if !authored.is_decorative() && !matches!(authored.kind, NodeKind::Diagram { .. }) {
        for child in &node.children {
            check_accessibility(child, slide, check_missing, diagnostics);
        }
    }
}
