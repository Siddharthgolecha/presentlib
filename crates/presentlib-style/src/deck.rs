//! Deck-level styling: the styled tree types and the `style_deck` entry point.

use std::collections::HashMap;
use std::sync::Arc;

use presentlib_ir::{
    Deck, DeckMetadata, FontFaceRule, Length, Node, NoteBlock, SlideSection, TemplatePackage,
    Theme, Transition,
};
use serde::{Deserialize, Serialize};

use crate::cascade::{SiblingPos, StyleCtx, style_node};
use crate::computed::{Background, ComputedStyle, Position};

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
}

/// Resolve CSS stylesheets, theme tokens, inline styles, and HTML attributes across an entire deck.
pub fn style_deck(deck: &Deck) -> StyledDeck {
    let mut theme = Theme::by_name(&deck.theme);
    if !deck.theme_explicit
        && let Some(tpl) = &deck.template_pkg
    {
        tpl.apply_to_theme(&mut theme);
    }
    let mut vars: HashMap<String, String> = HashMap::new();
    let mut font_faces: Vec<FontFaceRule> = Vec::new();
    for sheet in &deck.stylesheets {
        for (k, v) in &sheet.root_vars {
            vars.insert(k.clone(), v.clone());
        }
        font_faces.extend(sheet.font_faces.iter().cloned());
    }
    // Let CSS `:root` variables override theme fonts & palette colors everywhere
    theme.apply_css_vars(&vars);

    let root_default = ComputedStyle::root_default(&theme);
    let cx = StyleCtx {
        stylesheets: &deck.stylesheets,
        vars: &vars,
        theme: &theme,
    };
    let only_child = SiblingPos { index: 0, count: 1 };
    let style_root = |root: &Node| {
        let mut styled = style_node(root, &[], only_child, &root_default, cx);
        styled.style.width = Length::Pt(deck.size.width_pt);
        styled.style.height = Length::Pt(deck.size.height_pt);
        styled
    };

    let slides = deck
        .slides
        .iter()
        .map(|s| {
            let mut root = style_root(&s.root);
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
                layout: s.layout.clone(),
                root,
            }
        })
        .collect();

    let layouts = deck
        .layouts
        .iter()
        .map(|lo| StyledLayout {
            name: lo.name.clone(),
            root: style_root(&lo.root),
        })
        .collect();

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
    }
}

fn apply_template_placeholders(
    node: &mut StyledNode,
    layout_name: Option<&str>,
    tpl: &TemplatePackage,
) {
    if let Some(spec) = node.node.placeholder.as_deref()
        && let Some(ph) = tpl.find_placeholder(layout_name, spec)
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
            node.style.height = Length::Pt(ph.height_pt);
        }
    }
    for child in &mut node.children {
        apply_template_placeholders(child, layout_name, tpl);
    }
}
