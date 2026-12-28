//! CSS cascade, selector matching, `:root` variable expansion, and computed style resolution.

mod animation;
mod binding;
mod cascade;
mod computed;
mod counters;
mod css_math;
mod deck;
mod declarations;
mod layout_math;
mod native_text;
mod selectors;
mod smartart;
mod values;

pub use computed::*;
pub use deck::*;
pub use layout_math::{LayoutLengthExpression, LayoutMath, LayoutMathProperty};

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{
        Color, ComplexSelector, CompoundSelector, Deck, Declaration, Node, NodeKind, Slide,
        StyleRule, Stylesheet,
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
            advance: Default::default(),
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
                advance: Default::default(),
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

    fn decl(name: &str, value: &str) -> Declaration {
        Declaration {
            name: name.into(),
            value: value.into(),
            important: false,
        }
    }

    fn class_rule(class: &str, declarations: Vec<Declaration>, order: usize) -> StyleRule {
        StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec![class.into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations,
            order,
        }
    }

    fn v02_stylesheet() -> Stylesheet {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "card",
            vec![
                decl("margin-top", "8pt"),
                decl("margin-left", "12pt"),
                decl("border", "1pt dashed #333333"),
                decl("border-left", "4pt solid #0F62FE"),
                decl("letter-spacing", "1.5pt"),
                decl("text-transform", "uppercase"),
                decl("text-decoration", "underline"),
            ],
            0,
        ));
        sheet.rules.push(class_rule(
            "grid",
            vec![
                decl("display", "grid"),
                decl("grid-template-columns", "repeat(3, 1fr)"),
            ],
            1,
        ));
        sheet
            .rules
            .push(class_rule("wide", vec![decl("grid-column", "span 2")], 2));
        sheet
    }

    fn v02_deck() -> Deck {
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

        Deck {
            stylesheets: vec![v02_stylesheet()],
            slides: vec![Slide {
                name: None,
                notes: None,
                rich_notes: None,
                transition: None,
                advance: Default::default(),
                layout: None,
                root: Node::new(
                    "slide",
                    NodeKind::Column {
                        children: vec![card, grid],
                    },
                ),
            }],
            ..Default::default()
        }
    }

    #[test]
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
        let deck = v02_deck();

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
            Some(&[GridTrack::Fr(1.0); 3][..])
        );
        assert_eq!(
            styled.slides[0].root.children[1].children[0]
                .style
                .grid_span,
            2
        );
    }
}
