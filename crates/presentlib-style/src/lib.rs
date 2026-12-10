//! CSS cascade, selector matching, `:root` variable expansion, and computed style resolution.

mod cascade;
mod declarations;
mod selectors;
mod smartart;
mod values;

use std::collections::HashMap;
use std::sync::Arc;

use presentlib_ir::{
    Align, Color, Deck, DeckMetadata, FontFaceRule, Gradient, HAlign, ImageFit, Justify, Length,
    Node, NoteBlock, Shadow, SlideSection, Spacing, TemplatePackage, Theme, Transition, VAlign,
    Weight,
};
use serde::{Deserialize, Serialize};

use cascade::{SiblingPos, StyleCtx, style_node};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackgroundImage {
    pub src: String,
    pub fit: ImageFit,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BorderSide {
    pub width: f32,
    pub style: BorderStyle,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BorderSides {
    pub top: Option<BorderSide>,
    pub right: Option<BorderSide>,
    pub bottom: Option<BorderSide>,
    pub left: Option<BorderSide>,
}

impl BorderSides {
    pub fn has_any(&self) -> bool {
        self.top.is_some() || self.right.is_some() || self.bottom.is_some() || self.left.is_some()
    }

    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.top == self.bottom && self.top == self.left
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTransform {
    #[default]
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

impl TextTransform {
    pub fn apply(self, s: &str) -> String {
        match self {
            Self::None => s.to_string(),
            Self::Uppercase => s.to_uppercase(),
            Self::Lowercase => s.to_lowercase(),
            Self::Capitalize => {
                let mut out = String::with_capacity(s.len());
                let mut prev_ws = true;
                for ch in s.chars() {
                    if ch.is_whitespace() {
                        prev_ws = true;
                        out.push(ch);
                    } else if prev_ws {
                        for uc in ch.to_uppercase() {
                            out.push(uc);
                        }
                        prev_ws = false;
                    } else {
                        out.push(ch);
                    }
                }
                out
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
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
    #[serde(default)]
    pub grid_template_columns: Option<Vec<f32>>,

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
    #[serde(default)]
    pub background_image: Option<BackgroundImage>,
    pub border_width: f32,
    pub border_color: Option<Color>,
    #[serde(default)]
    pub border_style: BorderStyle,
    #[serde(default)]
    pub border_sides: BorderSides,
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
    #[serde(default)]
    pub letter_spacing: f32,
    #[serde(default)]
    pub text_transform: TextTransform,
    #[serde(default)]
    pub text_decoration: TextDecoration,
}

impl ComputedStyle {
    pub fn resolved_borders(&self) -> BorderSides {
        let base = if self.border_width > 0.0
            && let Some(color) = self.border_color
        {
            Some(BorderSide {
                width: self.border_width,
                style: self.border_style,
                color,
            })
        } else {
            None
        };
        let resolve_side = |ovr: Option<BorderSide>| ovr.or(base).filter(|s| s.width > 0.0);
        BorderSides {
            top: resolve_side(self.border_sides.top),
            right: resolve_side(self.border_sides.right),
            bottom: resolve_side(self.border_sides.bottom),
            left: resolve_side(self.border_sides.left),
        }
    }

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
            grid_template_columns: None,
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
            background_image: None,
            border_width: 0.0,
            border_color: None,
            border_style: BorderStyle::Solid,
            border_sides: BorderSides::default(),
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
            letter_spacing: 0.0,
            text_transform: TextTransform::None,
            text_decoration: TextDecoration::None,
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
            grid_template_columns: None,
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
            background_image: None,
            border_width: 0.0,
            border_color: None,
            border_style: BorderStyle::Solid,
            border_sides: BorderSides::default(),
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
            letter_spacing: parent.letter_spacing,
            text_transform: parent.text_transform,
            text_decoration: parent.text_decoration,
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
            rich_notes: None,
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
                rich_notes: None,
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

    #[test]
    #[expect(clippy::too_many_lines, reason = "long end-to-end test fixture")]
    fn resolves_v02_css_borders_margins_grid_and_typography() {
        let html = r#"
        <deck>
          <style>
            .card {
              margin-top: 8pt;
              margin-left: 12pt;
              border: 1pt dashed #333333;
              border-left: 4pt solid #0F62FE;
              letter-spacing: 1.5pt;
              text-transform: uppercase;
              text-decoration: underline;
            }
            .grid {
              display: grid;
              grid-template-columns: repeat(3, 1fr);
            }
            .wide {
              grid-column: span 2;
            }
          </style>
          <slide>
            <box class="card"><p>hello world</p></box>
            <div class="grid"><box class="wide"><p>A</p></box><box><p>B</p></box></div>
          </slide>
        </deck>
        "#;
        let _ = html;
        let mut sheet = Stylesheet::default();
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec!["card".into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![
                Declaration {
                    name: "margin-top".into(),
                    value: "8pt".into(),
                    important: false,
                },
                Declaration {
                    name: "margin-left".into(),
                    value: "12pt".into(),
                    important: false,
                },
                Declaration {
                    name: "border".into(),
                    value: "1pt dashed #333333".into(),
                    important: false,
                },
                Declaration {
                    name: "border-left".into(),
                    value: "4pt solid #0F62FE".into(),
                    important: false,
                },
                Declaration {
                    name: "letter-spacing".into(),
                    value: "1.5pt".into(),
                    important: false,
                },
                Declaration {
                    name: "text-transform".into(),
                    value: "uppercase".into(),
                    important: false,
                },
                Declaration {
                    name: "text-decoration".into(),
                    value: "underline".into(),
                    important: false,
                },
            ],
            order: 0,
        });
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec!["grid".into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![
                Declaration {
                    name: "display".into(),
                    value: "grid".into(),
                    important: false,
                },
                Declaration {
                    name: "grid-template-columns".into(),
                    value: "repeat(3, 1fr)".into(),
                    important: false,
                },
            ],
            order: 1,
        });
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec!["wide".into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![Declaration {
                name: "grid-column".into(),
                value: "span 2".into(),
                important: false,
            }],
            order: 2,
        });

        let mut card = Node::new(
            "box",
            NodeKind::Box {
                children: vec![Node::new(
                    "p",
                    NodeKind::Text {
                        paragraphs: vec![vec![presentlib_ir::RichSpan::plain("hi")]],
                        text_style: None,
                        wrap: true,
                        autofit: false,
                    },
                )],
            },
        );
        card.classes.push("card".into());
        let mut wide = Node::new("box", NodeKind::Box { children: vec![] });
        wide.classes.push("wide".into());
        let mut grid = Node::new(
            "div",
            NodeKind::Box {
                children: vec![wide],
            },
        );
        grid.classes.push("grid".into());

        let deck = Deck {
            stylesheets: vec![sheet],
            slides: vec![Slide {
                name: None,
                notes: None,
                rich_notes: None,
                transition: None,
                layout: None,
                root: Node::new(
                    "slide",
                    NodeKind::Column {
                        children: vec![card, grid],
                    },
                ),
            }],
            ..Default::default()
        };

        let styled = style_deck(&deck);
        let card_s = &styled.slides[0].root.children[0].style;
        assert_eq!(card_s.margin.top, 8.0);
        assert_eq!(card_s.margin.left, 12.0);
        assert_eq!(card_s.border_style, BorderStyle::Dashed);
        let borders = card_s.resolved_borders();
        assert!(!borders.is_uniform());
        assert_eq!(borders.left.unwrap().width, 4.0);
        assert_eq!(borders.top.unwrap().style, BorderStyle::Dashed);
        assert_eq!(card_s.letter_spacing, 1.5);
        assert_eq!(card_s.text_transform, TextTransform::Uppercase);
        assert_eq!(card_s.text_decoration, TextDecoration::Underline);
        assert_eq!(
            styled.slides[0].root.children[0].children[0]
                .style
                .text_transform,
            TextTransform::Uppercase
        );

        let grid_s = &styled.slides[0].root.children[1].style;
        assert_eq!(grid_s.display, Display::Grid);
        assert_eq!(
            grid_s.grid_template_columns.as_deref(),
            Some(&[1.0, 1.0, 1.0][..])
        );
        assert_eq!(
            styled.slides[0].root.children[1].children[0]
                .style
                .grid_span,
            2
        );
    }
}
