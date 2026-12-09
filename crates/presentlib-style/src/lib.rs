//! CSS cascade, selector matching, `:root` variable expansion, and computed style resolution.

mod cascade;
mod declarations;
mod selectors;
mod smartart;
mod values;

use std::collections::HashMap;

use presentlib_ir::{
    Align, Color, Deck, Gradient, HAlign, Justify, Length, Node, Shadow, Spacing, Theme,
    Transition, VAlign, Weight,
};
use serde::{Deserialize, Serialize};

use cascade::{SiblingPos, StyleCtx, style_node};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Solid(Color),
    Gradient(Gradient),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Display {
    Flex,
    Grid,
    Stack,
    Block,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComputedStyle {
    // Layout
    pub display: Display,
    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub align_items: Align,
    pub justify_content: Justify,
    pub align_self: Option<Align>,
    pub row_gap: f32,
    pub column_gap: f32,
    pub grid_span: usize,

    // Box model
    pub width: Length,
    pub height: Length,
    pub min_width: Option<Length>,
    pub max_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    pub padding: Spacing,
    pub margin: Spacing,
    pub position: Position,
    pub top: Option<Length>,
    pub right: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub z_index: i32,

    // Visual
    pub background: Option<Background>,
    pub border_width: f32,
    pub border_color: Option<Color>,
    pub border_radius: f32,
    pub box_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
    /// Optional CSS-triggered SmartArt conversion (e.g. `smartart: chevron;`).
    pub smartart: Option<String>,
    /// Optional CSS SmartArt QuickStyle (e.g. `smartart-style: gradient;`).
    pub smartart_style: Option<String>,
    /// Optional CSS SmartArt ColorScheme (e.g. `smartart-colors: monochrome;`).
    pub smartart_colors: Option<String>,

    // Typography (inherited)
    pub color: Color,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: Weight,
    pub italic: bool,
    pub line_height: f32,
    pub text_align: HAlign,
    pub vertical_align: VAlign,
}

impl ComputedStyle {
    pub fn root_default(theme: &Theme) -> Self {
        let body = theme.text_styles.get("body");
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            align_items: Align::Stretch,
            justify_content: Justify::Start,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_span: 1,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            background: None,
            border_width: 0.0,
            border_color: None,
            border_radius: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            smartart: None,
            smartart_style: None,
            smartart_colors: None,
            color: body.map(|b| b.color).unwrap_or(Color::BLACK),
            font_family: body
                .map(|b| b.font_family.clone())
                .unwrap_or_else(|| theme.body_font.clone()),
            font_size: body.map(|b| b.font_size).unwrap_or(14.0),
            font_weight: body.map(|b| b.weight).unwrap_or(Weight::Regular),
            italic: false,
            line_height: body.map(|b| b.line_height).unwrap_or(1.35),
            text_align: HAlign::Left,
            vertical_align: VAlign::Top,
        }
    }

    pub(crate) fn inherit_from(parent: &Self) -> Self {
        Self {
            display: Display::Block,
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            align_items: Align::Stretch,
            justify_content: Justify::Start,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_span: 1,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            background: None,
            border_width: 0.0,
            border_color: None,
            border_radius: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            smartart: None,
            smartart_style: None,
            smartart_colors: None,
            // Inherited typography
            color: parent.color,
            font_family: parent.font_family.clone(),
            font_size: parent.font_size,
            font_weight: parent.font_weight,
            italic: parent.italic,
            line_height: parent.line_height,
            text_align: parent.text_align,
            vertical_align: parent.vertical_align,
        }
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
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledSlide {
    pub name: Option<String>,
    pub notes: Option<String>,
    pub transition: Option<Transition>,
    #[serde(default)]
    pub layout: Option<String>,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledDeck {
    pub title: Option<String>,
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
    let mut vars: HashMap<String, String> = HashMap::new();
    for sheet in &deck.stylesheets {
        for (k, v) in &sheet.root_vars {
            vars.insert(k.clone(), v.clone());
        }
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
            // Slide root defaults to theme background & full slide dimensions
            if root.style.background.is_none() {
                root.style.background = Some(Background::Solid(theme.background));
            }
            StyledSlide {
                name: s.name.clone(),
                notes: s.notes.clone(),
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
        theme,
        width_pt: deck.size.width_pt,
        height_pt: deck.size.height_pt,
        layouts,
        slides,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{
        ComplexSelector, CompoundSelector, Declaration, NodeKind, Slide, StyleRule, Stylesheet,
    };

    #[test]
    fn resolves_vars_and_specificity() {
        let mut sheet = Stylesheet::default();
        sheet.root_vars.insert("--brand".into(), "#0F62FE".into());
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    tag: Some("h1".into()),
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![Declaration {
                name: "color".into(),
                value: "#000000".into(),
                important: false,
            }],
            order: 0,
        });
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec!["hero".into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![Declaration {
                name: "color".into(),
                value: "var(--brand)".into(),
                important: false,
            }],
            order: 1,
        });

        let mut h1 = Node::new(
            "h1",
            NodeKind::Text {
                paragraphs: vec![],
                text_style: Some("h1".into()),
                wrap: true,
                autofit: false,
            },
        );
        h1.classes.push("hero".into());

        let slide = Slide {
            name: None,
            notes: None,
            transition: None,
            layout: None,
            root: Node::new("slide", NodeKind::Column { children: vec![h1] }),
        };
        let deck = Deck {
            stylesheets: vec![sheet],
            slides: vec![slide],
            ..Default::default()
        };

        let styled = style_deck(&deck);
        let title_style = &styled.slides[0].root.children[0].style;
        assert_eq!(title_style.color, Color::rgb(15, 98, 254));
    }

    #[test]
    fn root_css_vars_override_theme_fonts_and_palette() {
        let mut sheet = Stylesheet::default();
        sheet
            .root_vars
            .insert("--font-heading".into(), "\"IBM Plex Sans\"".into());
        sheet
            .root_vars
            .insert("--font-body".into(), "\"Inter\"".into());
        sheet
            .root_vars
            .insert("--color-primary".into(), "#FF5500".into());
        sheet
            .root_vars
            .insert("--color-brand-mint".into(), "#00CC88".into());

        let deck = Deck {
            stylesheets: vec![sheet],
            slides: vec![Slide {
                name: None,
                notes: None,
                transition: None,
                layout: None,
                root: Node::new("slide", NodeKind::Column { children: vec![] }),
            }],
            ..Default::default()
        };

        let styled = style_deck(&deck);
        assert_eq!(styled.theme.heading_font, "IBM Plex Sans");
        assert_eq!(styled.theme.body_font, "Inter");
        assert_eq!(
            styled.theme.resolve_color("primary"),
            Some(Color::rgb(255, 85, 0))
        );
        assert_eq!(
            styled.theme.resolve_color("var(--brand-mint)"),
            Some(Color::rgb(0, 204, 136))
        );
    }
}
