//! Per-cell overlays of a table: data bars, sparklines and nested shapes.

use presentlib_ir::{Color, ShapeKind, TableCell, TableCellOverlay};
use presentlib_layout::Rect;
use presentlib_layout::table_overlays::{data_bar_frames, overlay_color, sparkline_points};

use super::TableStyle;

pub(super) fn emit_cell_overlays(
    cell: &TableCell,
    b: &Rect,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    for overlay in &cell.overlays {
        match overlay {
            TableCellOverlay::Visual { .. } => {}
            TableCellOverlay::DataBar {
                value,
                min,
                max,
                color,
                track,
            } => {
                let frames = data_bar_frames(*b, *value, *min, *max);
                if let Some(track) = track.as_deref().and_then(|c| style.theme.resolve_color(c)) {
                    emit_overlay_rect(out, "data-bar-track", frames.track, track);
                }
                let fill = overlay_color(style.theme, color.as_deref());
                emit_overlay_rect(out, "data-bar", frames.fill, fill);
            }
            TableCellOverlay::Sparkline {
                values,
                color,
                width,
            } => {
                let stroke = overlay_color(style.theme, color.as_deref());
                emit_sparkline_overlay(*b, values, stroke, *width, out);
            }
            TableCellOverlay::Shape { shape, color } => {
                emit_nested_shape_overlay(b, style, *shape, color.as_deref(), out);
            }
        }
    }
}

fn emit_overlay_rect(out: &mut String, overlay: &str, rect: Rect, color: Color) {
    out.push_str(&format!(
        "  <rect data-overlay=\"{overlay}\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        color.to_css()
    ));
}

fn emit_sparkline_overlay(rect: Rect, values: &[f32], stroke: Color, width: f32, out: &mut String) {
    let Some(points) = sparkline_points(rect, values) else {
        return;
    };
    let pts = points
        .map(|(x, y)| format!("{x:.2},{y:.2}"))
        .collect::<Vec<_>>()
        .join(" ");
    out.push_str(&format!(
        "  <polyline data-overlay=\"sparkline\" points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width:.2}\"/>\n",
        stroke.to_css()
    ));
}

fn emit_nested_shape_overlay(
    b: &Rect,
    style: &TableStyle<'_>,
    shape: ShapeKind,
    color: Option<&str>,
    out: &mut String,
) {
    let fill = overlay_color(style.theme, color);
    if shape == ShapeKind::Ellipse || shape == ShapeKind::Circle {
        out.push_str(&format!(
            "  <ellipse data-overlay=\"nested-shape\" cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + b.width / 2.0,
            b.y + b.height / 2.0,
            b.width * 0.4,
            b.height * 0.4,
            fill.to_css()
        ));
    } else {
        out.push_str(&format!(
            "  <rect data-overlay=\"nested-shape\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + b.width * 0.2,
            b.y + b.height * 0.2,
            b.width * 0.6,
            b.height * 0.6,
            fill.to_css()
        ));
    }
}
