//! Deck-level styling: the styled tree types and the `style_deck` entry point.

use presentlib_ir::SlideAdvance;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use presentlib_ir::{
    CustomShow, Deck, DeckMetadata, Diagnostic, FontFaceRule, Length, Node, NodeKind, NoteBlock,
    RichSpan, SlideSection, Spacing, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout,
    TemplateTextStyle, TextField, Theme, Transition, Weight,
};
use serde::{Deserialize, Serialize};

use crate::cascade::{RuleIndex, StyleCtx, style_node, supports_condition};
use crate::computed::{Background, ComputedStyle, Position};
use crate::layers::layer_indices;
use crate::selectors::SiblingPos;
use crate::values::resolve_custom_properties;

const MAX_CASCADE_WORK_PER_PASS: usize = 8_000_000;

fn work_limit_diagnostic(message: &str) -> Diagnostic {
    Diagnostic {
        level: presentlib_ir::DiagnosticLevel::Error,
        slide: None,
        node_id: None,
        span: None,
        message: message.into(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledNode {
    pub node: Node,
    pub style: ComputedStyle,
    pub children: Vec<StyledNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledLayout {
    pub name: String,
    /// `<layout type="...">`, the PowerPoint layout type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_type: Option<String>,
    /// `<layout master="...">`, the base master for `presentlib template build`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledSlide {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub transition: Option<Transition>,
    #[serde(default, skip_serializing_if = "SlideAdvance::is_default")]
    pub advance: SlideAdvance,
    #[serde(default)]
    pub layout: Option<String>,
    /// The slide's theme when its template layout's master has another theme or colour map
    /// than the deck's; `None` when the deck theme applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledDeck {
    pub title: Option<String>,
    #[serde(default)]
    pub metadata: DeckMetadata,
    #[serde(default)]
    pub sections: Vec<SlideSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_shows: Vec<CustomShow>,
    pub kiosk_mode: bool,
    pub show_loop: bool,
    #[serde(default)]
    pub font_faces: Vec<FontFaceRule>,
    #[serde(skip)]
    pub template_pkg: Option<Arc<TemplatePackage>>,
    /// `<deck theme="...">` replaced the template's theme.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub theme_overrides_template: bool,
    /// `<deck template-fidelity="off">`: the strict template conformance checks are skipped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_template_fidelity: bool,
    pub theme: Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    #[serde(default)]
    pub layouts: Vec<StyledLayout>,
    pub slides: Vec<StyledSlide>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}

/// Resolve CSS stylesheets, theme tokens, inline styles, and HTML attributes across an entire deck.
pub fn style_deck(deck: &Deck) -> StyledDeck {
    style_deck_with_container_sizes(deck, &ContainerSizes::new())
}

pub type ContainerWidths = HashMap<(usize, Vec<usize>), f32>;
pub type ContainerSizes = HashMap<(usize, Vec<usize>), (f32, Option<f32>)>;

/// Re-evaluate container conditions with content widths from a previous layout pass.
pub fn style_deck_with_container_widths(deck: &Deck, widths: &ContainerWidths) -> StyledDeck {
    let sizes = widths
        .iter()
        .map(|(key, width)| (key.clone(), (*width, None)))
        .collect();
    style_deck_with_container_sizes(deck, &sizes)
}

/// Re-evaluate container conditions with content sizes from a previous layout pass.
pub fn style_deck_with_container_sizes(deck: &Deck, sizes: &ContainerSizes) -> StyledDeck {
    style_deck_with_cascade_budget(deck, sizes, MAX_CASCADE_WORK_PER_PASS)
}

fn deck_theme(deck: &Deck) -> Theme {
    let mut theme = Theme::by_name(&deck.theme);
    if !deck.theme_explicit
        && let Some(tpl) = &deck.template_pkg
    {
        tpl.apply_to_theme(&mut theme);
    }
    theme
}

fn style_deck_with_cascade_budget(
    deck: &Deck,
    sizes: &ContainerSizes,
    budget: usize,
) -> StyledDeck {
    let mut theme = deck_theme(deck);
    let layers = layer_indices(&deck.stylesheets);
    let (vars, font_faces, diagnostics) = collect_deck_root_inputs(deck, &layers);
    let empty_vars = crate::values::VarScope::empty();
    let root_scope = resolve_custom_properties(&empty_vars, vars);
    let root_vars = root_scope.into_present_map();
    theme.apply_css_vars(&root_vars);
    // Default text sizes are designed for a 960 pt canvas; a larger template canvas scales them.
    let scale = deck
        .template_pkg
        .as_ref()
        .map_or(1.0, |_| deck.size.width_pt / 960.0);
    theme.scale_text_styles(scale);
    let root_scope = resolve_custom_properties(&empty_vars, root_vars.clone());
    let diagnostics = RefCell::new(diagnostics);
    let generated_bytes = Cell::new(0usize);
    let animation_budget = crate::animation::AnimationBudget::new();
    let cascade_work = Cell::new(budget);
    let source_nodes = crate::native_text::SourceNodes::default();
    let has_generated = has_generated_rules(&deck.stylesheets);
    let counters = RefCell::new(crate::counters::Counters::default());
    let container_ancestors = RefCell::new(Vec::new());

    let root_default = root_default_for_deck(deck, &theme);
    let rules = RuleIndex::new(&deck.stylesheets);
    let cx = StyleCtx {
        rules: &rules,
        layers: &layers,
        cascade_work: &cascade_work,
        vars: &root_scope,
        theme: &theme,
        viewport: deck.size,
        root_font: root_default.font_size,
        typography: Default::default(),
        diagnostics: &diagnostics,
        generated: None,
        has_generated,
        generated_bytes: &generated_bytes,
        counters: &counters,
        container_ancestors: &container_ancestors,
        container_sizes: sizes,
        container_scope: 0,
        count: has_generated,
        animation_budget: &animation_budget,
        source_nodes: &source_nodes,
        template: None,
    };
    cx.initialize_deck_counters(&root_default);

    let layout_themes = layout_themes(deck, &theme, &root_vars, scale);
    let slides = deck
        .slides
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let number = i + 1;
            let own = deck
                .template_pkg
                .as_deref()
                .and_then(|tpl| tpl.resolve_slide_layout(s.layout.as_deref()))
                .and_then(|layout| layout_themes.get(&layout.zip_path))
                .and_then(Option::as_ref);
            match own {
                Some((own_theme, own_default)) => {
                    let cx = StyleCtx {
                        theme: own_theme,
                        root_font: own_default.font_size,
                        ..cx
                    };
                    let mut slide = style_slide(s, number, deck, own_theme, own_default, cx);
                    slide.theme = Some(own_theme.clone());
                    slide
                }
                None => style_slide(s, number, deck, &theme, &root_default, cx),
            }
        })
        .collect();

    let layouts = deck
        .layouts
        .iter()
        .enumerate()
        .map(|(index, lo)| {
            let counters = RefCell::new(crate::counters::Counters::default());
            let cx = StyleCtx {
                counters: &counters,
                container_scope: deck.slides.len() + index,
                ..cx
            };
            cx.initialize_deck_counters(&root_default);
            style_layout(lo, deck.size, &root_default, cx)
        })
        .collect();

    if animation_budget.exhausted() {
        diagnostics
            .borrow_mut()
            .push(work_limit_diagnostic(crate::animation::ANIMATION_LIMIT));
    }
    if cascade_work.get() == 0 {
        diagnostics
            .borrow_mut()
            .push(work_limit_diagnostic("CSS cascade work limit exceeded"));
    }

    StyledDeck {
        title: deck.title.clone(),
        metadata: deck.metadata.clone(),
        sections: deck.sections.clone(),
        custom_shows: deck.custom_shows.clone(),
        kiosk_mode: deck.kiosk_mode,
        show_loop: deck.show_loop,
        font_faces,
        template_pkg: deck.template_pkg.clone(),
        theme_overrides_template: deck.theme_explicit && deck.template_pkg.is_some(),
        no_template_fidelity: deck.no_template_fidelity,
        theme,
        width_pt: deck.size.width_pt,
        height_pt: deck.size.height_pt,
        layouts,
        slides,
        diagnostics: diagnostics.into_inner(),
    }
}

fn layout_themes(
    deck: &Deck,
    theme: &Theme,
    root_vars: &HashMap<String, String>,
    scale: f32,
) -> HashMap<String, Option<(Theme, ComputedStyle)>> {
    // A slide on another master (or a layout with its own colour map) gets that layout's
    // theme; one theme per layout, built the same way as the deck's.
    let mut themes = HashMap::new();
    if let Some(tpl) = deck
        .template_pkg
        .as_deref()
        .filter(|_| !deck.theme_explicit)
    {
        for slide in &deck.slides {
            let Some(layout) = tpl.resolve_slide_layout(slide.layout.as_deref()) else {
                continue;
            };
            themes.entry(layout.zip_path.clone()).or_insert_with(|| {
                let mut own = Theme::by_name(&deck.theme);
                tpl.apply_layout_theme(Some(&layout.zip_path), &mut own);
                own.apply_css_vars(root_vars);
                own.scale_text_styles(scale);
                (own != *theme).then(|| {
                    let default = root_default_for_deck(deck, &own);
                    (own, default)
                })
            });
        }
    }
    themes
}

fn collect_deck_root_inputs(
    deck: &Deck,
    layers: &HashMap<&str, usize>,
) -> (HashMap<String, String>, Vec<FontFaceRule>, Vec<Diagnostic>) {
    let mut vars = HashMap::new();
    let mut important = HashMap::new();
    let mut font_faces = Vec::new();
    let mut diagnostics = deck.diagnostics.clone();
    let supports_theme = Theme::by_name(&deck.theme);
    let mut root_declarations = Vec::new();
    for (sheet_idx, sheet) in deck.stylesheets.iter().enumerate() {
        if sheet.root_rules.is_empty() {
            vars.extend(sheet.root_vars.clone());
        }
        for rule in &sheet.root_rules {
            if sheet.sources.get(rule.order).is_some_and(|src| {
                !src.applies(deck.size.width_pt, deck.size.height_pt)
                    || !src.container_queries.is_empty()
                    || !src
                        .supports
                        .iter()
                        .all(|condition| supports_condition(condition, &supports_theme))
            }) {
                continue;
            }
            for decl in &rule.declarations {
                let layer_order = match (decl.important, rule.layer.as_deref()) {
                    (true, None) => 0,
                    (false, None) => layers.len() + 1,
                    (true, Some(layer)) => layers
                        .get(layer)
                        .copied()
                        .map_or(layers.len(), |index| layers.len() - index),
                    (false, Some(layer)) => layers.get(layer).copied().map_or(1, |index| index + 1),
                };
                root_declarations.push((
                    decl.important,
                    layer_order,
                    sheet_idx,
                    rule.order,
                    rule.layer.clone(),
                    decl.name.clone(),
                    decl.value.clone(),
                ));
            }
        }
        font_faces.extend(sheet.font_faces.iter().cloned());
        diagnostics.extend(sheet.diagnostics.iter().cloned());
    }
    root_declarations.sort_by_key(|(important, layer_order, sheet_idx, rule_order, _, _, _)| {
        (*important, *layer_order, *sheet_idx, *rule_order)
    });
    let mut root_winners = HashMap::new();
    for (is_important, _, _, _, layer, name, value) in &root_declarations {
        root_winners.insert(
            (*is_important, layer.clone(), name.clone()),
            value.eq_ignore_ascii_case("revert-layer"),
        );
    }
    for (is_important, _, _, _, layer, name, value) in root_declarations {
        if root_winners
            .get(&(is_important, layer, name.clone()))
            .copied()
            .unwrap_or(false)
        {
            continue;
        }
        let target = if is_important {
            &mut important
        } else {
            &mut vars
        };
        target.insert(name, value);
    }
    vars.extend(important);
    (vars, font_faces, diagnostics)
}

fn style_root(
    root: &Node,
    size: presentlib_ir::SlideSize,
    root_default: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledNode {
    let only_child = SiblingPos {
        index: 0,
        siblings: &[],
    };
    let mut deck = Node::new("deck", NodeKind::Spacer);
    deck.lang.clone_from(&root_default.lang);
    deck.dir = Some(root_default.dir);
    let ancestor = crate::selectors::AncestorRef {
        node: &deck,
        pos: only_child,
    };
    let mut styled = style_node(root, &[ancestor], only_child, root_default, cx);
    styled.style.clear_explicit_size_math();
    styled.style.width = Length::Pt(size.width_pt);
    styled.style.height = Length::Pt(size.height_pt);
    styled
}

fn style_slide(
    s: &presentlib_ir::Slide,
    number: usize,
    deck: &Deck,
    theme: &Theme,
    root_default: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledSlide {
    let tpl = deck.template_pkg.as_deref();
    let layout = tpl.and_then(|tpl| tpl.resolve_slide_layout(s.layout.as_deref()));
    // Automatic binding first, so footer fill and placeholder text styles see its result.
    let auto = layout.filter(|_| deck.bind_auto).map(|layout| {
        let bound = crate::binding::auto_bind(&s.root, layout);
        for note in bound.notes {
            cx.diagnostics.borrow_mut().push(Diagnostic {
                level: presentlib_ir::DiagnosticLevel::Advisory,
                slide: Some(number),
                node_id: None,
                span: s.root.span,
                message: note,
            });
        }
        bound.root
    });
    let bound_root = auto.as_ref().and_then(Option::as_ref).unwrap_or(&s.root);
    let chrome = layout
        .filter(|_| deck.template_footers)
        .and_then(|layout| with_template_chrome(bound_root, layout, number));
    let cx = StyleCtx {
        template: tpl.map(|tpl| (tpl, s.layout.as_deref())),
        container_scope: number - 1,
        ..cx
    };
    let mut root = style_root(
        chrome.as_ref().unwrap_or(bound_root),
        deck.size,
        root_default,
        cx,
    );
    // Content that binds no placeholder flows in the layout's free content region, not from
    // the slide's corner, unless the slide sets its own padding.
    if let Some(layout) = layout.filter(|_| deck.bind_auto)
        && root.style.padding == Spacing::ZERO
        && let Some([x, y, w, h]) = crate::binding::flow_region(
            bound_root,
            layout,
            (deck.size.width_pt, deck.size.height_pt),
        )
    {
        root.style.padding = Spacing {
            top: y,
            right: (deck.size.width_pt - x - w).max(0.0),
            bottom: (deck.size.height_pt - y - h).max(0.0),
            left: x,
        };
    }
    // Slide root defaults to theme background unless a corporate template supplies the master chrome.
    if root.style.background.is_none() && tpl.is_none() {
        root.style.background = Some(Background::Solid(theme.background));
    }
    if let Some(tpl) = tpl {
        apply_template_placeholders(&mut root, s.layout.as_deref(), tpl);
    }
    StyledSlide {
        hidden: s.hidden,
        name: s.name.clone(),
        notes: s.notes.clone(),
        rich_notes: s.rich_notes.clone(),
        transition: s.transition,
        advance: s.advance,
        layout: s.layout.clone(),
        theme: None,
        root,
    }
}

fn apply_template_placeholders(
    node: &mut StyledNode,
    layout_name: Option<&str>,
    tpl: &TemplatePackage,
) {
    if let Some(spec) = node.node.placeholder.as_deref()
        && let Some(ph) = tpl.find_placeholder(layout_name, spec)
        && ph.accepts(&node.node.kind)
    {
        node.style.position = Position::Absolute;
        if node.style.left.is_none() {
            node.style.left = Some(Length::Pt(ph.x_pt));
        }
        if node.style.top.is_none() {
            node.style.top = Some(Length::Pt(ph.y_pt));
        }
        if node.style.width == Length::Auto {
            node.style.width = Length::Pt(ph.width_pt);
        }
        if node.style.height == Length::Auto {
            if matches!(node.node.kind, NodeKind::Table { .. }) {
                // Size table rows to their content inside the available placeholder height.
                if node.style.max_height.is_none() {
                    node.style.max_height = Some(Length::Pt(ph.height_pt));
                }
            } else {
                node.style.height = Length::Pt(ph.height_pt);
            }
        }
    }
    for child in &mut node.children {
        apply_template_placeholders(child, layout_name, tpl);
    }
}

/// Node kinds whose text takes the text style of the placeholder they bind. Containers pass it
/// on to their children.
fn takes_placeholder_text(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Text { .. }
            | NodeKind::Bullets { .. }
            | NodeKind::Math { .. }
            | NodeKind::Shape { .. }
            | NodeKind::Box { .. }
            | NodeKind::Column { .. }
            | NodeKind::Row { .. }
            | NodeKind::Stack { .. }
    )
}

fn style_layout(
    lo: &presentlib_ir::SlideLayoutDef,
    size: presentlib_ir::SlideSize,
    root_default: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledLayout {
    StyledLayout {
        name: lo.name.clone(),
        layout_type: lo.layout_type.clone(),
        master: lo.master.clone(),
        root: style_root(&lo.root, size, root_default, cx),
    }
}

/// The layout text style of the template placeholder `node` binds, if it binds one.
pub(crate) fn placeholder_text_style<'a>(
    node: &Node,
    template: Option<(&'a TemplatePackage, Option<&str>)>,
) -> Option<&'a TemplateTextStyle> {
    let (tpl, layout) = template?;
    let ph = tpl.find_placeholder(layout, node.placeholder.as_deref()?)?;
    (ph.accepts(&node.kind) && takes_placeholder_text(&node.kind)).then_some(&ph.text)
}

/// Text styles of paragraph levels 2–9 of the placeholder `node` binds, when it takes
/// placeholder text.
pub(crate) fn placeholder_levels<'a>(
    node: &Node,
    template: Option<(&'a TemplatePackage, Option<&str>)>,
) -> Option<&'a [TemplateTextStyle]> {
    let (tpl, layout) = template?;
    let ph = tpl.find_placeholder(layout, node.placeholder.as_deref()?)?;
    (ph.accepts(&node.kind) && takes_placeholder_text(&node.kind) && !ph.levels.is_empty())
        .then_some(ph.levels.as_slice())
}

/// Start a placeholder-bound node from the layout's text style, so the HTML defaults of its tag
/// (bold `h1` at 2em, say) do not override the template. Author CSS applied afterwards wins.
pub(crate) fn apply_placeholder_text_base(style: &mut ComputedStyle, text: &TemplateTextStyle) {
    if let Some(size) = text.font_size_pt {
        style.font_size = size;
    }
    if let Some(bold) = text.bold {
        style.font_weight = if bold { Weight::Bold } else { Weight::Regular };
    }
    if let Some(italic) = text.italic {
        style.italic = italic;
    }
    if let Some(family) = &text.font_family {
        style.font_family.clone_from(family);
        style.font_fallbacks.clear();
        // The placeholder inherits its face; the writer leaves it out.
        style.font_theme = None;
    }
    if let Some(color) = text.color {
        style.color = color;
    }
    if let Some(align) = text.align {
        style.text_align = align;
        style.text_align_start = None;
    }
    if let Some(anchor) = text.anchor {
        style.vertical_align = anchor;
    }
    if let Some(points) = text.line_spacing_pt {
        style.line_height_pt = Some(points);
    } else if let Some(pct) = text.line_spacing_pct {
        style.line_height = presentlib_ir::line_spacing::line_height_for_spc_pct(pct as f32);
        style.line_height_pt = None;
    }
    if let Some([left, top, right, bottom]) = text.insets_pt {
        style.padding = Spacing {
            top,
            right,
            bottom,
            left,
        };
        style.padding_lengths = [None; 4];
    }
}

/// A copy of `root` with the layout's footer and slide-number placeholders that it does not
/// bind itself added; `None` when nothing is missing or the slide opts out with `no-footer` or
/// `no-master`.
fn with_template_chrome(root: &Node, layout: &TemplateSlideLayout, number: usize) -> Option<Node> {
    if root.attrs.contains_key("no-footer") || root.attrs.contains_key("no-master") {
        return None;
    }
    let bound = bound_placeholders(root, layout);
    let missing: Vec<Node> = layout
        .placeholders
        .iter()
        .filter(|ph| !bound.iter().any(|b| b.same_slot(ph)))
        .filter_map(|ph| chrome_node(ph, number))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let mut root = root.clone();
    root.children_mut()?.extend(missing);
    Some(root)
}

/// The layout placeholders that nodes in `root` bind.
pub(crate) fn bound_placeholders<'a>(
    root: &Node,
    layout: &'a TemplateSlideLayout,
) -> Vec<&'a TemplatePlaceholder> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(ph) = node
            .placeholder
            .as_deref()
            .and_then(|spec| layout.placeholder(spec).ok())
        {
            out.push(ph);
        }
        stack.extend(node.children());
    }
    out
}

