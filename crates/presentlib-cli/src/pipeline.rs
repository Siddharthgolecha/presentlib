//! Shared compile pipeline steps used by several commands.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use presentlib_ir::{
    ContainerQuery, Deck, Diagnostic, DiagnosticLevel, SourceSpan, TemplateFidelityProfile,
};
use presentlib_layout::diagram::DiagramProvider;
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with_diagram_provider};
use presentlib_parse::{
    native_host_options, parse_deck_file_with_options, parse_stylesheet_with_imports,
};
use presentlib_style::style_deck;

pub(crate) type CliResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum FidelityProfileArg {
    Strict,
    Guided,
    #[value(name = "brand-only")]
    BrandOnly,
}

impl From<FidelityProfileArg> for TemplateFidelityProfile {
    fn from(value: FidelityProfileArg) -> Self {
        match value {
            FidelityProfileArg::Strict => Self::Strict,
            FidelityProfileArg::Guided => Self::Guided,
            FidelityProfileArg::BrandOnly => Self::BrandOnly,
        }
    }
}

pub(crate) struct TemplateConformanceRun {
    pub(crate) summary: String,
    pub(crate) failed: bool,
}

/// Parse extra `.css` / `.pcss` files and append them to the deck's stylesheets.
pub(crate) fn append_extra_css(deck: &mut Deck, css_files: &[PathBuf]) -> CliResult<()> {
    for path in css_files {
        let raw =
            presentlib_ir::security::asset_text(path, presentlib_ir::security::read_input(path)?)?;
        deck.stylesheets
            .extend(parse_stylesheet_with_imports(&raw, path));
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
    let mut laid = layout_deck_with_diagram_provider(&styled, options, provider);
    warn_container_query_width_changes(&deck, &mut laid);
    Ok(laid)
}

#[derive(Clone)]
struct ContainerWidth {
    node_id: Option<String>,
    span: Option<SourceSpan>,
    names: Vec<String>,
    fixed_width: Option<f32>,
    final_width: f32,
}

type ContainerWarningKey = (usize, Option<String>, usize, usize, Option<String>);

fn warn_container_query_width_changes(deck: &Deck, laid: &mut LayoutDeck) {
    let mut queries = Vec::new();
    for sheet in &deck.stylesheets {
        for rule in &sheet.rules {
            if let Some(source) = sheet.sources.get(rule.order) {
                queries.extend(
                    source
                        .container_queries
                        .iter()
                        .map(|query| (query, source.span)),
                );
            }
        }
    }
    if queries.is_empty() {
        return;
    }

    let mut warned = HashSet::new();
    for slide in &laid.slides {
        let mut ancestors = Vec::new();
        inspect_container_width_changes(
            &slide.root,
            slide.index + 1,
            &queries,
            &mut ancestors,
            &mut warned,
            &mut laid.diagnostics,
        );
    }
}

fn inspect_container_width_changes<'a>(
    node: &'a presentlib_layout::LayoutNode,
    slide: usize,
    queries: &[(&'a ContainerQuery, SourceSpan)],
    ancestors: &mut Vec<ContainerWidth>,
    warned: &mut HashSet<ContainerWarningKey>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (query, query_span) in queries {
        let Some(container) = ancestors.iter().rev().find(|container| {
            query
                .name
                .as_ref()
                .is_none_or(|name| container.names.iter().any(|candidate| candidate == name))
        }) else {
            continue;
        };
        let before = container
            .fixed_width
            .is_some_and(|width| query.matches(width));
        let after = query.matches(container.final_width);
        if before != after
            && warned.insert((
                slide,
                container.node_id.clone(),
                query_span.line,
                query_span.col,
                query.name.clone(),
            ))
        {
            let initial = container.fixed_width.map_or_else(
                || "not fixed at style time".to_owned(),
                |width| format!("{width:.2} pt"),
            );
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide),
                node_id: container.node_id.clone(),
                span: container.span,
                message: format!(
                    "final container inline size {:.2} pt changes an @container query result (style-time width: {initial}); query styles were resolved from fixed explicit widths, and fluid/layout-derived widths are not re-evaluated",
                    container.final_width
                ),
            });
        }
    }

    let mut pushed_container = false;
    if node.style.container_inline_size && node.style.display != presentlib_style::Display::None {
        let edges = node.style.padding.horizontal()
            + node
                .style
                .resolved_borders()
                .left
                .map_or(0.0, |side| side.width)
            + node
                .style
                .resolved_borders()
                .right
                .map_or(0.0, |side| side.width);
        let final_width = (node.rect.width - edges).max(0.0);
        ancestors.push(ContainerWidth {
            node_id: node.node.id.clone(),
            span: node.node.span,
            names: node.style.container_names.clone(),
            fixed_width: node.style.container_query_inline_size,
            final_width,
        });
        pushed_container = true;
    }

    for child in &node.children {
        inspect_container_width_changes(child, slide, queries, ancestors, warned, diagnostics);
    }
    if pushed_container {
        ancestors.pop();
    }
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod container_query_tests {
    use super::*;
    use presentlib_ir::{Node, NodeKind, Slide};

    #[test]
    fn warns_when_final_width_flips_fixed_width_query_result() {
        let css = presentlib_parse::css::parse_stylesheet_at(
            "@container frame (max-width: 450pt) { .badge { color: red } }\
             @container fluid (min-width: 300pt) { .fluid-badge { color: blue } }\
             .frame { width: 400pt; min-width: 500pt; container-type: inline-size; container-name: frame }\
             .fluid { width: 50%; container-type: inline-size; container-name: fluid }",
            None,
            1,
        );
        let badge = node_with_class("p", "badge", Vec::new());
        let frame = node_with_class("div", "frame", vec![badge]);
        let fluid_badge = node_with_class("p", "fluid-badge", Vec::new());
        let fluid = node_with_class("div", "fluid", vec![fluid_badge]);
        let deck = Deck {
            stylesheets: vec![css],
            slides: vec![Slide {
                hidden: false,
                name: None,
                notes: None,
                rich_notes: None,
                transition: None,
                advance: Default::default(),
                layout: None,
                root: Node::new(
                    "slide",
                    NodeKind::Column {
                        children: vec![frame, fluid],
                    },
                ),
            }],
            ..Default::default()
        };
        let styled = style_deck(&deck);
        let mut laid = presentlib_layout::layout_deck(&styled);

        warn_container_query_width_changes(&deck, &mut laid);

        assert!(laid.diagnostics.iter().any(|diagnostic| {
            diagnostic.level == DiagnosticLevel::Warning
                && diagnostic.message.contains("final container inline size")
                && diagnostic.message.contains("not re-evaluated")
                && diagnostic.message.contains("not fixed at style time")
        }));
    }

    fn node_with_class(tag: &str, class: &str, children: Vec<Node>) -> Node {
        let mut node = Node::new(tag, NodeKind::Column { children });
        node.classes.push(class.into());
        node
    }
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
/// line. `None` without a template, or when the deck turns the checks off with
/// `template-fidelity="off"` and `explicit` (`lint --template-fidelity`) does not ask for them.
pub(crate) fn run_template_conformance(
    laid: &mut LayoutDeck,
    input: &Path,
    explicit: bool,
    profile: TemplateFidelityProfile,
) -> CliResult<Option<TemplateConformanceRun>> {
    if laid.template_pkg.is_none() || (laid.no_template_fidelity && !explicit) {
        return Ok(None);
    }
    let policy = load_template_policy(input)?;
    let conformance = presentlib_layout::template_fidelity::template_conformance_with_profile(
        laid,
        policy.as_ref(),
        profile,
    );
    let failed = conformance
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.level == DiagnosticLevel::Warning);
    laid.diagnostics.extend(conformance.diagnostics);
    Ok(Some(TemplateConformanceRun {
        summary: conformance.summary.to_string(),
        failed,
    }))
}

