//! Template conformance: checks that a templated deck keeps to its corporate template.
//!
//! Each finding has a rule id, and an element (or a slide) can accept a finding with a scoped
//! exception, `template-exception="rule: reason"`, so departures are declared, not silent. An
//! exception that accepts nothing is reported too. `presentlib lint --strict` and
//! `presentlib build --strict` run these checks on a templated deck, and `lint
//! --template-fidelity` runs them on request.
//!
//! Rules:
//! - `frame`: a placeholder moved or resized away from its layout frame.
//! - `size`: placeholder text sized away from its layout, unless `template-policy.json`
//!   approves the size for that placeholder type.
//! - `footer`: a layout footer or slide-number slot the slide leaves empty.
//! - `title`: a layout title slot the slide leaves empty.
//! - `font`: text in a face that is not one of the theme's.
//! - `color`: a colour that is not in the theme's palette.
//! - `safe-area`: free content outside the layout's content region, or spanning several slots.
//! - `artwork`: free content over the template's protected artwork (a logo, a rule).
//! - `master-artwork`: a slide that hides the master's artwork.
//! - `blank`: a slide with a heading on a layout with no title, when one with a title exists.
//! - `theme`: `<deck theme="...">` replacing the template's theme.

use std::collections::BTreeMap;
use std::fmt;

use presentlib_ir::template::{GuidanceConventionKind, GuidanceSlot, TemplateGuidance};
use presentlib_ir::{
    Color, Diagnostic, DiagnosticLevel, Node, NodeKind, TemplateFidelityProfile, TemplatePackage,
    TemplatePolicy, TemplateSlideLayout, Theme,
};
use presentlib_style::{AuthoredText, Background, Display};

use crate::{LayoutDeck, LayoutNode, LayoutSlide, PlaceholderMatch, Rect};

/// The attribute that declares scoped exceptions on an element or slide.
pub const EXCEPTION_ATTR: &str = "template-exception";

/// Findings, plus the summary for the hand-over.
#[derive(Debug, Default)]
pub struct Conformance {
    pub diagnostics: Vec<Diagnostic>,
    pub summary: ConformanceSummary,
}

/// How much of a deck keeps to its template.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ConformanceSummary {
    pub profile: TemplateFidelityProfile,
    pub slides: usize,
    /// Slides with no finding left (accepted exceptions do not count against a slide).
    pub conforming_slides: usize,
    /// Accepted findings per rule id.
    pub exceptions: BTreeMap<String, usize>,
    pub guidance_findings: BTreeMap<String, usize>,
    pub checked_guidance: bool,
    pub dimensions: BTreeMap<String, FidelityDimensionSummary>,
    /// Objects per contract class: A bound and inheriting, B bound with authored values,
    /// C free and theme-linked, D free and literal, E template-supplied, F reused verbatim.
    pub classes: [usize; 6],
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FidelityDimensionSummary {
    pub checked: bool,
    pub findings: usize,
    pub enforced_findings: usize,
    pub advisory_findings: usize,
    pub exceptions: usize,
}

impl fmt::Display for ConformanceSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "template conformance: {}/{} slides conform",
            self.conforming_slides, self.slides
        )?;
        if !self.exceptions.is_empty() {
            let list: Vec<String> = self
                .exceptions
                .iter()
                .map(|(rule, n)| format!("{rule} {n}"))
                .collect();
            write!(f, "; exceptions: {}", list.join(", "))?;
        }
        if self.checked_guidance {
            let counts = GUIDANCE_RULES
                .iter()
                .map(|rule| {
                    format!(
                        "{rule} {} finding(s), {} exception(s)",
                        self.guidance_findings
                            .get(*rule)
                            .copied()
                            .unwrap_or_default(),
                        self.exceptions.get(*rule).copied().unwrap_or_default(),
                    )
                })
                .collect::<Vec<_>>();
            write!(f, "; guidance: {}", counts.join(", "))?;
        }
        write!(f, "; fidelity {}", profile_name(self.profile))?;
        let dimensions = ["Theme", "Typography", "Layout", "Master/Footer"]
            .iter()
            .map(|name| {
                let status = self.dimensions.get(*name).cloned().unwrap_or_default();
                if !status.checked {
                    return format!("{name} N/A");
                }
                let outcome = if status.enforced_findings > 0 {
                    format!("failed: {}", status.enforced_findings)
                } else if status.advisory_findings > 0 {
                    format!("advisory: {}", status.advisory_findings)
                } else if status.exceptions > 0 {
                    "accepted deviations only".to_owned()
                } else {
                    "passed".to_owned()
                };
                format!("{name} {outcome} ({} exception(s))", status.exceptions)
            })
            .collect::<Vec<_>>();
        write!(f, "; dimensions: {}", dimensions.join(", "))?;
        let unchecked = ["Theme", "Typography", "Layout", "Master/Footer"]
            .iter()
            .filter(|name| {
                !self
                    .dimensions
                    .get(**name)
                    .is_some_and(|dimension| dimension.checked)
            })
            .copied()
            .collect::<Vec<_>>();
        if !unchecked.is_empty() {
            write!(f, "; not applicable: {}", unchecked.join(", "))?;
        }
        let [a, b, c, d, e, reused] = self.classes;
        write!(
            f,
            "; objects: A {a} inheriting, B {b} with own values, C {c} theme-linked, \
             D {d} literal, E {e} template-supplied, F {reused} reused slides"
        )
    }
}

