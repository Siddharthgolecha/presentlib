use presentlib_layout::{LayoutDeck, LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn layout(html: &str) -> LayoutDeck {
    layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()))
}

#[test]
fn css_object_position_accepts_edge_offsets_and_keeps_transform_origin_pair_semantics() {
    let laid = layout(
        r#"<deck><style>
            slide { padding: 0 }
            #photo { width: 100pt; height: 100pt; object-fit: none;
                     object-position: right 12pt bottom 8pt }
            #origin { transform-origin: right 12pt; transform: rotate(90deg) }
        </style><slide>
            <img id="photo" src="missing-aspect-ratio.png" />
            <box id="origin" width="100pt" height="100pt" />
        </slide></deck>"#,
    );
    let image = &laid.slides[0].root.children[0];
    assert_eq!(
        image.style.object_position,
        Some([
            presentlib_ir::Length::Pt(12.0),
            presentlib_ir::Length::Pt(8.0),
        ])
    );
    assert_eq!(image.style.object_position_from_end, [true, true]);
    let origin = &laid.slides[0].root.children[1];
    assert_eq!(
        origin.style.transform_origin,
        Some([
            presentlib_ir::Length::Percent(100.0),
            presentlib_ir::Length::Pt(12.0),
        ])
    );
}

#[test]
fn padded_text_and_shape_match_a_padded_box() {
    let laid = layout(
        r#"<deck><slide><row align="start">
            <text style="padding:10pt">Label</text>
            <box padding="10pt"><text>Label</text></box>
            <shape kind="rect" style="padding:10pt">Label</shape>
        </row></slide></deck>"#,
    );
    let nodes = &laid.slides[0].root.children[0].children;
    let (text, container, shape) = (&nodes[0], &nodes[1], &nodes[2]);
    let bare = container.children[0].rect;
    assert!((container.rect.width - bare.width - 20.0).abs() <= 1.0);
    assert!((container.rect.height - bare.height - 20.0).abs() <= 1.0);
    for leaf in [text, shape] {
        // Rounding the two edges to whole points can differ by 1pt by position.
        assert!((leaf.rect.width - container.rect.width).abs() <= 1.0);
        assert!((leaf.rect.height - container.rect.height).abs() <= 1.0);
    }
}

#[test]
fn intrinsic_width_can_be_reused_without_wrapping() {
    let laid = layout(
        r#"<deck><slide padding="40pt">
            <row gap="6pt" align="start">
                <box padding="3pt 9pt"><p size="11">North America</p></box>
                <box padding="3pt 9pt"><p size="11">South Asia</p></box>
            </row>
        </slide></deck>"#,
    );
    let row = &laid.slides[0].root.children[0];
    let card = &row.children[1];
    assert!(card.children[0].rect.height + 6.0 <= card.rect.height + 1.0);
}

#[test]
fn reports_flow_overflow_inside_absolute_cards_and_grids() {
    let laid = layout(
        r#"<deck><slide padding="40pt">
            <box style="position:absolute;left:40pt;top:40pt;width:200pt;height:30pt;padding:6pt">
                <p id="spill">This paragraph wraps across several lines and needs more than the 30 points it has.</p>
            </box>
            <grid height="30pt" style="grid-template-rows:60pt">
                <box id="overflowing-track"><p>Grid item</p></box>
            </grid>
            <box height="30pt">
                <p id="overlay" style="position:absolute;top:60pt">Intentional overlay</p>
            </box>
            <box height="30pt">
                <box height="60pt" id="opt-out" allow-offslide>Intentional overflow</box>
            </box>
        </slide></deck>"#,
    );
    let overflow: Vec<_> = laid
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("below the"))
        .collect();
    assert_eq!(overflow.len(), 2, "{overflow:?}");
    assert_eq!(overflow[0].node_id.as_deref(), Some("spill"));
    assert_eq!(overflow[0].slide, Some(1));
    assert_eq!(overflow[1].node_id.as_deref(), Some("overflowing-track"));
    assert!(overflow[1].message.contains("<grid> content area"));
}

