//! Shared compile pipeline steps used by several commands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use presentlib_ir::{Deck, Diagnostic, SlideSize, TemplatePackage};
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_style::style_deck;

pub(crate) type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

/// Parse extra `.css` / `.pcss` files and append them to the deck's stylesheets.
pub(crate) fn append_extra_css(deck: &mut Deck, css_files: &[PathBuf]) -> CliResult<()> {
    for path in css_files {
        let raw = std::fs::read_to_string(path)?;
        deck.stylesheets
            .push(presentlib_parse::css::parse_stylesheet(&raw));
    }
    Ok(())
}

/// Apply a CLI `--template <.pptx|.potx>` override onto `deck` when provided.
pub(crate) fn apply_template_override(
    deck: &mut Deck,
    template: Option<&Path>,
) -> CliResult<()> {
    if let Some(tpl_path) = template {
        let pkg = TemplatePackage::load(tpl_path)?;
        if !deck.size_explicit {
            deck.size = SlideSize {
                width_pt: pkg.width_pt,
                height_pt: pkg.height_pt,
            };
        }
        deck.template = Some(tpl_path.display().to_string());
        deck.template_pkg = Some(Arc::new(pkg));
    }
    Ok(())
}

/// Parse `input`, apply `extra_css` and optional `template`, then style and lay out the deck.
pub(crate) fn compile_layout(
    input: &Path,
    extra_css: &[PathBuf],
    template: Option<&Path>,
) -> CliResult<LayoutDeck> {
    let mut deck = parse_deck_file(input)?;
    append_extra_css(&mut deck, extra_css)?;
    apply_template_override(&mut deck, template)?;
    let styled = style_deck(&deck);
    Ok(layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir: input.parent(),
            ..Default::default()
        },
    ))
}

pub(crate) fn print_diagnostics(diags: &[Diagnostic]) {
    for d in diags {
        let loc = match (d.slide, d.span) {
            (Some(s), Some(sp)) => format!("slide {s} ({}:{})", sp.line, sp.col),
            (Some(s), None) => format!("slide {s}"),
            _ => "deck".to_string(),
        };
        eprintln!("warning [{loc}]: {}", d.message);
    }
}

/// Directory containing `input`, or `.` when it has no parent component.
pub(crate) fn parent_or_cwd(input: &Path) -> &Path {
    input.parent().unwrap_or_else(|| Path::new("."))
}

/// File stem of `input` as UTF-8, falling back to `deck`.
pub(crate) fn file_stem_or_deck(input: &Path) -> &str {
    input.file_stem().and_then(|s| s.to_str()).unwrap_or("deck")
}
