use presentlib_layout::{LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn by_id<'a>(node: &'a LayoutNode, id: &str) -> Option<&'a LayoutNode> {
    if node.node.id.as_deref() == Some(id) {
        return Some(node);
    }
    node.children.iter().find_map(|child| by_id(child, id))
}

#[test]
fn resolves_mixed_css_math_against_the_individual_containing_axes() {
    let source = r#"
        <deck>
          <style>
            #frame { width: 300pt; height: 160pt; padding: 20pt; }
            #flow {
                --deduction: 40pt;
                width: calc(100% - var(--deduction));
                height: clamp(20pt, 50% + 10pt, 90pt);
                position: relative;
                left: max(5pt, 10% + 4pt);
            }
            #absolute {
                position: absolute;
                inset: min(20pt, 10% + 2pt) auto auto calc((25% + 2pt) * 2);
                width: max(45%, 50pt);
                height: 20pt;
            }
          </style>
          <slide>
            <row id="frame">
              <shape id="flow" />
              <shape id="absolute" />
            </row>
          </slide>
        </deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    let root = &deck.slides[0].root;
    let flow = by_id(root, "flow").unwrap().rect;
    assert_eq!(
        (flow.x, flow.y, flow.width, flow.height),
        (50.0, 20.0, 220.0, 70.0)
    );
    let absolute = by_id(root, "absolute").unwrap().rect;
    // Like ordinary percentage insets and sizes, absolute children use the
    // containing padding box, while the flow item uses the content box.
    assert_eq!(
        (absolute.x, absolute.y, absolute.width, absolute.height),
        (154.0, 18.0, 135.0, 20.0)
    );
}

#[test]
fn resolves_mixed_css_math_against_a_grid_area_after_track_sizing() {
    let source = r#"
        <deck>
          <style>
            #grid { display: grid; grid-template-columns: 80pt 200pt; width: 320pt; }
            #item { grid-column: 2; width: calc(100% - 20pt); max-width: min(160pt, 90%); }
            #item { width: calc(3 * 10pt * 2pt); }
          </style>
          <slide><box id="grid"><shape id="item" height="20pt" /></box></slide>
        </deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let item = by_id(&deck.slides[0].root, "item").unwrap();
    assert_eq!((item.rect.x, item.rect.width), (80.0, 160.0));
    assert!(
        deck.diagnostics
            .iter()
            .any(|diag| diag.message.contains("unsupported CSS declaration"))
    );
}

#[test]
fn applies_cascade_and_presentational_attributes_to_deferred_lengths() {
    let source = r#"
        <deck>
          <style>
            #override { width: calc(30% + 5pt); }
            #important { width: calc(30% + 5pt) !important; }
            #measured { width: calc(50% + 10pt); }
          </style>
          <slide>
            <column width="200pt" height="120pt">
              <shape id="override" width="80pt" height="20pt" />
              <shape id="important" width="80pt" height="20pt" />
              <shape id="measured" style="width: 60pt" height="20pt" />
              <shape id="attr" width="calc(10% + 5pt)" x="calc(50% - 10pt)" height="20pt" />
            </column>
          </slide>
        </deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    let root = &deck.slides[0].root;
    assert_eq!(by_id(root, "override").unwrap().rect.width, 80.0);
    assert_eq!(by_id(root, "important").unwrap().rect.width, 65.0);
    assert_eq!(by_id(root, "measured").unwrap().rect.width, 60.0);
    let attr = by_id(root, "attr").unwrap().rect;
    assert_eq!((attr.x, attr.width), (90.0, 25.0));
}

#[test]
fn mixed_absolute_math_does_not_disable_flow_rounding() {
    let source = r#"
        <deck><slide><row width="101pt">
          <shape id="flow" width="50%" height="20pt" />
          <shape id="calc" width="calc(50% - 3pt)" x="calc(25% + 1pt)" height="20pt" />
        </row></slide></deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let root = &deck.slides[0].root;
    assert_eq!(by_id(root, "flow").unwrap().rect.width, 51.0);
    let calculated = by_id(root, "calc").unwrap().rect;
    assert_eq!((calculated.x, calculated.width), (26.0, 48.0));
}