/// Warnings for every slide of `deck` that departs from its template layout. Decks without a
/// template have none.
pub fn template_fidelity_diagnostics(deck: &LayoutDeck) -> Vec<Diagnostic> {
    template_conformance(deck, None).diagnostics
}

/// Every conformance finding of `deck`, with `policy`'s approvals applied, and the summary.
pub fn template_conformance(deck: &LayoutDeck, policy: Option<&TemplatePolicy>) -> Conformance {
    template_conformance_with_profile(deck, policy, TemplateFidelityProfile::Strict)
}

/// Run template conformance using a profile that controls which findings remain warnings.
pub fn template_conformance_with_profile(
    deck: &LayoutDeck,
    policy: Option<&TemplatePolicy>,
    profile: TemplateFidelityProfile,
) -> Conformance {
    let Some(tpl) = deck.template_pkg.as_deref() else {
        return Conformance::default();
    };
    let mut out = Conformance::default();
    out.summary.profile = profile;
    initialize_dimensions(&mut out.summary, deck, tpl);
    if deck.theme_overrides_template {
        out.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: None,
            node_id: None,
            span: None,
            message: "[theme] <deck theme=\"...\"> replaces the template's theme; remove it so \
                      colours and fonts come from the template"
                .into(),
        });
    }
    if let Some(policy) = policy
        && !policy.accepted_revisions.is_empty()
        && !policy
            .accepted_revisions
            .iter()
            .any(|rev| rev.eq_ignore_ascii_case(&tpl.sha256))
    {
        out.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: None,
            node_id: None,
            span: None,
            message: format!(
                "[drift] the template (sha256 {}) is not a revision template-policy.json \
                 accepts; compare it with `presentlib template diff <accepted> <new>`, then \
                 migrate the deck, or add its sha256 to accepted_revisions",
                &tpl.sha256[..tpl.sha256.len().min(12)]
            ),
        });
    }
    for slide in &deck.slides {
        out.summary.slides += 1;
        if slide.root.node.attrs.contains_key("pptx") {
            out.summary.classes[5] += 1;
            out.summary.conforming_slides += 1;
            continue;
        }
        let Some(layout) = tpl.resolve_slide_layout(slide.layout.as_deref()) else {
            continue;
        };
        let guidance = tpl.layout_guidance(layout, policy);
        out.summary.checked_guidance |= !guidance.is_empty();
        let mut check = SlideCheck {
            slide,
            layout,
            guidance: &guidance,
            tpl,
            theme: slide.theme_or(&deck.theme),
            policy,
            size: (deck.width_pt, deck.height_pt),
            findings: Vec::new(),
            exceptions: Vec::new(),
            bound: Vec::new(),
            classes: [0; 6],
        };
        check.run();
        let SlideCheck {
            findings,
            exceptions,
            classes,
            ..
        } = check;
        for (sum, n) in out.summary.classes.iter_mut().zip(classes) {
            *sum += n;
        }
        // A slide naming a layout the template does not have was laid out on a fallback; the
        // layout pass already warns about the name.
        let unknown_layout = slide
            .layout
            .as_deref()
            .is_some_and(|name| tpl.layout_candidates(name).is_empty());
        count_guidance_findings(&findings, &mut out.summary);
        if findings
            .iter()
            .all(|d| d.level == DiagnosticLevel::Advisory)
            && !unknown_layout
        {
            out.summary.conforming_slides += 1;
        }
        out.diagnostics.extend(findings);
        for exception in exceptions {
            match (exception.used, exception.reason.is_empty()) {
                (_, true) => out.diagnostics.push(warning(
                    slide,
                    &exception.node,
                    format!(
                        "template-exception '{}' gives no reason; write \
                         template-exception=\"{}: why\"",
                        exception.rule, exception.rule
                    ),
                )),
                (0, false) => out.diagnostics.push(warning(
                    slide,
                    &exception.node,
                    format!(
                        "template-exception '{}' on <{}> accepts nothing; remove it",
                        exception.rule, exception.node.tag
                    ),
                )),
                (used, false) => {
                    *out.summary.exceptions.entry(exception.rule).or_default() += used;
                }
            }
        }
    }
    if profile == TemplateFidelityProfile::BrandOnly {
        out.summary.checked_guidance = false;
        out.summary.guidance_findings.clear();
        for dimension in ["Layout", "Typography", "Master/Footer"] {
            if let Some(summary) = out.summary.dimensions.get_mut(dimension) {
                summary.checked = false;
            }
        }
        out.diagnostics.retain(|diagnostic| {
            diagnostic_rule(diagnostic).is_none_or(|rule| profile_enforces(profile, rule))
        });
        out.summary
            .exceptions
            .retain(|rule, _| profile_enforces(profile, rule));
    }
    summarize_dimensions(&mut out, profile);
    recount_conforming_slides(&mut out, deck, tpl);
    out
}

