//! Shared compile pipeline steps used by several commands.

use std::path::{Path, PathBuf};

use presentlib_ir::{Deck, Diagnostic, DiagnosticLevel};
use presentlib_layout::diagram::DiagramProvider;
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with_diagram_provider};
use presentlib_parse::{native_host_options, parse_deck_file_with_options};
use presentlib_style::style_deck;

pub(crate) type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Parse extra `.css` / `.pcss` files and append them to the deck's stylesheets.
pub(crate) fn append_extra_css(deck: &mut Deck, css_files: &[PathBuf]) -> CliResult<()> {
    for path in css_files {
        let raw =
            presentlib_ir::security::asset_text(path, presentlib_ir::security::read_input(path)?)?;
        deck.stylesheets
            .push(presentlib_parse::css::parse_stylesheet_at(
                &raw,
                Some(path),
                1,
            ));
    }
    Ok(())
}

/// The files a deck is compiled from: the deck itself, extra stylesheets and an optional template.
#[derive(Clone, Copy)]
pub(crate) struct DeckSource<'a> {
    pub(crate) input: &'a Path,
    pub(crate) extra_css: &'a [PathBuf],
    pub(crate) template: Option<&'a Path>,
}

/// Parse `input`, apply `extra_css` and optional `template`, then style and lay out the deck.
pub(crate) fn compile_layout(
    input: &Path,
    extra_css: &[PathBuf],
    template: Option<&Path>,
) -> CliResult<LayoutDeck> {
    compile_layout_with(
        DeckSource {
            input,
            extra_css,
            template,
        },
        LayoutOptions {
            base_dir: input.parent(),
            ..Default::default()
        },
        None,
    )
}

pub(crate) fn compile_layout_with(
    source: DeckSource<'_>,
    options: LayoutOptions<'_>,
    provider: Option<&dyn DiagramProvider>,
) -> CliResult<LayoutDeck> {
    let mut deck =
        parse_deck_file_with_options(source.input, &native_host_options(source.template))?;
    append_extra_css(&mut deck, source.extra_css)?;
    let styled = style_deck(&deck);
    Ok(layout_deck_with_diagram_provider(
        &styled, options, provider,
    ))
}

/// The project's `template-policy.json`, next to the deck, when there is one.
pub(crate) fn load_template_policy(
    input: &Path,
) -> CliResult<Option<presentlib_ir::TemplatePolicy>> {
    let path = input
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("template-policy.json");
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = presentlib_ir::security::read_input(&path)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}

/// Run the template conformance checks on `laid`, add their findings, and return the summary
/// line. `None` without a template.
pub(crate) fn run_template_conformance(
    laid: &mut LayoutDeck,
    input: &Path,
) -> CliResult<Option<String>> {
    if laid.template_pkg.is_none() {
        return Ok(None);
    }
    let policy = load_template_policy(input)?;
    let conformance =
        presentlib_layout::template_fidelity::template_conformance(laid, policy.as_ref());
    laid.diagnostics.extend(conformance.diagnostics);
    Ok(Some(conformance.summary.to_string()))
}

pub(crate) fn print_diagnostics(diags: &[Diagnostic]) {
    for d in diags {
        let loc = match (d.slide, d.span) {
            (Some(s), Some(sp)) => format!("slide {s} ({}:{})", sp.line, sp.col),
            (Some(s), None) => format!("slide {s}"),
            (_, Some(sp)) => format!("{}:{}", sp.line, sp.col),
            _ => "deck".to_string(),
        };
        let level = match d.level {
            DiagnosticLevel::Advisory => "advisory",
            DiagnosticLevel::Warning => "warning",
            DiagnosticLevel::Error => "error",
        };
        eprintln!("{level} [{loc}]: {}", d.message);
    }
}

pub(crate) fn has_strict_diagnostics(diags: &[Diagnostic]) -> bool {
    diags.iter().any(|d| d.level != DiagnosticLevel::Advisory)
}

pub(crate) fn has_errors(diags: &[Diagnostic]) -> bool {
    diags.iter().any(|d| d.level == DiagnosticLevel::Error)
}

/// Directory containing `input`, or `.` when it has no parent component.
pub(crate) fn parent_or_cwd(input: &Path) -> &Path {
    input
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// File stem of `input` as UTF-8, falling back to `deck`.
pub(crate) fn file_stem_or_deck(input: &Path) -> &str {
    input.file_stem().and_then(|s| s.to_str()).unwrap_or("deck")
}
