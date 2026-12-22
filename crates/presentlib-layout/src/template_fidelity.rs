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

use presentlib_ir::{
    Color, Diagnostic, DiagnosticLevel, Node, NodeKind, TemplatePackage, TemplatePolicy,
    TemplateSlideLayout, Theme,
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
    pub slides: usize,
    /// Slides with no finding left (accepted exceptions do not count against a slide).
    pub conforming_slides: usize,
    /// Accepted findings per rule id.
    pub exceptions: BTreeMap<String, usize>,
    /// Objects per contract class: A bound and inheriting, B bound with authored values,
    /// C free and theme-linked, D free and literal, E template-supplied, F reused verbatim.
    pub classes: [usize; 6],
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
    let Some(tpl) = deck.template_pkg.as_deref() else {
        return Conformance::default();
    };
    let mut out = Conformance::default();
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
        let mut check = SlideCheck {
            slide,
            layout,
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
        if findings.is_empty() && !unknown_layout {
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
    out
}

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
            .find(|e| e.rule == rule && scopes.contains(&e.scope))
        {
            exception.used += 1;
            return;
        }
        self.findings
            .push(warning(self.slide, node, format!("[{rule}] {message}")));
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
        if is_text(&ln.node.kind)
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
