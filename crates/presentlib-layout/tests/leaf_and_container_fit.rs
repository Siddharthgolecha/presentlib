use presentlib_layout::{LayoutDeck, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn layout(html: &str) -> LayoutDeck {
    layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()))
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