fn recount_conforming_slides(out: &mut Conformance, deck: &LayoutDeck, tpl: &TemplatePackage) {
    out.summary.conforming_slides = 0;
    for slide in &deck.slides {
        if slide.root.node.attrs.contains_key("pptx") {
            out.summary.conforming_slides += 1;
            continue;
        }
        if tpl.resolve_slide_layout(slide.layout.as_deref()).is_none()
            || slide
                .layout
                .as_deref()
                .is_some_and(|name| tpl.layout_candidates(name).is_empty())
        {
            continue;
        }
        let slide_number = slide.index + 1;
        if out
            .diagnostics
            .iter()
            .filter(|diagnostic| {
                diagnostic.slide == Some(slide_number) && diagnostic.message.starts_with('[')
            })
            .all(|diagnostic| diagnostic.level == DiagnosticLevel::Advisory)
        {
            out.summary.conforming_slides += 1;
        }
    }
}

fn initialize_dimensions(
    summary: &mut ConformanceSummary,
    deck: &LayoutDeck,
    tpl: &TemplatePackage,
) {
    let theme_checked = !deck.slides.is_empty()
        && (!tpl.theme_colors.is_empty() || tpl.heading_font.is_some() || tpl.body_font.is_some());
    let mut typography_checked = false;
    let mut layout_checked = false;
    let mut master_footer_checked = false;
    for slide in &deck.slides {
        if slide.root.node.attrs.contains_key("pptx") {
            continue;
        }
        let Some(layout) = tpl.resolve_slide_layout(slide.layout.as_deref()) else {
            continue;
        };
        layout_checked = true;
        typography_checked |= has_text_nodes(&slide.root)
            || layout.placeholders.iter().any(|placeholder| {
                !placeholder.text.is_empty()
                    || placeholder.levels.iter().any(|style| !style.is_empty())
            });
        master_footer_checked |= layout
            .artwork
            .iter()
            .any(|[_, _, width, height]| width * height < 0.9 * deck.width_pt * deck.height_pt)
            || layout
                .placeholders
                .iter()
                .any(|placeholder| placeholder.is_title_slot() || placeholder.is_footer_slot());
    }
    for (name, checked) in [
        ("Theme", theme_checked),
        ("Typography", typography_checked),
        ("Layout", layout_checked),
        ("Master/Footer", master_footer_checked),
    ] {
        summary
            .dimensions
            .entry(name.to_owned())
            .or_default()
            .checked = checked;
    }
}

fn has_text_nodes(node: &LayoutNode) -> bool {
    is_text(&node.node.kind) || node.children.iter().any(has_text_nodes)
}

fn diagnostic_rule(diagnostic: &Diagnostic) -> Option<&str> {
    diagnostic
        .message
        .strip_prefix('[')?
        .split_once(']')
        .map(|(rule, _)| rule)
}

fn summarize_dimensions(out: &mut Conformance, profile: TemplateFidelityProfile) {
    for diagnostic in &mut out.diagnostics {
        let Some(rule) = diagnostic_rule(diagnostic) else {
            continue;
        };
        let dimension = dimension_for_rule(rule);
        let status = out
            .summary
            .dimensions
            .entry(dimension.to_owned())
            .or_default();
        status.checked = true;
        if profile_enforces(profile, rule) && diagnostic.level != DiagnosticLevel::Advisory {
            diagnostic.level = DiagnosticLevel::Warning;
            status.enforced_findings += 1;
        } else {
            diagnostic.level = DiagnosticLevel::Advisory;
            status.advisory_findings += 1;
        }
        status.findings += 1;
    }
    for (rule, count) in &out.summary.exceptions {
        out.summary
            .dimensions
            .entry(dimension_for_rule(rule).to_owned())
            .or_default()
            .exceptions += count;
    }
}

fn dimension_for_rule(rule: &str) -> &'static str {
    match rule {
        "theme" | "drift" | "color" => "Theme",
        "font" | "size" | "guidance-size" | "guidance-lines" | "guidance-case"
        | "source-citation" => "Typography",
        "footer" | "title" | "blank" | "artwork" | "master-artwork" => "Master/Footer",
        _ => "Layout",
    }
}

fn profile_name(profile: TemplateFidelityProfile) -> &'static str {
    match profile {
        TemplateFidelityProfile::Strict => "strict",
        TemplateFidelityProfile::Guided => "guided",
        TemplateFidelityProfile::BrandOnly => "brand-only",
    }
}

fn profile_enforces(profile: TemplateFidelityProfile, rule: &str) -> bool {
    match profile {
        TemplateFidelityProfile::Strict => true,
        TemplateFidelityProfile::Guided => matches!(
            rule,
            "theme" | "drift" | "color" | "font" | "footer" | "artwork" | "master-artwork"
        ),
        TemplateFidelityProfile::BrandOnly => matches!(rule, "color" | "font" | "footer"),
    }
}

fn count_guidance_findings(findings: &[Diagnostic], summary: &mut ConformanceSummary) {
    for finding in findings {
        if let Some(rule) = finding
            .message
            .strip_prefix('[')
            .and_then(|message| message.split_once(']'))
            .map(|(rule, _)| rule)
            && GUIDANCE_RULES.contains(&rule)
        {
            *summary
                .guidance_findings
                .entry(rule.to_owned())
                .or_default() += 1;
        }
    }
}

const GUIDANCE_RULES: [&str; 5] = [
    "guidance-size",
    "guidance-lines",
    "guidance-case",
    "as-provided",
    "source-citation",
];

type Slot = (Option<String>, Option<String>);

/// A declared exception, with the element that declares it and how often it was used.
struct Exception {
    rule: String,
    reason: String,
    node: Node,
    /// Depth range of the declaring element in the walk: active for it and its descendants.
    scope: usize,
    used: usize,
}

