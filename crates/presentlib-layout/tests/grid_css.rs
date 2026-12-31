//! CSS grid properties (`grid-template-columns`, `grid-column`) must behave like the
//! `columns` and `span` attributes.

use presentlib_layout::{LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn first_container(html: &str) -> LayoutNode {
    let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    laid.slides[0].root.children[0].clone()
}

fn widths(grid: &LayoutNode) -> Vec<f32> {
    grid.children.iter().map(|c| c.rect.width).collect()
}

fn xs(grid: &LayoutNode) -> Vec<f32> {
    grid.children.iter().map(|c| c.rect.x).collect()
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 1.0,
        "{what}: {actual} != {expected}"
    );
}

const KIDS: &str = "<box><p>A</p></box><box><p>B</p></box><box><p>C</p></box>";

#[test]
fn grid_tag_uses_css_template_columns() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ grid-template-columns: 2fr 1fr 1fr; }}</style>
        <slide><grid class="g">{KIDS}</grid></slide></deck>"#
    ));
    let w = widths(&grid);
    assert_close(w[0], 480.0, "first track");
    assert_close(w[1], 240.0, "second track");
    assert_close(w[2], 240.0, "third track");
}

#[test]
fn grid_tag_uses_inline_template_columns() {
    let grid = first_container(&format!(
        r#"<deck><slide><grid style="grid-template-columns: 1fr 3fr">{KIDS}</grid></slide></deck>"#
    ));
    let w = widths(&grid);
    assert_close(w[0], 240.0, "first track");
    assert_close(w[1], 720.0, "second track");
}

#[test]
fn box_with_display_grid_uses_template_columns() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ display: grid; grid-template-columns: repeat(3, 1fr); }}</style>
        <slide><box class="g">{KIDS}</box></slide></deck>"#
    ));
    let w = widths(&grid);
    for (i, width) in w.iter().enumerate() {
        assert_close(*width, 320.0, &format!("track {i}"));
    }
    let x = xs(&grid);
    assert_close(x[1], 320.0, "second x");
    assert_close(x[2], 640.0, "third x");
}

#[test]
fn grid_column_span_matches_span_attribute() {
    let css = first_container(
        r#"<deck><style>.wide { grid-column: span 2; }</style>
        <slide><grid columns="4"><box class="wide"><p>A</p></box><box><p>B</p></box><box><p>C</p></box></grid></slide></deck>"#,
    );
    let attr = first_container(
        r#"<deck><slide><grid columns="4"><box span="2"><p>A</p></box><box><p>B</p></box><box><p>C</p></box></grid></slide></deck>"#,
    );
    assert_close(css.children[0].rect.width, 480.0, "css span");
    assert_eq!(widths(&css), widths(&attr));
}

#[test]
fn template_columns_accept_lengths() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ grid-template-columns: 200pt 1fr 100pt; }}</style>
        <slide><grid class="g">{KIDS}</grid></slide></deck>"#
    ));
    let w = widths(&grid);
    assert_close(w[0], 200.0, "fixed first track");
    assert_close(w[1], 660.0, "flexible track");
    assert_close(w[2], 100.0, "fixed last track");
}

#[test]
fn repeat_with_length_track() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ grid-template-columns: repeat(3, 150pt); }}</style>
        <slide><grid class="g">{KIDS}</grid></slide></deck>"#
    ));
    for (i, width) in widths(&grid).iter().enumerate() {
        assert_close(*width, 150.0, &format!("track {i}"));
    }
}

#[test]
fn grid_track_functions_are_ascii_case_insensitive() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ grid-template-columns: RePeAt(3, MiNmAx(100pt, 1fr)); }}</style>
        <slide><grid class="g">{KIDS}</grid></slide></deck>"#
    ));
    for (i, width) in widths(&grid).iter().enumerate() {
        assert_close(*width, 320.0, &format!("track {i}"));
    }
}

#[test]
fn css_columns_override_the_columns_attribute() {
    let grid = first_container(&format!(
        r#"<deck><style>.g {{ grid-template-columns: 1fr 1fr 1fr; }}</style>
        <slide><grid class="g" columns="2">{KIDS}</grid></slide></deck>"#
    ));
    assert_close(widths(&grid)[0], 320.0, "css wins over attribute");
}

#[test]
fn auto_fit_collapses_empty_tracks_while_auto_fill_reserves_them() {
    for (mode, expected_width) in [("auto-fill", 180.0), ("auto-fit", 275.0)] {
        let grid = first_container(&format!(
            r#"<deck><slide>
            <grid style="width: 560pt; gap: 10pt; grid-template-columns: repeat({mode}, minmax(160pt, 1fr))">
                <box><p>A</p></box><box><p>B</p></box>
            </grid></slide></deck>"#
        ));
        assert_close(widths(&grid)[0], expected_width, mode);
        assert_close(xs(&grid)[1], expected_width + 10.0, mode);
    }
}

