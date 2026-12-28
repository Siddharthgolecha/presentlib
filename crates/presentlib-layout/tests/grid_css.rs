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