struct SlideCheck<'a> {
    slide: &'a LayoutSlide,
    layout: &'a TemplateSlideLayout,
    guidance: &'a TemplateGuidance,
    tpl: &'a TemplatePackage,
    theme: &'a Theme,
    policy: Option<&'a TemplatePolicy>,
    size: (f32, f32),
    findings: Vec<Diagnostic>,
    exceptions: Vec<Exception>,
    bound: Vec<Slot>,
    classes: [usize; 6],
}

impl SlideCheck<'_> {
    fn run(&mut self) {
        let slide = self.slide;
        let root = &slide.root;
        self.declare(&root.node, 0);
        let mut next_scope = 1;
        for child in &root.children {
            self.walk(child, true, &mut next_scope);
        }
        self.slide_rules();
    }

    /// Record the exceptions `node` declares, active within `scope`.
    fn declare(&mut self, node: &Node, scope: usize) {
        let Some(spec) = node.attrs.get(EXCEPTION_ATTR) else {
            return;
        };
        for entry in spec.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let (rule, reason) = entry.split_once(':').unwrap_or((entry, ""));
            self.exceptions.push(Exception {
                rule: rule.trim().to_ascii_lowercase(),
                reason: reason.trim().to_owned(),
                node: node.clone(),
                scope,
                used: 0,
            });
        }
    }

    /// Report a finding unless an active exception for `rule` accepts it.
    fn finding(&mut self, rule: &str, node: &Node, scopes: &[usize], message: String) {
        if let Some(exception) = self
            .exceptions
            .iter_mut()
            .rev()
            .find(|e| e.rule == rule && !e.reason.is_empty() && scopes.contains(&e.scope))
        {
            exception.used += 1;
            return;
        }
        let mut finding = warning(self.slide, node, format!("[{rule}] {message}"));
        if rule == "guidance-case" {
            finding.level = DiagnosticLevel::Advisory;
        }
        self.findings.push(finding);
    }

    fn walk(&mut self, ln: &LayoutNode, top_level: bool, next_scope: &mut usize) {
        let mut scopes = vec![0];
        self.walk_scoped(ln, top_level, next_scope, &mut scopes);
    }

    fn walk_scoped(
        &mut self,
        ln: &LayoutNode,
        top_level: bool,
        next_scope: &mut usize,
        scopes: &mut Vec<usize>,
    ) {
        if ln.style.display == Display::None || ln.node.hidden {
            return;
        }
        let scope = *next_scope;
        *next_scope += 1;
        self.declare(&ln.node, scope);
        scopes.push(scope);
        if let Some(ph) = &ln.placeholder_match {
            self.bound.push((ph.ph_type.clone(), ph.ph_idx.clone()));
            self.classify_bound(ln, ph);
            self.check_placeholder(ln, ph, scopes);
        } else {
            self.classify_free(ln);
            if draws_object(ln) && self.has_convention(GuidanceConventionKind::AsProvided) {
                self.finding(
                    "as-provided",
                    &ln.node,
                    scopes,
                    format!(
                        "layout '{}' is to be used as provided; <{}> adds free content",
                        self.layout.name, ln.node.tag
                    ),
                );
            }
            self.check_free_paint(ln, scopes);
            if top_level {
                self.check_region(ln, scopes);
            }
            for child in &ln.children {
                self.walk_scoped(child, false, next_scope, scopes);
            }
        }
        scopes.pop();
    }

    fn classify_bound(&mut self, ln: &LayoutNode, ph: &PlaceholderMatch) {
        let footer = matches!(ph.ph_type.as_deref(), Some("ftr" | "sldNum" | "dt" | "hdr"));
        let class = if footer {
            4
        } else if ln.style.authored_text == AuthoredText::default() {
            0
        } else {
            1
        };
        self.classes[class] += 1;
    }

    fn classify_free(&mut self, ln: &LayoutNode) {
        if !draws_object(ln) {
            return;
        }
        let literal_fill = matches!(
            &ln.style.background,
            Some(Background::Solid(c)) if c.theme.is_none() && c.a > 0.0
        );
        let literal_text = is_text(&ln.node.kind)
            && ln.style.authored_text.has(AuthoredText::COLOR)
            && ln.style.color.theme.is_none();
        let literal = literal_fill
            || literal_text
            || (is_text(&ln.node.kind) && ln.style.font_theme.is_none());
        self.classes[if literal { 3 } else { 2 }] += 1;
    }

    fn check_placeholder(&mut self, ln: &LayoutNode, ph: &PlaceholderMatch, scopes: &[usize]) {
        let layout = &self.layout.name;
        let name = ln.node.placeholder.as_deref().unwrap_or("placeholder");
        // A table sizes its rows to their content inside the slot, so only its top edge and
        // width have to match.
        let rect = match ln.node.kind {
            NodeKind::Table { .. } => Rect {
                height: ph.layout_rect.map_or(ln.rect.height, |frame| frame.height),
                ..ln.rect
            },
            _ => ln.rect,
        };
        if let Some(frame) = ph.layout_rect
            && !ph.inherits_frame(rect)
        {
            self.finding(
                "frame",
                &ln.node,
                scopes,
                format!(
                    "placeholder '{name}' is at {} but layout '{layout}' puts it at {}; \
                     remove the authored position and size to keep the layout's frame",
                    describe(ln.rect),
                    describe(frame),
                ),
            );
        }
        let slot_rules = self
            .guidance
            .slots
            .iter()
            .filter(|rule| matches_binding(self.layout, ph, rule.binding.as_deref()))
            .collect::<Vec<_>>();
        if is_text(&ln.node.kind)
            && !slot_rules.iter().any(|rule| !rule.secondary)
            && let Some(size) = ph.text.font_size_pt
            && (ln.style.font_size - size).abs() > 0.05
            && !self
                .policy
                .is_some_and(|p| p.approves_size(ph.ph_type.as_deref(), ln.style.font_size))
        {
            self.finding(
                "size",
                &ln.node,
                scopes,
                format!(
                    "placeholder '{name}' sets font-size {}pt but layout '{layout}' uses {}pt; \
                     remove the font-size, approve the size in template-policy.json, or \
                     declare template-exception=\"size: why\"",
                    round(ln.style.font_size),
                    round(size),
                ),
            );
        }
        self.check_guidance(ln, ph, &slot_rules, scopes);
        if is_text(&ln.node.kind)
            && ln.style.authored_text.has(AuthoredText::FAMILY)
            && let Some(face) = self.literal_face(ln)
        {
            self.finding(
                "font",
                &ln.node,
                scopes,
                format!("text uses '{face}', which is not one of the theme's fonts"),
            );
        }
    }

    fn has_convention(&self, kind: GuidanceConventionKind) -> bool {
        self.guidance
            .conventions
            .iter()
            .any(|rule| rule.kind == kind)
    }

    fn check_guidance(
        &mut self,
        ln: &LayoutNode,
        ph: &PlaceholderMatch,
        rules: &[&GuidanceSlot],
        scopes: &[usize],
    ) {
        let Some(paragraphs) = guidance_paragraphs(&ln.node.kind) else {
            return;
        };
        let is_title = matches!(ph.ph_type.as_deref(), Some("title" | "ctrTitle"));
        let name = ln.node.placeholder.as_deref().unwrap_or("placeholder");
        let allowed = |secondary| {
            rules
                .iter()
                .filter(|rule| rule.secondary == secondary)
                .flat_map(|rule| rule.sizes_pt.iter().copied())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let primary = allowed(false);
        let secondary = allowed(true);
        let mut invalid = Vec::new();
        if ln.style.authored_text.has(AuthoredText::SIZE)
            && !primary.is_empty()
            && !contains_size(&primary, ln.style.font_size)
        {
            invalid.push(ln.style.font_size);
        }
        for span in paragraphs.iter().flat_map(|paragraph| paragraph.iter()) {
            if let Some(size) = span.font_size {
                let allowed = if !secondary.is_empty() && !contains_size(&primary, size) {
                    &secondary
                } else {
                    &primary
                };
                if !allowed.is_empty() && !contains_size(allowed, size) && !invalid.contains(&size)
                {
                    invalid.push(size);
                }
            }
        }
        if !invalid.is_empty() {
            self.finding("guidance-size", &ln.node, scopes, format!(
                "placeholder '{name}' uses sizes {invalid:?} pt; sample guidance allows {primary:?} pt for primary text and {secondary:?} pt for secondary text"
            ));
        }
        if let Some(usage) = &ln.text_usage
            && let Some(max) = rules
                .iter()
                .filter(|rule| !rule.secondary)
                .filter_map(|rule| rule.max_lines)
                .max()
        {
            let lines = if is_title {
                let title_size = usage.line_sizes.iter().copied().fold(0.0, f32::max);
                usage
                    .line_sizes
                    .iter()
                    .filter(|&&size| (size - title_size).abs() < 0.05)
                    .count()
            } else {
                usage.lines
            };
            if lines > max {
                self.finding("guidance-lines", &ln.node, scopes, format!(
                    "placeholder '{name}' renders on {lines} lines; sample guidance allows at most {max}"
                ));
            }
        }
        if is_title
            && rules
                .iter()
                .any(|rule| !rule.secondary && rule.sentence_case)
            && likely_title_case(&paragraphs)
        {
            self.finding("guidance-case", &ln.node, scopes, format!(
                "placeholder '{name}' appears to use Title Case; the samples ask for sentence case"
            ));
        }
        if self.guidance.conventions.iter().any(|rule| {
            rule.kind == GuidanceConventionKind::NumberedSources
                && (matches_binding(self.layout, ph, rule.binding.as_deref())
                    || rule.binding.is_none()
                        && !is_title
                        && !matches!(ph.ph_type.as_deref(), Some("ftr" | "sldNum" | "dt" | "hdr")))
        }) && !paragraphs
            .iter()
            .flat_map(|paragraph| paragraph.iter())
            .rev()
            .find(|span| !span.text.trim().is_empty())
            .is_some_and(|span| {
                span.superscript && span.text.trim().chars().all(|ch| ch.is_ascii_digit())
            })
        {
            self.finding(
                "source-citation",
                &ln.node,
                scopes,
                format!("claim in placeholder '{name}' needs a trailing superscript source number"),
            );
        }
    }

    /// Off-theme colours and faces on a free element.
    fn check_free_paint(&mut self, ln: &LayoutNode, scopes: &[usize]) {
        if let Some(color) = self.literal_paint(ln) {
            self.finding(
                "color",
                &ln.node,
                scopes,
                format!(
                    "<{}> uses {}, which is not in the theme's palette; use a theme token \
                     such as accent1, or declare template-exception=\"color: why\"",
                    ln.node.tag,
                    color.to_css()
                ),
            );
        }
        if let Some(face) = self.literal_face(ln) {
            self.finding(
                "font",
                &ln.node,
                scopes,
                format!(
                    "text uses '{face}', which is not one of the theme's fonts; leave the \
                     font unset or use font-family: heading or body"
                ),
            );
        }
    }

    /// A colour the element paints that is neither theme-linked nor a theme palette value.
    fn literal_paint(&self, ln: &LayoutNode) -> Option<Color> {
        if !matches!(
            ln.node.kind,
            NodeKind::Text { .. }
                | NodeKind::Bullets { .. }
                | NodeKind::Shape { .. }
                | NodeKind::Box { .. }
                | NodeKind::Row { .. }
                | NodeKind::Column { .. }
                | NodeKind::Stack { .. }
        ) {
            return None;
        }
        // The palette is the template theme's colours, not presentlib's own named colours.
        let off_palette = |c: Color| {
            c.theme.is_none()
                && c.a > 0.0
                && !self
                    .theme
                    .colors
                    .values()
                    .any(|t| t.theme.is_some() && *t == c)
        };
        if let Some(Background::Solid(fill)) = &ln.style.background
            && off_palette(*fill)
        {
            return Some(*fill);
        }
        (is_text(&ln.node.kind)
            && ln.style.authored_text.has(AuthoredText::COLOR)
            && off_palette(ln.style.color))
        .then_some(ln.style.color)
    }

    /// The face of a text element when it is not one of the theme's fonts.
    fn literal_face(&self, ln: &LayoutNode) -> Option<String> {
        if !is_text(&ln.node.kind) || ln.style.font_theme.is_some() {
            return None;
        }
        let face = ln.style.font_family.as_str();
        let theme_faces = [
            self.theme.heading_font.as_str(),
            self.theme.body_font.as_str(),
            self.theme.mono_font.as_str(),
        ];
        (!theme_faces
            .iter()
            .any(|known| known.eq_ignore_ascii_case(face)))
        .then(|| face.to_owned())
    }

    fn check_region(&mut self, ln: &LayoutNode, scopes: &[usize]) {
        let (width, height) = self.size;
        if !draws_object(ln) || ln.rect.width <= 0.0 || ln.rect.height <= 0.0 {
            return;
        }
        // A full-bleed element is a background, not content.
        if ln.rect.width * ln.rect.height >= 0.9 * width * height {
            return;
        }
        let rect = [ln.rect.x, ln.rect.y, ln.rect.width, ln.rect.height];
        let regions = self.layout.content_regions(width, height);
        if !regions.is_empty() && !regions.iter().any(|region| contains(*region, rect)) {
            let spans_slots = regions.len() > 1
                && contains(regions.iter().copied().reduce(union).unwrap_or(rect), rect);
            let message = if spans_slots {
                format!(
                    "<{}> at {} spans several content slots of layout '{}'; keep it in one \
                     slot, or declare template-exception=\"safe-area: why\"",
                    ln.node.tag,
                    describe(ln.rect),
                    self.layout.name
                )
            } else {
                format!(
                    "<{}> at {} is outside the content region of layout '{}'",
                    ln.node.tag,
                    describe(ln.rect),
                    self.layout.name
                )
            };
            self.finding("safe-area", &ln.node, scopes, message);
        }
        if self
            .layout
            .protected_artwork(width, height)
            .iter()
            .any(|art| overlap(*art, rect) > 1.0)
        {
            self.finding(
                "artwork",
                &ln.node,
                scopes,
                format!(
                    "<{}> at {} covers the template's artwork",
                    ln.node.tag,
                    describe(ln.rect)
                ),
            );
        }
    }

    fn slide_rules(&mut self) {
        if self.has_convention(GuidanceConventionKind::NumberedSources)
            && !speaker_notes_have_source(self.slide)
        {
            self.finding(
                "source-citation",
                &self.slide.root.node,
                &[0],
                "speaker notes need an http(s):// source URL for the numbered citations".into(),
            );
        }
        let slide = self.slide;
        let root = &slide.root.node;
        let layout = self.layout;
        let scopes = [0];
        if root
            .attrs
            .get("show-master-artwork")
            .is_some_and(|v| v == "false")
        {
            self.finding(
                "master-artwork",
                root,
                &scopes,
                "the slide hides the template master's artwork".into(),
            );
        }
        if layout.has_title()
            && !self
                .bound
                .iter()
                .any(|(kind, _)| matches!(kind.as_deref(), Some("title" | "ctrTitle")))
        {
            self.finding(
                "title",
                root,
                &scopes,
                format!(
                    "layout '{}' has a title the slide leaves empty; bind a heading with \
                     placeholder=\"title\" or use bind=\"auto\"",
                    layout.name
                ),
            );
        }
        if !layout.has_title()
            && slide.root.children.iter().any(|c| is_heading(&c.node))
            && let Some(titled) = self.tpl.layouts.iter().find(|l| {
                // A layout with a title and nothing else, such as Title Only.
                l.master_path == layout.master_path
                    && l.has_title()
                    && l.placeholders
                        .iter()
                        .all(|ph| ph.is_title() || ph.is_footer_slot())
            })
        {
            self.finding(
                "blank",
                root,
                &scopes,
                format!(
                    "the slide has a heading on layout '{}', which has no title; layout '{}' \
                     has one",
                    layout.name, titled.name
                ),
            );
        }
        if root.attrs.contains_key("no-footer") || root.attrs.contains_key("no-master") {
            return;
        }
        for ph in &layout.placeholders {
            let what = match ph.ph_type.as_deref() {
                Some("ftr") => "footer",
                Some("sldNum") => "slide-number",
                _ => continue,
            };
            if self
                .bound
                .iter()
                .any(|(kind, idx)| *kind == ph.ph_type && *idx == ph.ph_idx)
            {
                continue;
            }
            self.finding(
                "footer",
                root,
                &scopes,
                format!(
                    "layout '{}' has a {what} placeholder ({}) that this slide leaves empty; \
                     bind it with placeholder=\"{what}\", add footers=\"template\" to <deck>, \
                     or mark the slide no-footer",
                    layout.name,
                    ph.binding_spec(),
                ),
            );
        }
    }
}

