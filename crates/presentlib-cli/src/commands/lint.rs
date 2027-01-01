use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_ir::{Diagnostic, DiagnosticLevel, NodeKind};
use presentlib_layout::{LayoutNode, LayoutSlide};
use presentlib_svg::{SvgOptions, TextWrap, text_wraps};

use crate::pipeline::{
    CliResult, FidelityProfileArg, compile_layout, has_errors, has_strict_diagnostics,
    print_diagnostics, selected_fidelity_profile,
};

/// Suggested minimum table text size on a standard widescreen slide.
const MIN_TABLE_FONT_PT: f32 = 10.0;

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
    /// Flag awkward preview wraps, small table and chart text, and unused template slot space.
    #[arg(long)]
    typography: bool,
    /// With a corporate template: check that the deck keeps to it (placeholder frames and
    /// sizes, empty footer and title slots, off-theme fonts and colours, content outside the
    /// layout's region or over its artwork). `--strict` runs these checks too.
    #[arg(long, conflicts_with = "fidelity")]
    template_fidelity: bool,
    /// Skip the template checks that `--strict` runs on a templated deck, as
    /// `<deck template-fidelity="off">` does for one deck.
    #[arg(long, conflicts_with = "template_fidelity")]
    no_template_fidelity: bool,
    /// Select template checks: strict, guided, or brand-only.
    #[arg(long, value_enum, conflicts_with_all = ["template_fidelity", "no_template_fidelity"])]
    fidelity: Option<FidelityProfileArg>,
    /// Fail with non-zero exit code if any warning is emitted
    #[arg(long)]
    strict: bool,
    /// Fail if unsupported HTML or CSS inputs are skipped or lowered.
    #[arg(long)]
    fail_on_unsupported: bool,
}

pub(crate) fn run(args: LintArgs) -> CliResult<ExitCode> {
    let mut laid = compile_layout(&args.input, &args.css, args.template.as_deref())?;
    check_slide_links(&mut laid);
    crate::pipeline::check_template_reuse(&mut laid, &args.input)?;
    for slide in &laid.slides {
        for node in &slide.root.children {
            check_accessibility(node, slide.index, args.accessibility, &mut laid.diagnostics);
        }
        check_advance(slide, &mut laid.diagnostics);
    }
    if args.typography {
        let policy = crate::pipeline::load_template_policy(&args.input)?;
        let density =
            presentlib_layout::template_fidelity::template_density(&laid, policy.as_ref());
        laid.diagnostics.extend(density);
        let opts = SvgOptions {
            base_dir: args.input.parent().map(PathBuf::from),
            ..Default::default()
        };
        let wraps = text_wraps(&laid, &opts);
        laid.diagnostics.extend(wraps.iter().filter_map(check_wrap));
        let minimum =
            MIN_TABLE_FONT_PT * laid.width_pt / presentlib_ir::SlideSize::WIDESCREEN_16_9.width_pt;
        for slide in &laid.slides {
            check_small_text(&slide.root, slide.index + 1, minimum, &mut laid.diagnostics);
        }
    }
    let selected = selected_fidelity_profile(
        &args.input,
        laid.template_pkg.is_some(),
        args.fidelity,
        args.strict,
        args.template_fidelity,
        args.no_template_fidelity,
    )?;
    let mut conformance = None;
    if let Some((profile, explicit, _)) = selected {
        if laid.template_pkg.is_none() && (args.template_fidelity || args.fidelity.is_some()) {
            laid.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Advisory,
                slide: None,
                node_id: None,
                span: None,
                message: "template fidelity has nothing to check: the deck has no template".into(),
            });
        }
        conformance =
            crate::pipeline::run_template_conformance(&mut laid, &args.input, explicit, profile)?;
    }
    if let Err(error) = presentlib_pptx::validate_zoom_targets(&laid) {
        laid.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            slide: None,
            node_id: None,
            span: None,
            message: error.to_string(),
        });
    }
    if args.fail_on_unsupported {
        crate::pipeline::enforce_compatibility(&mut laid.diagnostics);
    }
    print_diagnostics(&laid.diagnostics);
    if let Some(result) = &conformance {
        println!("{}", result.summary);
    }
    let profile_failed = conformance.as_ref().is_some_and(|result| result.failed)
        && selected.is_some_and(|(_, _, gate)| gate);
    if has_errors(&laid.diagnostics) {
        return Ok(ExitCode::FAILURE);
    }
    if profile_failed {
        return Ok(ExitCode::FAILURE);
    }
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

