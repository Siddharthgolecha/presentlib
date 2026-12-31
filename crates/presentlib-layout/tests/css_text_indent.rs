use presentlib_ir::NodeKind;
use presentlib_ir::native_text::TextFlow;
use presentlib_layout::{LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn by_id<'a>(node: &'a LayoutNode, id: &str) -> &'a LayoutNode {
    if node.node.id.as_deref() == Some(id) {
        return node;
    }
    node.children
        .iter()
        .find_map(|child| find_by_id(child, id))
        .unwrap_or_else(|| panic!("missing node {id}"))
}

fn find_by_id<'a>(node: &'a LayoutNode, id: &str) -> Option<&'a LayoutNode> {
    if node.node.id.as_deref() == Some(id) {
        return Some(node);
    }
    node.children.iter().find_map(|child| find_by_id(child, id))
}

#[test]
fn css_text_indent_inherits_overrides_legacy_attributes_and_keeps_text() {
    let html = r#"<deck><style>
      #parent { text-indent: 12pt; }
      #override { text-indent: -8pt; }
      #zero { text-indent: 0pt; }
    </style><slide><box id="parent" width="300pt" height="100pt">
      <p id="inherited" first-line-indent="3pt" hanging-indent="6pt">Inherited paragraph text.</p>
      <p id="override" first-line-indent="5pt" hanging-indent="9pt">Overridden paragraph text.</p>
      <p id="zero" first-line-indent="5pt">Zero indent text.</p>
    </box><p id="legacy" hanging-indent="4pt">Legacy hanging indent text.</p></slide></deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    let root = &deck.slides[0].root;
    let inherited = by_id(root, "inherited");
    let overridden = by_id(root, "override");
    let zero = by_id(root, "zero");
    let legacy = by_id(root, "legacy");

    assert_eq!(TextFlow::from_attrs(&inherited.node.attrs).indent, 12.0);
    assert_eq!(TextFlow::from_attrs(&overridden.node.attrs).indent, -8.0);
    assert_eq!(TextFlow::from_attrs(&zero.node.attrs).indent, 0.0);
    assert_eq!(TextFlow::from_attrs(&legacy.node.attrs).indent, -4.0);
    for (node, expected) in [
        (inherited, "Inherited paragraph text."),
        (overridden, "Overridden paragraph text."),
        (zero, "Zero indent text."),
        (legacy, "Legacy hanging indent text."),
    ] {
        let NodeKind::Text { paragraphs, .. } = &node.node.kind else {
            panic!("expected ordinary paragraph text");
        };
        let text = paragraphs
            .iter()
            .flatten()
            .map(|span| span.text.as_str())
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(text, expected);
    }
}

#[test]
fn css_text_indent_percent_resolves_against_the_text_box_width() {
    let html = r#"<deck><slide><p id="target" style="width: 200pt; text-indent: 10%;">Percentage indent.</p></slide></deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    let target = by_id(&deck.slides[0].root, "target");
    assert!((TextFlow::from_attrs(&target.node.attrs).indent - 20.0).abs() < 0.1);
}