fn speaker_notes_have_source(slide: &LayoutSlide) -> bool {
    fn url(word: &str) -> bool {
        let word = word.trim_start_matches(['(', '<', '[', '"']);
        word.strip_prefix("https://")
            .or_else(|| word.strip_prefix("http://"))
            .is_some_and(|host| host.starts_with(char::is_alphanumeric))
    }
    if slide
        .notes
        .as_deref()
        .is_some_and(|notes| notes.split_whitespace().any(url))
    {
        return true;
    }
    let spans_have_source = |spans: &[presentlib_ir::RichSpan]| {
        spans
            .iter()
            .any(|span| span.href.as_deref().is_some_and(url))
    };
    slide.rich_notes.iter().flatten().any(|block| match block {
        presentlib_ir::NoteBlock::Paragraph(spans) => spans_have_source(spans),
        presentlib_ir::NoteBlock::List { items, .. } => {
            items.iter().any(|spans| spans_have_source(spans))
        }
    })
}

fn matches_binding(
    layout: &TemplateSlideLayout,
    ph: &PlaceholderMatch,
    binding: Option<&str>,
) -> bool {
    binding
        .and_then(|value| layout.placeholder(value).ok())
        .is_some_and(|slot| slot.ph_type == ph.ph_type && slot.ph_idx == ph.ph_idx)
}