pub(crate) fn selected_fidelity_profile(
    input: &Path,
    has_template: bool,
    requested: Option<FidelityProfileArg>,
    strict: bool,
    legacy_requested: bool,
    disabled: bool,
) -> CliResult<Option<(TemplateFidelityProfile, bool, bool)>> {
    if disabled {
        return Ok(None);
    }
    if let Some(profile) = requested {
        return Ok(Some((profile.into(), true, true)));
    }
    if strict {
        return Ok(Some((
            TemplateFidelityProfile::Strict,
            legacy_requested,
            true,
        )));
    }
    if !has_template {
        return Ok(legacy_requested.then_some((TemplateFidelityProfile::Strict, true, false)));
    }
    let policy = load_template_policy(input)?;
    if legacy_requested || policy.as_ref().and_then(|p| p.fidelity_profile).is_some() {
        let profile = policy
            .and_then(|policy| policy.fidelity_profile)
            .unwrap_or(TemplateFidelityProfile::Strict);
        return Ok(Some((profile, legacy_requested, !legacy_requested)));
    }
    Ok(None)
}

/// Refuse verbatim reuse (`<slide pptx=...>`) of a template's own slide unless
/// `template-policy.json` approves that slide's content for that template revision. Runs only
/// for a templated deck with a policy; other reused presentations are not checked here.
pub(crate) fn check_template_reuse(laid: &mut LayoutDeck, input: &Path) -> CliResult<()> {
    let Some(tpl) = laid.template_pkg.clone() else {
        return Ok(());
    };
    let Some(policy) = load_template_policy(input)? else {
        return Ok(());
    };
    let base = parent_or_cwd(input);
    let mut found = Vec::new();
    for slide in &laid.slides {
        let attrs = &slide.root.node.attrs;
        let (Some(src), Some(number)) = (
            attrs.get("pptx"),
            attrs
                .get("slide-number")
                .and_then(|n| n.trim().parse::<usize>().ok()),
        ) else {
            continue;
        };
        // A missing or unreadable source is reported by the writer.
        let Ok(bytes) = presentlib_ir::security::read_input(&base.join(src)) else {
            continue;
        };
        let sha = presentlib_parse::sha256_hex(&bytes);
        let is_template = sha == tpl.sha256
            || policy
                .accepted_revisions
                .iter()
                .any(|rev| rev.eq_ignore_ascii_case(&sha));
        if !is_template {
            continue;
        }
        let source = presentlib_parse::parse_template(&bytes)?;
        let Some(sample) = source.samples.iter().find(|s| s.number == number) else {
            continue;
        };
        // An approval holds for the slide's content, whichever accepted revision carries it.
        let for_part: Vec<&presentlib_ir::ApprovedSlide> = policy
            .approved_slides
            .iter()
            .filter(|a| a.slide == sample.part)
            .collect();
        let message = if for_part.is_empty() {
            format!(
                "[reuse] slide {number} of {src} is not approved for verbatim reuse in \
                 template-policy.json. Ask the template's owner, then run `presentlib template \
                 approve-slide {src} {number} --purpose \"...\"`, or start from it with \
                 `presentlib template extract-slide {src} {number}`"
            )
        } else if for_part.iter().any(|a| {
            a.content_sha256
                .eq_ignore_ascii_case(&sample.content_sha256)
        }) {
            continue;
        } else {
            let last = for_part[for_part.len() - 1];
            format!(
                "[reuse] slide {number} of {src} changed since it was approved for \"{}\" \
                 (content sha256 {} then, {} now); review it and approve it again",
                last.purpose,
                short(&last.content_sha256),
                short(&sample.content_sha256)
            )
        };
        found.push(Diagnostic {
            level: DiagnosticLevel::Error,
            slide: Some(slide.index + 1),
            node_id: slide.root.node.id.clone(),
            span: slide.root.node.span,
            message,
        });
    }
    laid.diagnostics.extend(found);
    Ok(())
}

fn short(sha: &str) -> &str {
    &sha[..sha.len().min(12)]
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

pub(crate) fn enforce_compatibility(diagnostics: &mut [Diagnostic]) {
    for diagnostic in diagnostics {
        if diagnostic.level == DiagnosticLevel::Advisory
            && (unsupported_input(&diagnostic.message)
                || diagnostic
                    .message
                    .split_once(": ")
                    .is_some_and(|(_, message)| unsupported_input(message)))
        {
            diagnostic.level = DiagnosticLevel::Error;
        }
    }
}

fn unsupported_input(message: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "unsupported CSS ",
        "unsupported or invalid CSS selector ",
        "unresolved or unsupported CSS value ",
        "unsupported <source> media query ",
        "CSS clip-path is supported only ",
        "invalid CSS ",
        "incomplete CSS rule",
        "Undefined component <",
        "Invalid mask-polygon on picture",
    ];
    PREFIXES.iter().any(|prefix| message.starts_with(prefix))
        || (message.starts_with("HTML ")
            && (message.contains(" is not natively supported")
                || message.contains(" was lowered as a generic box")))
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
