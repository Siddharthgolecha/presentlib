//! Deck-level styling: the styled tree types and the `style_deck` entry point.

use presentlib_ir::SlideAdvance;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use presentlib_ir::{
    Deck, DeckMetadata, Diagnostic, FontFaceRule, Length, Node, NodeKind, NoteBlock, SlideSection,
    TemplatePackage, Theme, Transition,
};
use serde::{Deserialize, Serialize};

use crate::cascade::{StyleCtx, style_node};
use crate::computed::{Background, ComputedStyle, Position};
use crate::selectors::SiblingPos;
use crate::values::resolve_custom_properties;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledNode {
    pub node: Node,
    pub style: ComputedStyle,
    pub children: Vec<StyledNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledLayout {
    pub name: String,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledSlide {
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub transition: Option<Transition>,
    #[serde(default, skip_serializing_if = "SlideAdvance::is_default")]
    pub advance: SlideAdvance,
    #[serde(default)]
    pub layout: Option<String>,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledDeck {
    pub title: Option<String>,
    #[serde(default)]
    pub metadata: DeckMetadata,
    #[serde(default)]
    pub sections: Vec<SlideSection>,
    #[serde(default)]
    pub font_faces: Vec<FontFaceRule>,
    #[serde(skip)]
    pub template_pkg: Option<Arc<TemplatePackage>>,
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
    let mut theme = Theme::by_name(&deck.theme);
    if !deck.theme_explicit
        && let Some(tpl) = &deck.template_pkg
    {
        tpl.apply_to_theme(&mut theme);
    }
    let (vars, font_faces, diagnostics) = collect_deck_root_inputs(deck);
    let empty_vars = crate::values::VarScope::empty();
    let root_scope = resolve_custom_properties(&empty_vars, vars);
    let root_vars = root_scope.into_present_map();
    theme.apply_css_vars(&root_vars);
    let root_scope = resolve_custom_properties(&empty_vars, root_vars);
    let diagnostics = RefCell::new(diagnostics);
    let generated_bytes = Cell::new(0usize);
    let animation_budget = crate::animation::AnimationBudget::new();
    let source_nodes = crate::native_text::SourceNodes::default();
    let has_generated = has_generated_rules(&deck.stylesheets);

    let root_default = root_default_for_deck(deck, &theme);
    let cx = StyleCtx {
        stylesheets: &deck.stylesheets,
        vars: &root_scope,
        theme: &theme,
        viewport: deck.size,
        root_font: root_default.font_size,
        typography: Default::default(),
        diagnostics: &diagnostics,
        generated: None,
        has_generated,
        generated_bytes: &generated_bytes,
        animation_budget: &animation_budget,
        source_nodes: &source_nodes,
    };

    let slides = deck
        .slides
        .iter()
        .map(|s| style_slide(s, deck, &theme, &root_default, cx))
        .collect();

    let layouts = deck
        .layouts
        .iter()
        .map(|lo| StyledLayout {
            name: lo.name.clone(),
            root: style_root(&lo.root, deck.size, &root_default, cx),
        })
        .collect();

    if animation_budget.exhausted() {
        diagnostics.borrow_mut().push(Diagnostic {
            level: presentlib_ir::DiagnosticLevel::Error,
            slide: None,
            node_id: None,
            span: None,
            message: crate::animation::ANIMATION_LIMIT.into(),
        });
    }

    StyledDeck {
        title: deck.title.clone(),
        metadata: deck.metadata.clone(),
        sections: deck.sections.clone(),
        font_faces,
        template_pkg: deck.template_pkg.clone(),
        theme,
        width_pt: deck.size.width_pt,
        height_pt: deck.size.height_pt,
        layouts,
        slides,
        diagnostics: diagnostics.into_inner(),
    }
}

fn collect_deck_root_inputs(
    deck: &Deck,
) -> (HashMap<String, String>, Vec<FontFaceRule>, Vec<Diagnostic>) {
    let mut vars = HashMap::new();
    let mut important = HashMap::new();
    let mut font_faces = Vec::new();
    let mut diagnostics = deck.diagnostics.clone();
    for sheet in &deck.stylesheets {
        if sheet.root_rules.is_empty() {
            vars.extend(sheet.root_vars.clone());
        }
        for rule in &sheet.root_rules {
            if sheet
                .sources
                .get(rule.order)
                .is_some_and(|src| !src.applies(deck.size.width_pt, deck.size.height_pt))
            {
                continue;
            }
            for decl in &rule.declarations {
                let target = if decl.important {
                    &mut important
                } else {
                    &mut vars
                };
                target.insert(decl.name.clone(), decl.value.clone());
            }
        }
        font_faces.extend(sheet.font_faces.iter().cloned());
        diagnostics.extend(sheet.diagnostics.iter().cloned());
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
    styled.style.width = Length::Pt(size.width_pt);
    styled.style.height = Length::Pt(size.height_pt);
    styled
}

fn style_slide(
    s: &presentlib_ir::Slide,
    deck: &Deck,
    theme: &Theme,
    root_default: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledSlide {
    let mut root = style_root(&s.root, deck.size, root_default, cx);
    // Slide root defaults to theme background unless a corporate template supplies the master chrome.
    if root.style.background.is_none() && deck.template_pkg.is_none() {
        root.style.background = Some(Background::Solid(theme.background));
    }
    if let Some(tpl) = &deck.template_pkg {
        apply_template_placeholders(&mut root, s.layout.as_deref(), tpl);
    }
    StyledSlide {
        name: s.name.clone(),
        notes: s.notes.clone(),
        rich_notes: s.rich_notes.clone(),
        transition: s.transition,
        advance: s.advance,
        layout: s.layout.clone(),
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