/// A text node bound to a footer (with the layout's own footer text) or slide-number
/// placeholder.
fn chrome_node(ph: &TemplatePlaceholder, number: usize) -> Option<Node> {
    let span = match ph.ph_type.as_deref() {
        Some("ftr") => RichSpan::plain(ph.default_text.clone()?),
        Some("sldNum") => RichSpan {
            field: Some(TextField::SlideNumber),
            ..RichSpan::plain(number.to_string())
        },
        _ => return None,
    };
    let paragraphs = span
        .text
        .split('\n')
        .map(|line| {
            vec![RichSpan {
                text: line.to_owned(),
                ..span.clone()
            }]
        })
        .collect();
    let mut node = Node::new(
        "p",
        NodeKind::Text {
            paragraphs,
            text_style: None,
            wrap: ph.text.wrap.unwrap_or(true),
            autofit: false,
        },
    );
    node.placeholder = Some(ph.binding_spec());
    Some(node)
}

fn has_generated_rules(stylesheets: &[presentlib_ir::Stylesheet]) -> bool {
    stylesheets
        .iter()
        .flat_map(|sheet| &sheet.rules)
        .flat_map(|rule| &rule.selectors)
        .any(|selector| {
            let leaf = selector
                .rest
                .last()
                .map_or(&selector.head, |(_, last)| last);
            leaf.pseudos
                .iter()
                .any(|pseudo| matches!(pseudo, presentlib_ir::PseudoClass::Generated(_)))
        })
}

