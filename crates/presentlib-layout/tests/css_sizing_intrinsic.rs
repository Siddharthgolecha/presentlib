use presentlib_layout::{LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn layout(html: &str) -> presentlib_layout::LayoutDeck {
    layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()))
}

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
fn flex_basis_content_uses_text_instead_of_authored_width_then_shrinks_to_minimum() {
    let deck = layout(
        r#"<deck><style>
        #row { display:flex; flex-direction:row; width:100pt; height:40pt; }
        #content { width:30pt; min-width:60pt; flex-basis:content; }
        #fixed { width:60pt; height:20pt; flex:none; }
        </style><slide><box id="row">
          <shape id="content">A much longer content based label</shape>
          <shape id="fixed">Fixed</shape>
        </box></slide></deck>"#,
    );
    let row = by_id(&deck.slides[0].root, "row");
    let content = by_id(row, "content");
    assert_eq!(content.rect.width, 60.0);
    assert_eq!(
        by_id(row, "fixed").rect.x,
        content.rect.x + content.rect.width
    );
}

#[test]
fn flex_basis_content_participates_in_flex_shrink() {
    let deck = layout(
        r#"<deck><style>
        #row { display:flex; flex-direction:row; width:160pt; height:40pt; }
        #content { width:30pt; flex-basis:content; }
        #fixed { width:60pt; height:20pt; flex:none; }
        #natural { display:flex; flex-direction:row; width:300pt; height:40pt; }
        #natural-content { width:30pt; flex-basis:content; flex-shrink:0; }
        </style><slide>
          <box id="row">
            <shape id="content">A much longer content based label</shape>
            <shape id="fixed">Fixed</shape>
          </box>
          <box id="natural">
            <shape id="natural-content">A much longer content based label</shape>
          </box>
        </slide></deck>"#,
    );
    let row = by_id(&deck.slides[0].root, "row");
    let content = by_id(row, "content");
    assert!(
        content.rect.width > 30.0
            && content.rect.width < by_id(&deck.slides[0].root, "natural-content").rect.width,
        "{:?}",
        content.rect
    );
    assert_eq!(
        by_id(row, "fixed").rect.x,
        content.rect.x + content.rect.width
    );
}

#[test]
fn flex_basis_content_obeys_max_width_after_shrinking_is_disabled() {
    let deck = layout(
        r#"<deck><style>
        #row { display:flex; flex-direction:row; width:300pt; height:40pt; }
        #content { width:30pt; max-width:90pt; flex-basis:content; flex-shrink:0; }
        </style><slide><box id="row">
          <shape id="content">A much longer content based label</shape>
        </box></slide></deck>"#,
    );
    assert_eq!(by_id(&deck.slides[0].root, "content").rect.width, 90.0);
}

#[test]
fn flex_basis_content_uses_the_column_main_axis_and_shorthand() {
    let deck = layout(
        r#"<deck><style>
        #column { display:flex; flex-direction:column; width:120pt; height:120pt; }
        #content { width:60pt; height:1pt; flex:0 0 content; }
        </style><slide><box id="column">
          <shape id="content">Column content basis</shape>
        </box></slide></deck>"#,
    );
    assert!(by_id(&deck.slides[0].root, "content").rect.height > 1.0);
}

#[test]
fn min_and_max_content_width_limits_measure_text() {
    let deck = layout(
        r#"<deck><style>
        #row { display:flex; width:80pt; height:100pt; align-items:flex-start; }
        #floor { width:20pt; min-width:max-content; }
        #cap { width:220pt; max-width:min-content; }
        #padded { width:20pt; min-width:max-content; box-sizing:content-box; padding:5pt; }
        </style><slide><box id="row">
          <p id="floor">extraordinary ordinary</p>
          <p id="cap">alpha beta gamma</p>
          <shape id="padded">extraordinary ordinary</shape>
        </box></slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    let floor = by_id(root, "floor");
    let cap = by_id(root, "cap");
    assert!(floor.rect.width > 80.0, "{:?}", floor.rect);
    assert!(cap.rect.width < 100.0, "{:?}", cap.rect);
    assert!(
        cap.rect.height > floor.rect.height,
        "floor={:?}, cap={:?}",
        floor.rect,
        cap.rect
    );
    assert_eq!(by_id(root, "padded").rect.width, floor.rect.width + 10.0);
}

#[test]
fn intrinsic_limits_measure_nested_layout_and_height() {
    let deck = layout(
        r#"<deck><style>
        #nested { display:flex; width:240pt; height:200pt; max-width:min-content; max-height:max-content; }
        #child { width:100pt; height:42pt; }
        #min-height { width:80pt; height:10pt; min-height:min-content; }
        #min-height-child { width:80pt; height:45pt; }
        </style><slide><box id="nested">
          <shape id="child">nested measurement words</shape>
        </box><box id="min-height"><shape id="min-height-child">Nested height</shape></box></slide></deck>"#,
    );
    let nested = by_id(&deck.slides[0].root, "nested");
    assert!(nested.rect.width < 240.0, "{:?}", nested.rect);
    assert_eq!(nested.rect.height, 42.0);
    assert_eq!(by_id(nested, "child").rect.height, 42.0);
    assert_eq!(by_id(&deck.slides[0].root, "min-height").rect.height, 45.0);
}

#[test]
fn fit_content_remains_unsupported_for_size_limits() {
    let deck = layout(
        r#"<deck><slide><shape id="unsupported" style="width:140pt;min-width:fit-content">Text</shape></slide></deck>"#,
    );
    assert_eq!(by_id(&deck.slides[0].root, "unsupported").rect.width, 140.0);
}