pub(super) fn check_slide_links(laid: &mut presentlib_layout::LayoutDeck) {
    let targets = presentlib_layout::slide_links::build_slide_targets(&laid.slides);
    let shows = laid
        .custom_shows
        .iter()
        .enumerate()
        .map(|(index, show)| (show.name.to_ascii_lowercase(), index + 1))
        .collect();
    for slide in &laid.slides {
        check_slide_node_links(
            &slide.root,
            slide.index,
            &targets,
            &shows,
            &mut laid.diagnostics,
        );
    }
}

fn check_slide_node_links(
    node: &LayoutNode,
    slide: usize,
    targets: &std::collections::HashMap<String, usize>,
    shows: &std::collections::HashMap<String, usize>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if node.style.display == presentlib_style::Display::None {
        return;
    }
    let mut check = |href: Option<&str>| {
        if let Some(href) = href.filter(|value| value.trim().starts_with('#'))
            && if href.starts_with("#show:") {
                presentlib_ir::links::resolve_custom_show_target(href, shows).is_none()
            } else {
                presentlib_layout::slide_links::resolve_slide_target(href, targets).is_none()
            }
        {
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide + 1),
                node_id: node.node.id.clone(),
                span: node.node.span,
                message: format!("slide link target {href:?} was not found"),
            });
        }
    };
    check(node.node.href.as_deref());
    match &node.node.kind {
        NodeKind::Text { paragraphs, .. }
        | NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => {
            for span in paragraphs.iter().flatten() {
                check(span.href.as_deref());
            }
        }
        _ => {}
    }
    for child in &node.children {
        check_slide_node_links(child, slide, targets, shows, diagnostics);
    }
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
                | NodeKind::Model3d { .. }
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

/// PowerPoint starts the `advance-after` timer when the incoming transition ends, and cuts off
/// any effect still running when it fires.
fn check_advance(slide: &LayoutSlide, diagnostics: &mut Vec<Diagnostic>) {
    let Some(after) = slide.advance.after_ms else {
        return;
    };
    let Some(end) = slide.animations.automatic_end_ms() else {
        return;
    };
    if end > after {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(slide.index + 1),
            node_id: slide.root.node.id.clone(),
            span: slide.root.node.span,
            message: format!(
                "advance-after is {after}ms but the automatic effects run until {end}ms; the \
                 slide advances on the timer and cuts off effects still running. Set \
                 advance-after to at least {end}ms"
            ),
        });
    }
}

fn check_equation_height(node: &LayoutNode, slide: usize, diagnostics: &mut Vec<Diagnostic>) {
    if let NodeKind::Text { paragraphs, .. } = &node.node.kind {
        let size = node.effective_font_size;
        for paragraph in paragraphs {
            let pitch = presentlib_layout::paragraph_line_spacing(paragraph, &node.style, size)
                .map(|spacing| {
                    if node.style.line_height_pt.is_some() {
                        spacing
                    } else {
                        spacing * size
                    }
                })
                .unwrap_or_else(|| {
                    node.style
                        .line_height_at(size)
                        .max(size * presentlib_ir::line_spacing::MIN_LINE_HEIGHT)
                });
            for span in paragraph {
                let Some(latex) = span.math.as_deref().filter(|_| !span.display_math) else {
                    continue;
                };
                let height = presentlib_math::inline_math_height(
                    latex,
                    span.font_size.unwrap_or(size),
                    span.font_family
                        .as_deref()
                        .unwrap_or(&node.style.font_family),
                );
                if height > pitch {
                    diagnostics.push(Diagnostic {
                        level: DiagnosticLevel::Advisory,
                        slide: Some(slide),
                        node_id: node.node.id.clone(),
                        span: node.node.span,
                        message: format!(
                            "display-height formula in a text line will overlap the line above: \"{}\"; use a display <math> in the slot (or split it into one-line rows)",
                            clip(&latex.split_whitespace().collect::<Vec<_>>().join(" "))
                        ),
                    });
                }
            }
        }
    }
}