fn root_default_for_deck(deck: &Deck, theme: &Theme) -> ComputedStyle {
    let mut style = ComputedStyle::root_default(theme);
    style.lang.clone_from(&deck.lang);
    if let Some(dir) = deck.dir {
        style.dir = dir;
        if dir == presentlib_ir::TextDir::Rtl {
            style.text_align = presentlib_ir::HAlign::Right;
        }
    }
    style
}
#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{ComplexSelector, CompoundSelector, StyleRule, Stylesheet};

    #[test]
    fn cascade_pass_shares_one_budget_across_slides() {
        let mut deck = Deck::default();
        deck.stylesheets.push(Stylesheet {
            rules: vec![StyleRule {
                selectors: vec![ComplexSelector {
                    head: CompoundSelector::default(),
                    rest: vec![],
                }],
                declarations: vec![],
                order: 0,
                layer: None,
            }],
            ..Default::default()
        });
        for _ in 0..2 {
            deck.slides.push(presentlib_ir::Slide {
                hidden: false,
                name: None,
                notes: None,
                rich_notes: None,
                transition: None,
                advance: Default::default(),
                layout: None,
                root: Node::new("slide", NodeKind::Column { children: vec![] }),
            });
        }
        let result = style_deck_with_cascade_budget(&deck, &ContainerSizes::new(), 5);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.level == presentlib_ir::DiagnosticLevel::Error
                && diagnostic.message == "CSS cascade work limit exceeded"
        }));
    }
}
