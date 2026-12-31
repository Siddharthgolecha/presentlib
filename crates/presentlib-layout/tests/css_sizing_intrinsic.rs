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
fn flex_basis_auto_minimum_respects_authored_max_and_explicit_intrinsic_minimum() {
    let deck = layout(
        r#"<deck><style>
        .row { display:flex; flex-direction:row; width:300pt; height:40pt; }
        .item { flex-basis:content; flex-shrink:0; }
        #fixed { width:180pt; max-width:90pt; }
        #percent { width:180pt; max-width:50%; }
        #explicit-min { width:180pt; min-width:max-content; max-width:90pt; }
        </style><slide>
          <box class="row"><shape id="fixed" class="item">extraordinarilylongunbreakableword</shape></box>
          <box class="row"><shape id="percent" class="item">extraordinarilylongunbreakableword</shape></box>
          <box class="row"><shape id="explicit-min" class="item">extraordinarilylongunbreakableword</shape></box>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    assert_eq!(by_id(root, "fixed").rect.width, 90.0);
    assert_eq!(by_id(root, "percent").rect.width, 150.0);
    assert!(by_id(root, "explicit-min").rect.width > 90.0);
}

#[test]
fn flex_basis_content_with_max_width_shrinks_below_max_to_min_content() {
    let deck = layout(
        r#"<deck><style>
        #row { display:flex; flex-direction:row; width:150pt; height:40pt; }
        #content { width:180pt; max-width:130pt; flex-basis:content; }
        #fixed { width:80pt; height:20pt; flex:none; }
        #natural { display:flex; flex-direction:row; width:300pt; height:40pt; }
        #natural-content { width:180pt; max-width:130pt; flex-basis:content; flex-shrink:0; }
        </style><slide>
          <box id="row">
            <shape id="content">alpha extraordinarily long label</shape>
            <shape id="fixed">Fixed</shape>
          </box>
          <box id="natural"><shape id="natural-content">alpha extraordinarily long label</shape></box>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    let content = by_id(root, "content");
    assert!(
        content.rect.width > 80.0 && content.rect.width < 130.0,
        "{content:?}"
    );
    assert_eq!(by_id(root, "natural-content").rect.width, 130.0);
}

#[test]
fn flex_basis_content_caps_minimum_with_percentage_and_calc_max_width() {
    let deck = layout(
        r#"<deck><style>
        .row { display:flex; flex-direction:row; width:150pt; height:40pt; }
        .content { width:180pt; flex-basis:content; }
        .fixed { width:80pt; height:20pt; flex:none; }
        #percent { max-width:80%; }
        #calc { max-width:calc(70% + 15pt); }
        </style><slide>
          <box class="row">
            <shape id="percent" class="content">alpha extraordinarily long label</shape>
            <shape class="fixed">Fixed</shape>
          </box>
          <box class="row">
            <shape id="calc" class="content">alpha extraordinarily long label</shape>
            <shape class="fixed">Fixed</shape>
          </box>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    for id in ["percent", "calc"] {
        let item = by_id(root, id);
        assert!(
            item.rect.width > 80.0 && item.rect.width < 120.0,
            "{item:?}"
        );
    }
}

#[test]
fn flex_basis_content_caps_minimum_to_intrinsic_max_width() {
    let deck = layout(
        r#"<deck><style>
        .row { display:flex; flex-direction:row; width:300pt; height:40pt; }
        .content { width:180pt; flex-basis:content; flex-shrink:0; }
        #intrinsic { max-width:min-content; }
        </style><slide>
          <box class="row">
            <shape id="intrinsic" class="content">alpha extraordinarily long label</shape>
          </box>
          <box class="row">
            <shape id="natural" class="content">alpha extraordinarily long label</shape>
          </box>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    let intrinsic = by_id(root, "intrinsic");
    assert!(
        intrinsic.rect.width > 0.0 && intrinsic.rect.width < by_id(root, "natural").rect.width,
        "intrinsic={intrinsic:?}, natural={:?}",
        by_id(root, "natural").rect
    );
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
fn fit_content_bounds_clamp_lengths_and_resolve_grid_percentages() {
    let deck = layout(
        r#"<deck><style>
        #flex { display:flex; width:360pt; height:60pt; }
        #length, #floor, #minimum { width:210pt; flex:none; }
        #length { max-width:fit-content(90pt); }
        #floor { max-width:fit-content(0pt); }
        #minimum { max-width:min-content; }
        #grid { display:grid; width:320pt; grid-template-columns:200pt 120pt; }
        #percentage { width:190pt; max-width:fit-content(50%); }
        #height { width:100pt; height:140pt; max-height:fit-content(200pt); }
        #height-child { height:42pt; flex:none; }
    </style><slide><box id="flex">
        <shape id="length">One short word after another fills the available width</shape>
        <shape id="floor">One short word after another fills the available width</shape>
        <shape id="minimum">One short word after another fills the available width</shape>
    </box><box id="grid">
        <shape id="percentage">One short word after another fills the available width</shape>
        <box id="height"><shape id="height-child">Text</shape></box>
    </box></slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    assert_eq!(by_id(root, "length").rect.width, 90.0);
    assert_eq!(
        by_id(root, "floor").rect.width,
        by_id(root, "minimum").rect.width
    );
    assert_eq!(by_id(root, "percentage").rect.width, 100.0);
    assert_eq!(by_id(root, "height").rect.height, 42.0);
}

#[test]
fn explicit_intrinsic_probe_uses_min_content_for_copied_descendant_text() {
    let deck = layout(
        r#"<deck><style>
        #probe { display:flex; flex-direction:column; width:360pt; max-width:min-content; }
        #control { display:flex; flex-direction:column; width:360pt; }
        p { font-size:12pt; }
        </style><slide>
          <box id="probe"><p id="probe-text">Coast to the Moon</p></box>
          <box id="control"><p id="control-text">Coast to the Moon</p></box>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    let probe = by_id(root, "probe");
    let control = by_id(root, "control");
    assert!(
        probe.rect.width < control.rect.width,
        "{probe:?} {control:?}"
    );
    assert!(
        by_id(probe, "probe-text").rect.height > by_id(control, "control-text").rect.height,
        "probe={:?}, control={:?}",
        by_id(probe, "probe-text").rect,
        by_id(control, "control-text").rect
    );
}

#[test]
fn intrinsic_width_probe_ignores_opposing_width_bounds_and_minimum_wins_conflicts() {
    let deck = layout(
        r#"<deck><style>
        #max-floor { width:10pt; min-width:max-content; max-width:100pt; }
        #min-floor { width:180pt; min-width:100pt; max-width:min-content; }
        </style><slide>
          <shape id="max-floor">A very long unbreakable word, extraordinarilylong</shape>
          <shape id="min-floor">brief</shape>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    let max_floor = by_id(root, "max-floor");
    assert!(max_floor.rect.width > 100.0, "{:?}", max_floor.rect);
    assert_eq!(by_id(root, "min-floor").rect.width, 100.0);
}

#[test]
fn intrinsic_height_probe_ignores_opposing_height_bounds_and_minimum_wins_conflicts() {
    let deck = layout(
        r#"<deck><style>
        #max-floor { width:120pt; height:10pt; min-height:max-content; max-height:100pt; }
        #min-floor { width:120pt; height:180pt; min-height:100pt; max-height:min-content; }
        </style><slide>
          <box id="max-floor"><shape height="140pt">Tall content</shape></box>
          <shape id="min-floor">Short content</shape>
        </slide></deck>"#,
    );
    let root = &deck.slides[0].root;
    assert_eq!(by_id(root, "max-floor").rect.height, 140.0);
    assert_eq!(by_id(root, "min-floor").rect.height, 100.0);
}

#[test]
fn intrinsic_probe_budget_warns_and_keeps_layout_usable() {
    let mut html = String::from(
        r#"<deck><style>
        .probe { width:200pt; height:10pt; min-width:max-content; }
        .wide { width:300pt; }
        </style><slide>"#,
    );
    for group in 0..21 {
        html.push_str(&format!(r#"<box id="probe-{group}" class="probe">"#));
        for child in 0..49 {
            if matches!(group, 0 | 20) && child == 0 {
                html.push_str(r#"<shape class="probe wide"></shape>"#);
            } else {
                html.push_str(r#"<shape class="probe"></shape>"#);
            }
        }
        html.push_str("</box>");
    }
    html.push_str("</slide></deck>");

    let deck = layout(&html);
    assert!(by_id(&deck.slides[0].root, "probe-0").rect.width > 200.0);
    let fallback = by_id(&deck.slides[0].root, "probe-20");
    assert_eq!(fallback.rect.width, 200.0);
    assert!(fallback.rect.height > 0.0);
    let warnings: Vec<_> = deck
        .diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic
                .message
                .contains("intrinsic-size probe work budget exceeded")
        })
        .collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0].slide, Some(1));
}

#[test]
fn fit_content_remains_unsupported_for_size_limits() {
    let deck = layout(
        r#"<deck><slide><shape id="unsupported" style="width:140pt;min-width:fit-content">Text</shape></slide></deck>"#,
    );
    assert_eq!(by_id(&deck.slides[0].root, "unsupported").rect.width, 140.0);
}