#[test]
fn flex_spacers_fill_grid_cards_without_inflating_the_rows() {
    let card = r#"<box padding="14pt" gap="4pt">
        <p>Alpha beta gamma delta epsilon zeta eta theta</p>
        <p>Alpha beta gamma delta epsilon zeta eta theta</p>
        <spacer/><p>Footer</p>
    </box>"#;
    let laid = layout(&format!(
        r#"<deck><slide><grid height="300pt" width="270pt" columns="1" gap="16pt">
            {card}{card}
        </grid></slide></deck>"#,
    ));
    let grid = &laid.slides[0].root.children[0];
    let last = &grid.children[1];
    assert!(last.rect.y + last.rect.height <= grid.rect.y + grid.rect.height + 1.0);
    assert!(
        last.children[2].rect.height > 0.0,
        "the spacer should still grow"
    );
    assert!(laid.diagnostics.is_empty(), "{:?}", laid.diagnostics);
}

#[test]
fn growing_row_keeps_its_content_height_before_a_spacer() {
    let laid = layout(
        r#"<deck><slide padding="30pt" gap="12pt">
            <h1>Title</h1>
            <row flex="1"><column flex="1"><shape width="300pt" height="300pt"/></column></row>
            <p>Below the row</p>
            <spacer/>
        </slide></deck>"#,
    );
    let children = &laid.slides[0].root.children;
    let row = children[1].rect;
    assert!(row.height >= 300.0);
    assert!(children[2].rect.y >= row.y + row.height);
}

#[test]
fn checkbox_labels_leave_room_for_the_legend_and_siblings() {
    let laid = layout(
        r#"<deck><slide><fieldset><legend>Poll</legend>
            <label><input type="checkbox" checked/>RETRO</label>
            <label><input type="checkbox" checked/>FIDO</label>
        </fieldset></slide></deck>"#,
    );
    let fieldset = &laid.slides[0].root.children[0];
    let first = fieldset.children[0].rect;
    let second = fieldset.children[1].rect;
    assert!(first.y >= fieldset.rect.y + 16.0);
    assert!(first.height >= 12.0 && second.height >= 12.0);
    assert!(second.y >= first.y + first.height);
}

#[test]
fn authored_breaks_use_the_actual_line_pitch() {
    let laid = layout(
        r#"<deck><slide><p width="400pt" height="84pt">
            one<br/>two<br/>three<br/>four
        </p></slide></deck>"#,
    );
    assert!(laid.diagnostics.is_empty(), "{:?}", laid.diagnostics);
}

#[test]
fn uniform_scale_on_an_explicit_group_keeps_child_geometry_editable() {
    let laid = layout(
        r#"<deck><slide>
            <box id="scaled" group width="200pt" height="100pt"
                 style="transform:scale(1.5);transform-origin:0 0">
                <p id="child">Editable text</p>
                <shape kind="rect" width="20pt" height="20pt"/>
            </box>
        </slide></deck>"#,
    );
    let group = &laid.slides[0].root.children[0];
    assert_eq!(group.node.id.as_deref(), Some("scaled"));
    let transform = group.group_rotation.expect("native group transform");
    assert!((transform.scale - 1.5).abs() < 0.001);
    assert_eq!(transform.degrees, 0.0);
    assert!(!group.children.is_empty());
    assert!(laid.diagnostics.is_empty(), "{:?}", laid.diagnostics);
}

#[test]
fn nonuniform_group_scale_is_reported_as_unsupported() {
    let laid = layout(
        r#"<deck><slide>
            <box id="scaled" group width="200pt" height="100pt"
                 style="transform:scale(1.5,1.2)"><p>Editable text</p></box>
        </slide></deck>"#,
    );
    let group = &laid.slides[0].root.children[0];
    assert!(group.group_rotation.is_none());
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.node_id.as_deref() == Some("scaled")
            && diagnostic.message.contains("cannot be expressed")
    }));
}