#[test]
fn auto_repeat_counts_row_tracks_between_explicit_tracks() {
    let grid = first_container(
        r#"<deck><slide>
        <grid style="width: 100pt; height: 230pt; gap: 10pt;
            grid-template-columns: 100pt;
            grid-template-rows: 20pt repeat(auto-fill, minmax(50pt, 1fr)) 20pt">
            <box><p>A</p></box><box><p>B</p></box><box><p>C</p></box><box><p>D</p></box><box><p>E</p></box>
        </grid></slide></deck>"#,
    );
    let heights: Vec<_> = grid.children.iter().map(|node| node.rect.height).collect();
    assert_eq!(heights, [20.0, 50.0, 50.0, 50.0, 20.0]);
}

#[test]
fn column_subgrid_aligns_to_parent_tracks_and_inherits_the_parent_gap() {
    let parent = first_container(
        r#"<deck><slide>
        <grid id="parent" style="width:300pt; grid-template-columns:50pt 100pt 130pt; column-gap:8pt">
            <box id="subgrid" style="display:grid; grid-template-columns:subgrid; grid-column:2/4; column-gap:99pt">
                <box id="a" style="height:20pt"></box><box id="b" style="height:20pt"></box>
            </box>
        </grid></slide></deck>"#,
    );
    let subgrid = &parent.children[0];
    assert_close(subgrid.rect.x, 58.0, "subgrid start");
    assert_close(subgrid.rect.width, 238.0, "subgrid span width");
    assert_close(subgrid.children[0].rect.x, 58.0, "first inherited column");
    assert_close(
        subgrid.children[0].rect.width,
        100.0,
        "first inherited track",
    );
    assert_close(
        subgrid.children[1].rect.x,
        166.0,
        "second inherited column and gap",
    );
    assert_close(
        subgrid.children[1].rect.width,
        130.0,
        "second inherited track",
    );
}

#[test]
fn auto_placed_subgrid_does_not_move_into_a_sizing_proxy_cell() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:320pt; grid-template-columns:100pt 100pt 100pt; column-gap:10pt; }
        #before { height:20pt; }
        #child { grid-column:1; height:20pt; }
        </style><slide>
        <box id="parent">
            <box id="before"></box>
            <box id="subgrid" style="display:grid; grid-template-columns:subgrid">
                <box id="child"></box>
            </box>
        </box></slide></deck>"#,
    );
    let subgrid = &parent.children[1];
    assert_close(subgrid.rect.x, 110.0, "auto-placed subgrid column");
    assert_close(subgrid.children[0].rect.x, 110.0, "subgrid child column");
}

#[test]
fn nested_auto_placed_subgrids_stay_in_their_resolved_parent_cells() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:320pt; grid-template-columns:100pt 100pt 100pt; column-gap:10pt; }
        #outer { grid-column:2; }
        #before { height:20pt; }
        #nested-child { grid-column:1; height:20pt; }
        </style><slide>
        <box id="parent">
            <box id="before"></box>
            <box id="outer" style="display:grid; grid-template-columns:subgrid">
                <box id="inner" style="display:grid; grid-template-columns:subgrid">
                    <box id="nested-child"></box>
                </box>
            </box>
        </box></slide></deck>"#,
    );
    let outer = &parent.children[1];
    let inner = &outer.children[0];
    assert_close(outer.rect.x, 110.0, "explicit outer subgrid column");
    assert_close(inner.rect.x, 110.0, "inner auto-placed subgrid column");
    assert_close(inner.children[0].rect.x, 110.0, "nested descendant column");
}

#[test]
fn subgrid_proxies_do_not_backfill_a_sparse_auto_flow_hole() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:320pt; grid-template-columns:100pt 100pt 100pt; gap:10pt; }
        #before { grid-column:span 2; height:20pt; }
        #subgrid { display:grid; grid-template-columns:subgrid; grid-column:span 2; }
        #descendant { grid-column:1; height:20pt; }
        #after { height:20pt; }
        </style><slide>
        <box id="parent">
            <box id="before"></box>
            <box id="subgrid"><box id="descendant"></box></box>
            <box id="after"></box>
        </box></slide></deck>"#,
    );
    let before = &parent.children[0].rect;
    let subgrid = &parent.children[1];
    let after = &parent.children[2].rect;
    assert_close(before.x, 0.0, "preceding two-column item x");
    assert_close(before.y, 0.0, "preceding two-column item y");
    assert_close(subgrid.rect.x, 0.0, "two-column subgrid x");
    assert_close(subgrid.rect.y, 30.0, "two-column subgrid y");
    assert_close(after.x, 220.0, "following sibling x");
    assert_close(after.y, 30.0, "following sibling must remain after subgrid");
}