fn check_small_text(
    node: &LayoutNode,
    slide: usize,
    minimum: f32,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if node.style.display == presentlib_style::Display::None {
        return;
    }
    check_equation_height(node, slide, diagnostics);
    if let NodeKind::Table { rows, .. } = &node.node.kind
        && let Some(smallest) = rows
            .iter()
            .flatten()
            .filter(|cell| !cell.merged_h && !cell.merged_v)
            .flat_map(|cell| {
                if cell.paragraphs.is_empty() {
                    std::slice::from_ref(&cell.spans)
                } else {
                    &cell.paragraphs
                }
                .iter()
                .flatten()
            })
            .filter(|span| {
                !span.text.trim().is_empty() || span.math.is_some() || span.field.is_some()
            })
            .map(|span| span.font_size.unwrap_or(node.style.font_size))
            .reduce(f32::min)
        && smallest + 0.05 < minimum
    {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(slide),
            node_id: node.node.id.clone(),
            span: node.node.span,
            message: format!(
                "<table> text is small for this canvas ({smallest:.1}pt; suggested minimum {minimum:.1}pt)"
            ),
        });
    }
    if let NodeKind::Chart(chart) = &node.node.kind {
        use presentlib_ir::{AxisPos, ChartKind};
        let chart_minimum = minimum * 0.8;
        let mut sizes = Vec::new();
        if !matches!(chart.kind, ChartKind::Pie | ChartKind::Doughnut) {
            let horizontal = matches!(
                chart.kind,
                ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
            );
            let (category_axis, value_axis) = if horizontal {
                (AxisPos::Left, AxisPos::Bottom)
            } else {
                (AxisPos::Bottom, AxisPos::Left)
            };
            let visible = |pos| {
                chart
                    .axes
                    .iter()
                    .find(|axis| axis.pos == pos)
                    .is_none_or(|axis| axis.visible)
            };
            if visible(category_axis) {
                sizes.push(chart.category_font_size());
            }
            if visible(value_axis) {
                sizes.push(chart.typography.axis_size(value_axis, 8.5));
            }
            for axis in chart.axes.iter().filter(|axis| axis.visible) {
                if axis.pos != category_axis && axis.pos != value_axis {
                    sizes.push(chart.typography.axis_size(axis.pos, 8.5));
                }
                if axis.title.is_some() {
                    sizes.push(chart.typography.axis_size(axis.pos, 9.5));
                }
            }
        }
        if chart.legend.visible
            && (chart.series.len() > 1
                || matches!(chart.kind, ChartKind::Pie | ChartKind::Doughnut))
        {
            sizes.push(chart.typography.legend_size());
        }
        if chart.data_labels.visible
            || chart.data_labels.show_percent
            || chart
                .series
                .iter()
                .any(|series| !series.label_points.is_empty() || series.show_values == Some(true))
        {
            sizes.push(chart.typography.label_size());
        }
        if chart.title.is_some() {
            sizes.push(chart.typography.title_size(13.0));
        }
        if let Some(size) = sizes.into_iter().reduce(f32::min)
            && size + 0.05 < chart_minimum
        {
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide),
                node_id: node.node.id.clone(),
                span: node.node.span,
                message: format!("<chart> text is small for this canvas ({size:.1}pt; suggested minimum {chart_minimum:.1}pt)"),
            });
        }
    }
    for child in &node.children {
        check_small_text(child, slide, minimum, diagnostics);
    }
}

/// Units that read wrongly when a line break separates them from their number.
const UNITS: &[&str] = &[
    "%", "°", "°c", "°f", "k", "m", "cm", "mm", "km", "km/h", "km/s", "m/s", "mph", "kg", "g", "t",
    "lb", "s", "ms", "min", "h", "hr", "n", "kn", "mn", "w", "kw", "mw", "gw", "kwh", "hz", "khz",
    "mhz", "ghz", "kb", "mb", "gb", "tb", "px", "pt", "x", "×", "au", "ly", "million", "billion",
    "trillion", "bn",
];

/// Most words a line can hold and still count as a label, where a wrap is usually unplanned.
const LABEL_WORDS: usize = 6;