#[test]
fn paint_order_honors_positioned_z_index_levels_stably() {
    let laid = layout(
        r#"<deck><slide><box id="block" style="display:block">
            <box id="positive" style="position:absolute;z-index:4"><p>Positive</p></box>
            <p id="flow">Flow</p>
            <box id="negative" style="position:absolute;z-index:-2"><p>Negative</p></box>
            <box id="static-z" style="position:static;z-index:90"><p>Static</p></box>
            <box id="auto-z" style="position:absolute;z-index:auto"><p>Auto</p></box>
            <box id="zero-a" style="position:absolute;z-index:0"><p>Zero A</p></box>
            <box id="zero-b" style="position:absolute;z-index:0"><p>Zero B</p></box>
        </box></slide></deck>"#,
    );
    let block = &laid.slides[0].root.children[0];
    let ordered = LayoutNode::paint_order(&block.children);
    let ids: Vec<_> = ordered
        .into_iter()
        .map(|node| node.node.id.as_deref().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "negative", "flow", "static-z", "auto-z", "zero-a", "zero-b", "positive"
        ]
    );
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.node_id.as_deref() == Some("static-z")
            && diagnostic.message.contains("no effect")
    }));
}

#[test]
fn z_index_orders_static_flex_items_as_stacking_contexts() {
    let laid = layout(
        r#"<deck><slide><row>
            <box id="front" style="z-index:5"><p>Front</p></box>
            <box id="back" style="z-index:1"><p>Back</p></box>
        </row></slide></deck>"#,
    );
    let row = &laid.slides[0].root.children[0];
    let ordered = LayoutNode::paint_order(&row.children);
    assert_eq!(
        ordered
            .iter()
            .map(|node| node.node.id.as_deref().unwrap())
            .collect::<Vec<_>>(),
        ["back", "front"]
    );
    assert!(ordered.iter().all(|node| node.z_index_context));
    assert!(
        !laid
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("z-index has no effect"))
    );
}

#[test]
fn successful_transforms_establish_paint_contexts() {
    let laid = layout(
        r#"<deck><slide><box id="block" style="display:block">
            <box id="translated" style="transform:translate(5pt,0pt)"><p>Translated</p></box>
            <p id="flow">Flow</p>
        </box></slide></deck>"#,
    );
    let block = &laid.slides[0].root.children[0];
    assert!(block.children[0].transform_context);
    let ordered = LayoutNode::paint_order(&block.children);
    assert_eq!(ordered[0].node.id.as_deref(), Some("flow"));
    assert_eq!(ordered[1].node.id.as_deref(), Some("translated"));
}

#[test]
fn nested_positioned_z_index_escape_is_reported() {
    let laid = layout(
        r#"<deck><slide>
            <box id="plain-parent">
                <box id="nested-overlay" style="position:absolute;z-index:8"><p>Overlay</p></box>
            </box>
        </slide></deck>"#,
    );
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.node_id.as_deref() == Some("nested-overlay")
            && diagnostic
                .message
                .contains("cross-container paint order is unsupported")
    }));
}

#[test]
fn nested_z_index_inside_an_explicit_group_is_reported() {
    let laid = layout(
        r#"<deck><slide>
            <box id="native-group" group>
                <box id="nested-overlay" style="position:absolute;z-index:8"><p>Overlay</p></box>
            </box>
        </slide></deck>"#,
    );
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.node_id.as_deref() == Some("nested-overlay")
            && diagnostic
                .message
                .contains("ancestor without CSS stacking isolation")
    }));
}

#[test]
fn descendant_opacity_compositing_is_reported_as_unsupported() {
    let laid = layout(
        r#"<deck><slide>
            <box id="translucent" style="opacity:0.5"><p>Content</p></box>
        </slide></deck>"#,
    );
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.node_id.as_deref() == Some("translucent")
            && diagnostic
                .message
                .contains("not composited across descendants")
    }));
}