#[test]
fn subgrid_proxy_pinning_preserves_leading_implicit_row_placements() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:210pt; grid-template-columns:100pt 100pt; grid-template-rows:20pt 20pt; gap:10pt; }
        #before { grid-column:1; grid-row:-4/-3; height:20pt; }
        #subgrid { display:grid; grid-template-columns:subgrid; grid-column:1/3; }
        #descendant { grid-column:1; height:20pt; }
        </style><slide>
        <box id="parent">
            <box id="before"></box>
            <box id="subgrid"><box id="descendant"></box></box>
        </box></slide></deck>"#,
    );
    let before = &parent.children[0].rect;
    let subgrid = &parent.children[1];
    assert_close(parent.rect.height, 80.0, "leading implicit row is retained");
    assert_close(before.y, 0.0, "negative-row sibling");
    assert_close(subgrid.rect.y, 30.0, "subgrid after leading implicit row");
    assert_close(subgrid.children[0].rect.y, 30.0, "subgrid descendant row");
}

#[test]
fn column_subgrid_descendants_contribute_intrinsic_track_sizes() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:180pt; grid-template-columns:minmax(auto,1fr) minmax(auto,1fr); gap:10pt; }
        #subgrid { display:grid; grid-template-columns:subgrid; grid-column:1/3; column-gap:70pt; }
        #first { grid-column:1; min-width:min-content; }
        #second { grid-column:2; min-width:min-content; }
        </style><slide>
        <box id="parent"><box id="subgrid">
            <box id="first"><p>tiny</p></box>
            <box id="second"><p>extraordinarilywideword</p></box>
        </box></box></slide></deck>"#,
    );
    let subgrid = &parent.children[0];
    let narrow = subgrid.children[0].rect;
    let wide = subgrid.children[1].rect;
    assert!(
        wide.width > narrow.width + 30.0,
        "intrinsic descendant widths were not assigned to their parent columns: {narrow:?}, {wide:?}"
    );
    assert_close(
        wide.x - narrow.x - narrow.width,
        10.0,
        "inherited intrinsic-grid gap",
    );
}

#[test]
fn row_subgrid_inherits_spanned_rows_and_gap_with_sparse_descendants() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:300pt; grid-template-columns:150pt 150pt;
                  grid-template-rows:max-content max-content max-content; row-gap:10pt; }
        #subgrid { display:grid; grid-template-rows:subgrid; grid-row:1/4; grid-column:1;
                   row-gap:90pt; }
        #short { grid-row:1; height:21pt; }
        #tall { grid-row:3; height:55pt; }
        #middle { grid-row:2; grid-column:2; height:35pt; }
        </style><slide>
        <box id="parent">
            <box id="subgrid"><box id="short"></box><box id="tall"></box></box>
            <box id="middle"></box>
        </box></slide></deck>"#,
    );
    let subgrid = &parent.children[0];
    let middle = &parent.children[1];
    assert_close(
        subgrid.children[0].rect.y,
        subgrid.rect.y,
        "first inherited row",
    );
    assert_close(
        middle.rect.y - subgrid.rect.y,
        31.0,
        "second row with parent gap",
    );
    assert_close(
        subgrid.children[1].rect.y - middle.rect.y,
        45.0,
        "sparse third row with inherited gap",
    );
    assert_close(
        subgrid.children[1].rect.height,
        55.0,
        "third row intrinsic height",
    );
    assert!(
        parent.rect.height >= 131.0,
        "parent retained all three row tracks"
    );
}

#[test]
fn row_subgrid_resolves_a_span_before_the_end_line() {
    let parent = first_container(
        r#"<deck><style>
        #parent { display:grid; width:300pt; grid-template-columns:150pt 150pt;
                  grid-template-rows:20pt max-content max-content; row-gap:10pt; }
        #subgrid { display:grid; grid-template-rows:subgrid; grid-row:span 2 / 4; grid-column:1; }
        #short { grid-row:1; height:21pt; }
        #tall { grid-row:2; height:55pt; }
        #peer { grid-row:3; grid-column:2; }
        </style><slide><box id="parent">
          <box id="subgrid"><box id="short"/><box id="tall"/></box><box id="peer"/>
        </box></slide></deck>"#,
    );
    let subgrid = &parent.children[0];
    assert_close(
        subgrid.children[1].rect.y,
        parent.children[1].rect.y,
        "second inherited row",
    );
    assert_close(
        parent.children[1].rect.height,
        55.0,
        "second inherited intrinsic height",
    );
}

#[test]
fn unsupported_subgrid_contexts_report_advisories() {
    let laid = layout_deck(&style_deck(
        &parse_deck_str(
            r#"<deck><slide>
            <box style="display:grid">
                <box style="display:grid; grid-template-columns:subgrid"><p>content</p></box>
            </box>
            <box style="display:grid; grid-template-rows:subgrid"></box>
            </slide></deck>"#,
            None,
        )
        .unwrap(),
    ));
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("column subgrid requires explicit parent columns")
    }));
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("row subgrid requires a parent grid with explicit rows")
    }));
}