fn check_wrap(wrap: &TextWrap) -> Option<Diagnostic> {
    if let Some(math) = &wrap.inline_math {
        let latex = clip(&math.latex.split_whitespace().collect::<Vec<_>>().join(" "));
        let before = if math.before_break.chars().count() <= 32 {
            math.before_break.clone()
        } else {
            let tail: String = math
                .before_break
                .chars()
                .rev()
                .take(31)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            format!("…{tail}")
        };
        return Some(Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: Some(wrap.slide),
            node_id: wrap.node_id.clone(),
            span: wrap.span,
            message: format!(
                "inline math wraps across lines in {}: \"{latex}\" near \"{before}\"; put it on its own line, use a display <math>, or shorten it",
                wrap.tag
            ),
        });
    }
    let quoted = wrap
        .lines
        .iter()
        .map(|line| format!("\"{}\"", clip(line)))
        .collect::<Vec<_>>()
        .join(" / ");
    let message = if wrap.is_title && title_wraps_at_hyphen(&wrap.lines) {
        format!(
            "<{}> title wraps at a hyphen ({quoted}); widen or rephrase it, or use a nonbreaking hyphen (‑)",
            wrap.tag
        )
    } else if let Some((number, unit)) = split_unit(&wrap.lines) {
        format!(
            "<{}> \"{number}\" and \"{unit}\" are split across lines ({quoted}); join them \
             with &nbsp;",
            wrap.tag
        )
    } else if wrap
        .lines
        .iter()
        .flat_map(|line| line.split_whitespace())
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count()
        <= LABEL_WORDS
    {
        format!(
            "<{}> short text wraps onto {} lines ({quoted}); widen or shorten it, or break it \
             with <br>",
            wrap.tag,
            wrap.lines.len()
        )
    } else {
        return None;
    };
    Some(Diagnostic {
        level: DiagnosticLevel::Warning,
        slide: Some(wrap.slide),
        node_id: wrap.node_id.clone(),
        span: wrap.span,
        message,
    })
}

fn title_wraps_at_hyphen(lines: &[String]) -> bool {
    lines.windows(2).any(|pair| {
        pair[0]
            .strip_suffix(['-', '‐', '\u{00ad}'])
            .and_then(|left| left.chars().next_back())
            .is_some_and(char::is_alphanumeric)
            && pair[1].starts_with(char::is_alphanumeric)
    })
}

/// The first soft break that leaves a number at the end of one line and its unit at the start
/// of the next.
fn split_unit(lines: &[String]) -> Option<(&str, &str)> {
    lines.windows(2).find_map(|pair| {
        let number = pair[0].split_whitespace().last()?;
        let unit = pair[1].split_whitespace().next()?;
        let digits =
            number.trim_start_matches(['≈', '~', '<', '>', '±', '+', '−', '-', '$', '€', '£']);
        let is_number = digits.starts_with(|c: char| c.is_ascii_digit())
            && digits
                .trim_end_matches([',', '.'])
                .chars()
                .all(|c| c.is_ascii_digit() || c == ',' || c == '.');
        let bare = unit
            .trim_end_matches([',', '.', ';', ':', ')'])
            .to_lowercase();
        (is_number && UNITS.contains(&bare.as_str())).then_some((number, unit))
    })
}

fn clip(line: &str) -> String {
    const MAX: usize = 40;
    if line.chars().count() <= MAX {
        line.to_owned()
    } else {
        format!("{}…", line.chars().take(MAX - 1).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::{check_wrap, split_unit};
    use presentlib_svg::TextWrap;

    fn wrap(lines: &[&str]) -> TextWrap {
        TextWrap {
            slide: 3,
            node_id: None,
            span: None,
            tag: "p".into(),
            is_title: false,
            inline_math: None,
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }
    }

    #[test]
    fn finds_numbers_split_from_units() {
        let lines = [
            "DASHED: HUBBLE'S 2.4".to_owned(),
            "m, SAME SCALE".to_owned(),
        ];
        assert_eq!(split_unit(&lines), Some(("2.4", "m,")));
        let lines = ["about ≈2,940".to_owned(), "t at liftoff".to_owned()];
        assert_eq!(split_unit(&lines), Some(("≈2,940", "t")));
        let lines = ["launched in 1969".to_owned(), "and returned".to_owned()];
        assert_eq!(split_unit(&lines), None);
    }

    #[test]
    fn flags_short_labels_but_not_body_text() {
        let label = check_wrap(&wrap(&["LEAVING THE", "PAD"])).unwrap();
        assert_eq!(label.slide, Some(3));
        assert!(
            label
                .message
                .contains("short text wraps onto 2 lines (\"LEAVING THE\" / \"PAD\")")
        );
        let separators = check_wrap(&wrap(&["ARMSTRONG ·", "COLLINS ·", "ALDRIN"])).unwrap();
        assert!(separators.message.contains("onto 3 lines"));
        let body = wrap(&[
            "Hold-down arms keep the rocket pinned",
            "until all five engines reach full thrust.",
        ]);
        assert!(check_wrap(&body).is_none());
        let unit = check_wrap(&wrap(&[
            "Hold-down arms release at 33.4",
            "MN of thrust, after ignition starts",
        ]))
        .unwrap();
        assert!(unit.message.contains("\"33.4\" and \"MN\" are split"));
    }
}