fn contains_size(sizes: &std::collections::BTreeSet<u32>, size: f32) -> bool {
    sizes
        .iter()
        .any(|&allowed| (allowed as f32 - size).abs() < 0.05)
}

fn guidance_paragraphs(kind: &NodeKind) -> Option<Vec<&[presentlib_ir::RichSpan]>> {
    match kind {
        NodeKind::Text { paragraphs, .. }
        | NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => Some(paragraphs.iter().map(Vec::as_slice).collect()),
        NodeKind::Bullets { items, .. } => {
            let mut flat = Vec::new();
            presentlib_ir::text::flatten_bullets(items, 0, &mut flat);
            Some(flat.into_iter().map(|(_, spans)| spans).collect())
        }
        _ => None,
    }
}

fn likely_title_case(paragraphs: &[&[presentlib_ir::RichSpan]]) -> bool {
    let title: String = paragraphs
        .first()
        .into_iter()
        .flat_map(|p| p.iter())
        .map(|span| span.text.as_str())
        .collect();
    let words = title
        .split(|ch: char| !ch.is_alphabetic())
        .filter(|word| !word.is_empty());
    let significant: Vec<_> = words
        .filter(|word| {
            word.chars().any(char::is_lowercase)
                && !matches!(
                    word.to_ascii_lowercase().as_str(),
                    "and" | "or" | "the" | "a" | "an" | "of" | "in" | "to" | "for" | "on"
                )
        })
        .collect();
    significant.len() >= 3
        && significant
            .iter()
            .all(|word| word.starts_with(char::is_uppercase))
}

