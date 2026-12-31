//! CSS cascade, selector matching, `:root` variable expansion, and computed style resolution.

mod animation;
mod binding;
mod cascade;
mod computed;
mod counters;
mod css_math;
mod deck;
mod declarations;
mod layers;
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
        Color, ComplexSelector, CompoundSelector, ContainerQuery, ContainerSizeTest, Deck,
        Declaration, Length, Node, NodeKind, Slide, StyleRule, StyleRuleSource, Stylesheet,
        SupportsCondition,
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
            layer: None,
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
            layer: None,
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
            hidden: false,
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
    fn text_indent_resolves_signed_lengths_and_inherits_through_the_cascade() {
        let mut sheet = Stylesheet::default();
        sheet
            .rules
            .push(class_rule("outer", vec![decl("text-indent", "2em")], 0));
        sheet
            .rules
            .push(class_rule("negative", vec![decl("text-indent", "-8px")], 1));
        sheet.rules.push(class_rule(
            "initial",
            vec![decl("text-indent", "initial")],
            2,
        ));

        let text = |class: &str| {
            let mut node = Node::new(
                "p",
                NodeKind::Text {
                    paragraphs: vec![vec![presentlib_ir::RichSpan::plain("sample")]],
                    text_style: None,
                    wrap: true,
                    autofit: false,
                },
            );
            node.classes.push(class.into());
            node
        };
        let mut parent = Node::new(
            "box",
            NodeKind::Column {
                children: vec![text("inherited"), text("negative"), text("initial")],
            },
        );
        parent.classes.push("outer".into());

        let styled = style_deck(&deck_with_sheet(sheet, parent));
        let children = &styled.slides[0].root.children[0].children;
        assert_eq!(children[0].style.text_indent, Some(Length::Pt(28.0)));
        assert_eq!(children[1].style.text_indent, Some(Length::Pt(-6.0)));
        assert_eq!(children[2].style.text_indent, Some(Length::Pt(0.0)));
    }

    #[test]
    fn layer_order_precedes_specificity_and_reverses_for_important_rules() {
        let style_color = |important| {
            let mut sheet = Stylesheet {
                layer_order: vec!["base".into(), "theme".into()],
                ..Default::default()
            };
            let mut base = class_rule("hero", vec![decl("color", "#FF0000")], 0);
            base.layer = Some("base".into());
            base.selectors[0].head.id = Some("hero".into());
            base.declarations[0].important = important;
            let mut theme = class_rule("hero", vec![decl("color", "#00AA00")], 1);
            theme.layer = Some("theme".into());
            theme.declarations[0].important = important;
            sheet.rules = vec![base, theme];
            if !important {
                sheet
                    .rules
                    .push(class_rule("hero", vec![decl("color", "#0000FF")], 2));
            } else {
                let mut unlayered = class_rule("hero", vec![decl("color", "#0000FF")], 2);
                unlayered.declarations[0].important = true;
                sheet.rules.push(unlayered);
            }
            let mut node = Node::new(
                "p",
                NodeKind::Text {
                    paragraphs: Vec::new(),
                    text_style: None,
                    wrap: true,
                    autofit: false,
                },
            );
            node.id = Some("hero".into());
            node.classes.push("hero".into());
            let deck = Deck {
                stylesheets: vec![sheet],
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
                            children: vec![node],
                        },
                    ),
                }],
                ..Default::default()
            };
            style_deck(&deck).slides[0].root.children[0].style.color
        };

        assert_eq!(style_color(false), Color::rgb(0, 0, 255));
        assert_eq!(style_color(true), Color::rgb(255, 0, 0));
    }

    #[test]
    fn named_query_finds_matching_ancestor_and_unnamed_query_uses_nearest_container() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "outer",
            vec![
                decl("width", "500pt"),
                decl("container-type", "inline-size"),
                decl("container-name", "shell"),
            ],
            0,
        ));
        sheet.rules.push(class_rule(
            "inner",
            vec![
                decl("width", "200pt"),
                decl("container-type", "inline-size"),
                decl("container-name", "card"),
            ],
            1,
        ));
        sheet
            .rules
            .push(class_rule("label", vec![decl("color", "#FF0000")], 2));
        sheet.sources.resize_with(3, StyleRuleSource::default);
        sheet.sources[2].container_queries.push(ContainerQuery {
            name: Some("shell".into()),
            tests: vec![ContainerSizeTest::MinWidth(450.0)],
        });
        let mut unnamed = class_rule("label", vec![decl("color", "#0000FF")], 3);
        unnamed.order = 3;
        sheet.rules.push(unnamed);
        sheet.sources.push(StyleRuleSource {
            container_queries: vec![ContainerQuery {
                name: None,
                tests: vec![ContainerSizeTest::MinWidth(400.0)],
            }],
            ..Default::default()
        });

        let label = class_node("p", "label");
        let inner = node_with_class("div", "inner", vec![label]);
        let outer = node_with_class("div", "outer", vec![inner]);
        let styled = style_deck(&deck_with_sheet(sheet, outer));
        let label_style = &styled.slides[0].root.children[0].children[0].children[0].style;
        assert_eq!(label_style.color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn percentage_width_does_not_answer_fixed_size_container_query() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "fluid",
            vec![
                decl("width", "50%"),
                decl("container-type", "inline-size"),
                decl("container-name", "card"),
            ],
            0,
        ));
        sheet
            .rules
            .push(class_rule("label", vec![decl("color", "#FF0000")], 1));
        sheet.sources.resize_with(2, StyleRuleSource::default);
        sheet.sources[1].container_queries.push(ContainerQuery {
            name: Some("card".into()),
            tests: vec![ContainerSizeTest::MinWidth(1.0)],
        });

        let fluid = node_with_class("div", "fluid", vec![class_node("p", "label")]);
        let styled = style_deck(&deck_with_sheet(sheet, fluid));
        assert_ne!(
            styled.slides[0].root.children[0].children[0].style.color,
            Color::rgb(255, 0, 0)
        );
    }

    #[test]
    fn unresolved_winning_variables_apply_unset_and_keep_fallbacks() {
        let mut sheet = Stylesheet::default();
        sheet
            .root_vars
            .insert("--cycle-a".into(), "var(--cycle-b)".into());
        sheet
            .root_vars
            .insert("--cycle-b".into(), "var(--cycle-a)".into());
        sheet.rules.push(class_rule(
            "parent",
            vec![decl("color", "#FF0000"), decl("--tone", "#FF0000")],
            0,
        ));
        sheet.rules.push(class_rule(
            "invalid",
            vec![
                decl("color", "#0000FF"),
                decl("color", "var(--missing)"),
                decl("background", "#00FF00"),
                decl("background", "var(--missing)"),
                decl("width", "88pt"),
                decl("width", "var(--cycle-a)"),
            ],
            1,
        ));
        sheet.rules.push(class_rule(
            "fallback",
            vec![
                decl("color", "var(--cycle-a, #00AA00)"),
                decl("background", "var(--missing, #0000FF)"),
            ],
            2,
        ));
        sheet.rules.push(class_rule(
            "invalid-fallback",
            vec![
                decl("color", "#0000FF"),
                decl("color", "var(--missing, not-a-color)"),
            ],
            3,
        ));
        sheet.rules.push(class_rule(
            "invalid-custom",
            vec![
                decl("--tone", "var(--absent)"),
                decl("color", "var(--tone, #0000FF)"),
            ],
            4,
        ));

        let parent = node_with_class(
            "div",
            "parent",
            vec![
                class_node("p", "invalid"),
                class_node("p", "invalid-fallback"),
                class_node("p", "invalid-custom"),
            ],
        );
        let root = node_with_class("div", "root", vec![parent, class_node("p", "fallback")]);
        let styled = style_deck(&deck_with_sheet(sheet, root));
        let invalid = &styled.slides[0].root.children[0].children[0].children[0].style;
        assert_eq!(invalid.color, Color::rgb(255, 0, 0));
        assert_eq!(invalid.background, None);
        assert_eq!(invalid.width, Length::Auto);
        let invalid_fallback = &styled.slides[0].root.children[0].children[0].children[1].style;
        assert_eq!(invalid_fallback.color, Color::rgb(255, 0, 0));
        let invalid_custom = &styled.slides[0].root.children[0].children[0].children[2].style;
        assert_eq!(invalid_custom.color, Color::rgb(255, 0, 0));

        let fallback = &styled.slides[0].root.children[0].children[1].style;
        assert_eq!(fallback.color, Color::rgb(0, 170, 0));
        assert_eq!(
            fallback.background,
            Some(Background::Solid(Color::rgb(0, 0, 255)))
        );
    }

    #[test]
    fn unresolved_box_values_reset_at_their_cascade_position() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "longhand",
            vec![decl("margin", "8pt"), decl("margin-left", "var(--missing)")],
            0,
        ));
        sheet.rules.push(class_rule(
            "shorthand",
            vec![decl("margin-left", "9pt"), decl("margin", "var(--missing)")],
            1,
        ));
        let root = node_with_class(
            "div",
            "root",
            vec![
                class_node("box", "longhand"),
                class_node("box", "shorthand"),
            ],
        );
        let styled = style_deck(&deck_with_sheet(sheet, root));
        let longhand = &styled.slides[0].root.children[0].children[0].style.margin;
        assert_eq!(
            [longhand.top, longhand.right, longhand.bottom, longhand.left],
            [8.0, 8.0, 8.0, 0.0]
        );
        let shorthand = &styled.slides[0].root.children[0].children[1].style.margin;
        assert_eq!(
            [
                shorthand.top,
                shorthand.right,
                shorthand.bottom,
                shorthand.left
            ],
            [0.0; 4]
        );
    }

    #[test]
    fn unresolved_grid_area_resets_a_prior_grid_column_span() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "grid-reset",
            vec![
                decl("grid-column", "span 3"),
                decl("grid-area", "var(--missing)"),
            ],
            0,
        ));
        let root = node_with_class("div", "root", vec![class_node("box", "grid-reset")]);
        let styled = style_deck(&deck_with_sheet(sheet, root));
        let style = &styled.slides[0].root.children[0].children[0].style;
        assert_eq!(style.grid_span, 1);
        assert_eq!(style.grid_column, None);
        assert_eq!(style.grid_area, None);
        assert_eq!(style.grid_row, None);
    }

    #[test]
    fn logical_spacing_maps_after_direction_and_respects_physical_order() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "rtl",
            vec![
                decl("margin-inline-start", "7pt"),
                decl("margin-left", "3pt"),
                decl("padding-inline-end", "6pt"),
                decl("direction", "rtl"),
            ],
            0,
        ));
        sheet.rules.push(class_rule(
            "mixed",
            vec![
                decl("margin-inline", "2pt 5pt"),
                decl("margin-block", "4pt 9pt"),
                decl("padding-inline", "1pt 3pt"),
                decl("padding-block-start", "8pt"),
                decl("margin-left", "12pt"),
            ],
            1,
        ));
        let root = node_with_class(
            "div",
            "root",
            vec![class_node("box", "rtl"), class_node("box", "mixed")],
        );
        let styled = style_deck(&deck_with_sheet(sheet, root));

        let rtl = &styled.slides[0].root.children[0].children[0].style;
        assert_eq!(rtl.dir, presentlib_ir::TextDir::Rtl);
        assert_eq!(rtl.margin.left, 3.0);
        assert_eq!(rtl.margin.right, 7.0);
        assert_eq!(rtl.padding.left, 6.0);

        let mixed = &styled.slides[0].root.children[0].children[1].style;
        assert_eq!(mixed.margin.left, 12.0);
        assert_eq!(mixed.margin.right, 5.0);
        assert_eq!(mixed.margin.top, 4.0);
        assert_eq!(mixed.margin.bottom, 9.0);
        assert_eq!(mixed.padding.left, 1.0);
        assert_eq!(mixed.padding.right, 3.0);
        assert_eq!(mixed.padding.top, 8.0);
    }

    fn class_node(tag: &str, class: &str) -> Node {
        node_with_class(tag, class, Vec::new())
    }

    fn node_with_class(tag: &str, class: &str, children: Vec<Node>) -> Node {
        let mut node = Node::new(tag, NodeKind::Column { children });
        node.classes.push(class.into());
        node
    }

    fn deck_with_sheet(sheet: Stylesheet, root: Node) -> Deck {
        Deck {
            stylesheets: vec![sheet],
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
                        children: vec![root],
                    },
                ),
            }],
            ..Default::default()
        }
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
                hidden: false,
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

    fn important(name: &str, value: &str) -> Declaration {
        Declaration {
            important: true,
            ..decl(name, value)
        }
    }

    #[test]
    fn supports_queries_use_declaration_capabilities() {
        let supported = SupportsCondition::And(vec![
            SupportsCondition::Declaration {
                property: "display".into(),
                value: "grid".into(),
            },
            SupportsCondition::Not(Box::new(SupportsCondition::Declaration {
                property: "display".into(),
                value: "masonry".into(),
            })),
            SupportsCondition::Or(vec![
                SupportsCondition::Declaration {
                    property: "display".into(),
                    value: "masonry".into(),
                },
                SupportsCondition::Declaration {
                    property: "display".into(),
                    value: "block".into(),
                },
            ]),
        ]);
        assert!(cascade::supports_condition(
            &supported,
            &presentlib_ir::Theme::default_theme()
        ));

        let mut sheet = Stylesheet::default();
        sheet
            .rules
            .push(class_rule("target", vec![decl("color", "#00AA00")], 0));
        sheet
            .rules
            .push(class_rule("target", vec![decl("color", "#FF0000")], 1));
        sheet.sources.resize_with(2, StyleRuleSource::default);
        sheet.sources[0].supports.push(supported);
        sheet.sources[1].supports.push(SupportsCondition::Or(vec![
            SupportsCondition::Declaration {
                property: "display".into(),
                value: "masonry".into(),
            },
            SupportsCondition::Declaration {
                property: "unknown-property".into(),
                value: "anything".into(),
            },
        ]));
        let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
        assert_eq!(
            styled.slides[0].root.children[0].style.color,
            Color::rgb(0, 170, 0)
        );
    }

    #[test]
    fn supports_rejects_invalid_box_sizing_value() {
        let condition = SupportsCondition::Declaration {
            property: "box-sizing".into(),
            value: "bogus".into(),
        };
        assert!(!cascade::supports_condition(
            &condition,
            &presentlib_ir::Theme::default_theme()
        ));
        for (property, value) in [
            ("z-index", "bogus"),
            ("margin", "1pt 2pt 3pt 4pt 5pt"),
            ("padding-top", "bogus"),
            ("text-indent", "auto"),
        ] {
            assert!(
                !cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: property.into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "unexpected support for {property}: {value}"
            );
        }
        for (property, value) in [
            ("flex-grow", "garbage"),
            ("flex-grow", "-1"),
            ("flex", "not-a-flex-value"),
            ("grid-auto-flow", "masonry"),
            ("grid-template-areas", "not-a-template"),
        ] {
            assert!(
                !cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: property.into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "unexpected support for {property}: {value}"
            );
        }
        for (property, value) in [
            ("display", "revert-layer"),
            ("flex-grow", "revert-layer"),
            ("background-color", "revert-layer"),
            ("unknown-property", "revert-layer"),
        ] {
            assert_eq!(
                cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: property.into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                property != "unknown-property",
                "unexpected revert-layer support for {property}"
            );
        }
        for (property, value) in [
            ("z-index", "12"),
            ("z-index", "auto"),
            ("margin", "1pt 2pt"),
            ("text-indent", "-8pt"),
            ("text-indent", "10%"),
            ("box-sizing", "border-box"),
        ] {
            assert!(
                cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: property.into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "failed support for {property}: {value}"
            );
        }
    }

    #[test]
    fn supports_css_wide_keywords_only_for_supported_properties() {
        assert!(!cascade::supports_condition(
            &SupportsCondition::Declaration {
                property: "display".into(),
                value: "revert".into(),
            },
            &presentlib_ir::Theme::default_theme()
        ));
        for value in ["inherit", "initial", "unset", "revert-layer"] {
            assert!(
                cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: "display".into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "expected supported CSS-wide value {value}"
            );
        }
        for value in ["inherit", "initial", "unset", "revert", "revert-layer"] {
            assert!(
                !cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: "unknown-property".into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "unsupported property accepted CSS-wide value {value}"
            );
        }
        for value in ["inherit", "initial", "unset", "revert-layer"] {
            assert!(
                cascade::supports_condition(
                    &SupportsCondition::Declaration {
                        property: "--tone".into(),
                        value: value.into(),
                    },
                    &presentlib_ir::Theme::default_theme()
                ),
                "unsupported custom-property behavior for {value}"
            );
        }
        assert!(!cascade::supports_condition(
            &SupportsCondition::Declaration {
                property: "--tone".into(),
                value: "revert".into(),
            },
            &presentlib_ir::Theme::default_theme()
        ));
    }

    #[test]
    fn invalid_flex_grow_is_rejected_without_mutating_the_style() {
        let theme = presentlib_ir::Theme::default_theme();
        let mut style = ComputedStyle::root_default(&theme);
        assert!(declarations::apply_declaration(
            "flex-grow",
            "2",
            &mut style,
            &theme
        ));
        let before = style.clone();
        assert!(!declarations::apply_declaration(
            "flex-grow",
            "not-a-number",
            &mut style,
            &theme
        ));
        assert_eq!(style.flex_grow, before.flex_grow);
        assert!(!declarations::apply_declaration(
            "background-color",
            "url(x.png)",
            &mut style,
            &theme
        ));
        assert_eq!(style.background, before.background);
    }

    #[test]
    fn revert_layer_shorthand_reverts_overlapping_longhands() {
        for important in [false, true] {
            let mut sheet = Stylesheet {
                layer_order: vec!["base".into(), "theme".into()],
                ..Default::default()
            };
            let mut base = class_rule("target", vec![decl("margin-top", "3pt")], 0);
            base.layer = Some("base".into());
            let mut same_layer = class_rule("target", vec![decl("margin-top", "9pt")], 1);
            same_layer.layer = Some("theme".into());
            let mut revert = class_rule("target", vec![decl("margin", "revert-layer")], 2);
            revert.layer = Some("theme".into());
            for rule in [&mut base, &mut same_layer, &mut revert] {
                rule.declarations[0].important = important;
            }
            sheet.rules.extend([base, same_layer, revert]);

            let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
            let margin_top = styled.slides[0].root.children[0].style.margin.top;
            assert_eq!(margin_top, 3.0, "important={important}");
        }
    }

    #[test]
    fn revert_layer_longhand_preserves_unrelated_same_layer_shorthand_components() {
        let mut sheet = Stylesheet {
            layer_order: vec!["base".into(), "theme".into()],
            ..Default::default()
        };
        let mut base = class_rule("target", vec![decl("margin-top", "3pt")], 0);
        base.layer = Some("base".into());
        let mut shorthand = class_rule("target", vec![decl("margin", "9pt 10pt 11pt 12pt")], 1);
        shorthand.layer = Some("theme".into());
        let mut revert = class_rule("target", vec![decl("margin-top", "revert-layer")], 2);
        revert.layer = Some("theme".into());
        sheet.rules.extend([base, shorthand, revert]);

        let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
        let margin = &styled.slides[0].root.children[0].style.margin;
        assert_eq!(margin.top, 3.0);
        assert_eq!(margin.right, 10.0);
        assert_eq!(margin.bottom, 11.0);
        assert_eq!(margin.left, 12.0);
    }

    #[test]
    fn cascade_resets_intrinsic_and_container_flags_and_uses_parent_for_inherit() {
        let mut sheet = Stylesheet::default();
        sheet.rules.push(class_rule(
            "parent",
            vec![decl("color", "#123456"), decl("width", "240pt")],
            0,
        ));
        sheet.rules.push(class_rule(
            "child",
            vec![
                decl("color", "unset"),
                decl("width", "inherit"),
                decl("max-width", "fit-content(10pt)"),
                decl("max-width", "initial"),
                decl("container-type", "size"),
                decl("container-type", "initial"),
            ],
            1,
        ));
        let parent = node_with_class("div", "parent", vec![class_node("p", "child")]);
        let styled = style_deck(&deck_with_sheet(sheet, parent));
        let style = &styled.slides[0].root.children[0].children[0].style;
        assert_eq!(style.color, Color::from_hex("#123456").unwrap());
        assert_eq!(style.width, Length::Pt(240.0));
        assert_eq!(style.max_width_intrinsic, None);
        assert!(!style.container_inline_size && !style.container_block_size);
    }

    #[test]
    fn layer_rollback_preserves_grid_end_and_lower_flex_content() {
        let mut sheet = Stylesheet {
            layer_order: vec!["base".into(), "theme".into()],
            ..Default::default()
        };
        let mut base = class_rule(
            "target",
            vec![decl("grid-column", "1 / 3"), decl("flex-basis", "content")],
            0,
        );
        base.layer = Some("base".into());
        let mut theme = class_rule(
            "target",
            vec![
                decl("grid-column", "2 / 4"),
                decl("grid-column-start", "revert-layer"),
                decl("flex", "2 0 50pt"),
                decl("flex-basis", "revert-layer"),
            ],
            1,
        );
        theme.layer = Some("theme".into());
        sheet.rules.extend([base, theme]);
        let styled = style_deck(&deck_with_sheet(sheet, class_node("div", "target")));
        let style = &styled.slides[0].root.children[0].style;
        assert_eq!(
            style.grid_column,
            Some([GridLine::Line(1), GridLine::Line(4)])
        );
        assert!(style.flex_basis_content);
        assert_eq!(style.flex_grow, 2.0);
    }

    #[test]
    fn layer_rollback_restores_only_selected_border_components() {
        let mut sheet = Stylesheet {
            layer_order: vec!["base".into(), "theme".into()],
            ..Default::default()
        };
        let mut base = class_rule("target", vec![decl("border", "3pt solid #cccccc")], 0);
        base.layer = Some("base".into());
        let mut theme = class_rule(
            "target",
            vec![
                decl("border-width", "9pt"),
                decl("border-top", "12pt dashed #770000"),
                decl("border-top-width", "revert-layer"),
            ],
            1,
        );
        theme.layer = Some("theme".into());
        sheet.rules.extend([base, theme]);
        let styled = style_deck(&deck_with_sheet(sheet, class_node("div", "target")));
        let sides = styled.slides[0].root.children[0].style.resolved_borders();
        let top = sides.top.unwrap();
        assert_eq!(top.width, 3.0);
        assert_eq!(top.style, BorderStyle::Dashed);
        assert_eq!(top.color, Color::from_hex("#770000").unwrap());
        assert_eq!(sides.right.unwrap().width, 9.0);
    }

    #[test]
    fn revert_layer_preserves_later_same_layer_declarations() {
        for important_value in [false, true] {
            let mut sheet = Stylesheet {
                layer_order: vec!["base".into(), "theme".into()],
                ..Default::default()
            };
            let mut base = class_rule("target", vec![decl("margin-top", "3pt")], 0);
            base.layer = Some("base".into());
            let mut theme = class_rule("target", vec![decl("margin", "revert-layer")], 1);
            theme.layer = Some("theme".into());
            let mut later = class_rule("target", vec![decl("margin-top", "9pt")], 2);
            later.layer = Some("theme".into());
            base.order = 0;
            theme.order = 1;
            later.order = 2;
            if important_value {
                base.declarations[0].important = true;
                theme.declarations[0].important = true;
                later.declarations[0].important = true;
            }
            sheet.rules.extend([base, theme, later]);
            let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
            assert_eq!(
                styled.slides[0].root.children[0].style.margin.top,
                if important_value { 3.0 } else { 9.0 }
            );
        }
    }

    #[test]
    fn inline_revert_layer_restores_stylesheet_value_across_shorthand_overlap() {
        let mut sheet = Stylesheet::default();
        sheet
            .rules
            .push(class_rule("target", vec![decl("margin-top", "3pt")], 0));
        let mut node = class_node("p", "target");
        node.inline_style = vec![decl("margin-top", "9pt"), decl("margin", "revert-layer")];
        let styled = style_deck(&deck_with_sheet(sheet, node));
        assert_eq!(styled.slides[0].root.children[0].style.margin.top, 3.0);

        let mut node = class_node("p", "target");
        node.inline_style = vec![
            important("margin-top", "9pt"),
            important("margin", "revert-layer"),
        ];
        let styled = style_deck(&deck_with_sheet(Stylesheet::default(), node));
        assert_eq!(styled.slides[0].root.children[0].style.margin.top, 0.0);
    }

    #[test]
    fn inline_revert_layer_longhand_preserves_unrelated_inline_shorthand_components() {
        let mut sheet = Stylesheet::default();
        sheet
            .rules
            .push(class_rule("target", vec![decl("margin-top", "3pt")], 0));
        let mut node = class_node("p", "target");
        node.inline_style = vec![
            decl("margin", "9pt 10pt 11pt 12pt"),
            decl("margin-top", "revert-layer"),
        ];

        let styled = style_deck(&deck_with_sheet(sheet, node));
        let margin = &styled.slides[0].root.children[0].style.margin;
        assert_eq!(margin.top, 3.0);
        assert_eq!(margin.right, 10.0);
        assert_eq!(margin.bottom, 11.0);
        assert_eq!(margin.left, 12.0);
    }

    #[test]
    fn background_revert_layer_overlaps_background_color_in_both_directions() {
        for important_value in [false, true] {
            // A winning shorthand reverts the earlier longhand and restores the lower layer.
            let mut sheet = Stylesheet {
                layer_order: vec!["base".into(), "theme".into()],
                ..Default::default()
            };
            let mut base = class_rule("target", vec![decl("background-color", "#FF0000")], 0);
            base.layer = Some("base".into());
            let mut theme = class_rule("target", vec![decl("background-color", "#0000FF")], 1);
            theme.layer = Some("theme".into());
            let mut revert = class_rule("target", vec![decl("background", "revert-layer")], 2);
            revert.layer = Some("theme".into());
            for rule in [&mut base, &mut theme] {
                rule.declarations[0].important = important_value;
            }
            revert.declarations[0].important = important_value;
            sheet.rules.extend([base, theme, revert]);
            sheet.sources.resize_with(3, StyleRuleSource::default);
            let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
            assert_eq!(
                styled.slides[0].root.children[0].style.background,
                Some(Background::Solid(Color::rgb(255, 0, 0))),
                "shorthand winner, important={important_value}"
            );

            // A winning longhand reverts an earlier shorthand's color effect while retaining
            // the lower layer's value for the color field.
            let mut sheet = Stylesheet {
                layer_order: vec!["base".into(), "theme".into()],
                ..Default::default()
            };
            let mut base = class_rule("target", vec![decl("background-color", "#008000")], 0);
            base.layer = Some("base".into());
            let mut theme = class_rule("target", vec![decl("background", "#0000FF")], 1);
            theme.layer = Some("theme".into());
            let mut revert =
                class_rule("target", vec![decl("background-color", "revert-layer")], 2);
            revert.layer = Some("theme".into());
            for rule in [&mut base, &mut theme, &mut revert] {
                rule.declarations[0].important = important_value;
            }
            sheet.rules.extend([base, theme, revert]);
            sheet.sources.resize_with(3, StyleRuleSource::default);
            let styled = style_deck(&deck_with_sheet(sheet, class_node("p", "target")));
            assert_eq!(
                styled.slides[0].root.children[0].style.background,
                Some(Background::Solid(Color::rgb(0, 128, 0))),
                "longhand winner, important={important_value}"
            );
        }
    }

    #[test]
    fn revert_layer_restores_ordinary_and_custom_values() {
        let mut sheet = Stylesheet {
            layer_order: vec!["base".into(), "theme".into()],
            ..Default::default()
        };
        let mut base = class_rule(
            "target",
            vec![
                decl("width", "10pt"),
                important("color", "#FF0000"),
                decl("--tone", "#FF0000"),
                important("--critical", "#FF0000"),
            ],
            0,
        );
        base.layer = Some("base".into());
        let mut theme = class_rule(
            "target",
            vec![
                decl("width", "20pt"),
                important("color", "#0000FF"),
                decl("--tone", "#00AA00"),
                important("--critical", "#00AA00"),
            ],
            1,
        );
        theme.layer = Some("theme".into());
        sheet.rules.extend([
            base,
            theme,
            class_rule(
                "target",
                vec![
                    decl("width", "revert-layer"),
                    important("color", "revert-layer"),
                    decl("--tone", "revert-layer"),
                    important("--critical", "revert-layer"),
                    decl("background", "var(--tone)"),
                    decl("border-color", "var(--critical)"),
                ],
                2,
            ),
        ]);

        let root_rule = |layer: Option<&str>, declarations, order| StyleRule {
            selectors: Vec::new(),
            declarations,
            order,
            layer: layer.map(str::to_owned),
        };
        sheet.root_rules.extend([
            root_rule(None, vec![decl("--root-tone", "#FF0000")], 0),
            root_rule(Some("theme"), vec![decl("--root-tone", "#00AA00")], 1),
            root_rule(None, vec![decl("--root-tone", "revert-layer")], 2),
            root_rule(None, vec![important("--root-critical", "#FF0000")], 3),
            root_rule(
                Some("theme"),
                vec![important("--root-critical", "#00AA00")],
                4,
            ),
            root_rule(None, vec![important("--root-critical", "revert-layer")], 5),
        ]);
        sheet.rules.push(class_rule(
            "root-use",
            vec![
                decl("color", "var(--root-tone)"),
                decl("background", "var(--root-critical)"),
            ],
            3,
        ));
        sheet.sources.resize_with(4, StyleRuleSource::default);

        let root = node_with_class(
            "div",
            "parent",
            vec![class_node("p", "target"), class_node("p", "root-use")],
        );
        let styled = style_deck(&deck_with_sheet(sheet, root));
        let target = &styled.slides[0].root.children[0].children[0];
        assert_eq!(target.style.width, Length::Pt(20.0));
        assert_eq!(target.style.color, Color::rgb(255, 0, 0));
        assert_eq!(
            target.style.background,
            Some(Background::Solid(Color::rgb(0, 170, 0)))
        );
        assert_eq!(target.style.border_color, Some(Color::rgb(255, 0, 0)));

        let root_use = &styled.slides[0].root.children[0].children[1];
        assert_eq!(root_use.style.color, Color::rgb(0, 170, 0));
        assert_eq!(
            root_use.style.background,
            Some(Background::Solid(Color::rgb(0, 170, 0)))
        );
    }

    #[test]
    fn layer_rollback_handles_grid_area_and_inline_variables() {
        let mut sheet = Stylesheet {
            layer_order: vec!["base".into(), "theme".into()],
            ..Default::default()
        };
        let mut base = class_rule(
            "target",
            vec![decl("grid-column-start", "1"), decl("--tone", "#123456")],
            0,
        );
        base.layer = Some("base".into());
        let mut theme = class_rule(
            "target",
            vec![
                decl("grid-column-start", "2"),
                decl("grid-area", "revert-layer"),
            ],
            1,
        );
        theme.layer = Some("theme".into());
        sheet.rules.extend([base, theme]);
        let mut node = class_node("div", "target");
        node.inline_style = vec![
            decl("--tone", "#ffffff"),
            decl("--tone", "revert-layer"),
            decl("color", "var(--tone)"),
        ];
        let styled = style_deck(&deck_with_sheet(sheet, node));
        let style = &styled.slides[0].root.children[0].style;
        assert_eq!(style.grid_column, Some([GridLine::Line(1), GridLine::Auto]));
        assert_eq!(style.color, Color::from_hex("#123456").unwrap());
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
            layer: None,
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