fn is_text(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Text { .. }
            | NodeKind::Bullets { .. }
            | NodeKind::Math { .. }
            | NodeKind::Shape { label: Some(_), .. }
    )
}

fn is_heading(node: &Node) -> bool {
    matches!(node.kind, NodeKind::Text { .. })
        && matches!(node.tag.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Whether the element draws something of its own: text, a shape, media, or a filled box.
fn draws_object(ln: &LayoutNode) -> bool {
    match ln.node.kind {
        NodeKind::Box { .. }
        | NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Grid { .. } => {
            ln.style.background.is_some() || ln.children.iter().any(draws_object)
        }
        NodeKind::Spacer => false,
        _ => true,
    }
}

const TOLERANCE_PT: f32 = 2.0;

fn contains(outer: [f32; 4], inner: [f32; 4]) -> bool {
    inner[0] >= outer[0] - TOLERANCE_PT
        && inner[1] >= outer[1] - TOLERANCE_PT
        && inner[0] + inner[2] <= outer[0] + outer[2] + TOLERANCE_PT
        && inner[1] + inner[3] <= outer[1] + outer[3] + TOLERANCE_PT
}

fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let x = a[0].min(b[0]);
    let y = a[1].min(b[1]);
    [
        x,
        y,
        (a[0] + a[2]).max(b[0] + b[2]) - x,
        (a[1] + a[3]).max(b[1] + b[3]) - y,
    ]
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
    let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    w.max(0.0) * h.max(0.0)
}

fn round(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn describe(rect: Rect) -> String {
    format!(
        "({}, {}) {}x{}pt",
        round(rect.x),
        round(rect.y),
        round(rect.width),
        round(rect.height)
    )
}

fn warning(slide: &LayoutSlide, node: &Node, message: String) -> Diagnostic {
    Diagnostic {
        level: DiagnosticLevel::Warning,
        slide: Some(slide.index + 1),
        node_id: node.id.clone(),
        span: node.span,
        message,
    }
}

/// Advisory for a large unused band in an occupied, explicitly defined content slot.
pub fn template_density(deck: &LayoutDeck, policy: Option<&TemplatePolicy>) -> Vec<Diagnostic> {
    let Some(tpl) = &deck.template_pkg else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for slide in &deck.slides {
        if slide.root.node.attrs.contains_key("pptx") {
            continue;
        }
        let Some(layout) = tpl.resolve_slide_layout(slide.layout.as_deref()) else {
            continue;
        };
        if tpl
            .layout_guidance(layout, policy)
            .conventions
            .iter()
            .any(|rule| rule.kind == GuidanceConventionKind::LeaveSpace)
        {
            continue;
        }
        for slot in layout.placeholders.iter().filter(|ph| ph.is_content_slot()) {
            let region = slot.frame();
            let mut used = None;
            for node in &slide.root.children {
                collect_slot_content(node, region, &mut used);
            }
            let Some([x, y, w, h]) = used else { continue };
            let below = region[1] + region[3] - y - h;
            let right = region[0] + region[2] - x - w;
            let left = x - region[0];
            let message = [
                (below, region[3], "below its content"),
                (right.max(left), region[2], "beside its content"),
            ]
            .into_iter()
            .filter(|(empty, full, _)| *empty > 200.0 && *empty > 0.35 * *full)
            .max_by(|a, b| (a.0 / a.1).total_cmp(&(b.0 / b.1)));
            if let Some((empty, full, where_)) = message {
                let mut advisory = warning(
                    slide,
                    &slide.root.node,
                    format!(
                        "content slot {} is {:.0}% empty {where_}; grow the type to the layout's size or the visual to the slot",
                        slot.binding_spec(),
                        100.0 * empty / full
                    ),
                );
                advisory.level = DiagnosticLevel::Advisory;
                out.push(advisory);
            }
        }
    }
    out
}

fn collect_slot_content(node: &LayoutNode, region: [f32; 4], used: &mut Option<[f32; 4]>) {
    if node.style.display == Display::None || node.node.hidden {
        return;
    }
    if draws_object(node) {
        let mut rect = node.picture_frame();
        if let Some(text) = &node.text_usage {
            let available_w = (rect.width - node.style.padding.horizontal()).max(0.0);
            let available_h = (rect.height - node.style.padding.vertical()).max(0.0);
            let w = text.width.min(available_w);
            let h = text.height.min(available_h);
            rect.x += node.style.padding.left
                + match node.style.text_align {
                    presentlib_ir::HAlign::Center => (available_w - w) / 2.0,
                    presentlib_ir::HAlign::Right => available_w - w,
                    _ => 0.0,
                };
            rect.y += node.style.padding.top
                + match node.style.vertical_align {
                    presentlib_ir::VAlign::Middle => (available_h - h) / 2.0,
                    presentlib_ir::VAlign::Bottom => available_h - h,
                    _ => 0.0,
                };
            rect.width = w;
            rect.height = h;
        }
        let x = rect.x.max(region[0]);
        let y = rect.y.max(region[1]);
        let w = (rect.x + rect.width).min(region[0] + region[2]) - x;
        let h = (rect.y + rect.height).min(region[1] + region[3]) - y;
        let frame = [x, y, w, h];
        if w > 0.0 && h > 0.0 && w * h >= rect.width * rect.height * 0.5 {
            *used = Some(used.map_or(frame, |previous| union(previous, frame)));
        }
    }
    for child in &node.children {
        collect_slot_content(child, region, used);
    }
}

#[cfg(test)]
mod fidelity_profile_tests {
    use super::{TemplateFidelityProfile, profile_enforces};

    #[test]
    fn profiles_enforce_only_their_declared_template_rules() {
        assert!(profile_enforces(TemplateFidelityProfile::Strict, "frame"));
        for rule in [
            "theme",
            "color",
            "font",
            "footer",
            "artwork",
            "master-artwork",
        ] {
            assert!(
                profile_enforces(TemplateFidelityProfile::Guided, rule),
                "{rule}"
            );
        }
        for rule in ["frame", "size", "safe-area", "title"] {
            assert!(
                !profile_enforces(TemplateFidelityProfile::Guided, rule),
                "{rule}"
            );
        }
        for rule in ["color", "font", "footer"] {
            assert!(
                profile_enforces(TemplateFidelityProfile::BrandOnly, rule),
                "{rule}"
            );
        }
        for rule in ["theme", "artwork", "master-artwork", "frame", "title"] {
            assert!(
                !profile_enforces(TemplateFidelityProfile::BrandOnly, rule),
                "{rule}"
            );
        }
    }
}
