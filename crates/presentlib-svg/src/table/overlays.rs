//! Per-cell overlays of a table: data bars, sparklines and nested shapes.

use presentlib_ir::{Color, ShapeKind, TableCell, TableCellOverlay};

use super::{CellBox, TableStyle};

/// Resolves an overlay's colour token, falling back to the theme's primary colour.
fn overlay_color(style: &TableStyle<'_>, color: Option<&str>) -> Color {
    color
        .and_then(|v| style.theme.resolve_color(v))
        .unwrap_or_else(|| {
            style
                .theme
                .resolve_color("primary")
                .unwrap_or(Color::rgb(15, 98, 254))
        })
}

struct DataBar<'a> {
    value: f32,
    min: f32,
    max: f32,
    color: Option<&'a str>,
    track: Option<&'a str>,
}

struct Sparkline<'a> {
    values: &'a [f32],
    color: Option<&'a str>,
    width: f32,
}

pub(super) fn emit_cell_overlays(
    cell: &TableCell,
    b: &CellBox,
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
                let bar = DataBar {
                    value: *value,
                    min: *min,
                    max: *max,
                    color: color.as_deref(),
                    track: track.as_deref(),
                };
                emit_databar_overlay(b, style, &bar, out);
            }
            TableCellOverlay::Sparkline {
                values,
                color,
                width,
            } => {
                let spark = Sparkline {
                    values,
                    color: color.as_deref(),
                    width: *width,
                };
                emit_sparkline_overlay(b, style, &spark, out);
            }
            TableCellOverlay::Shape { shape, color } => {
                emit_nested_shape_overlay(b, style, *shape, color.as_deref(), out);
            }
        }
    }
}

fn emit_databar_overlay(b: &CellBox, style: &TableStyle<'_>, bar: &DataBar<'_>, out: &mut String) {
    let pad = 3.0;
    let ratio = if bar.max > bar.min {
        ((bar.value - bar.min) / (bar.max - bar.min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if let Some(bg) = bar.track.and_then(|v| style.theme.resolve_color(v)) {
        out.push_str(&format!(
            "  <rect data-overlay=\"data-bar-track\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + pad,
            b.y + b.height * 0.35,
            b.width - pad * 2.0,
            b.height * 0.3,
            bg.to_css()
        ));
    }
    let fill = overlay_color(style, bar.color);
    out.push_str(&format!(
        "  <rect data-overlay=\"data-bar\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
        b.x + pad,
        b.y + b.height * 0.35,
        (b.width - pad * 2.0) * ratio,
        b.height * 0.3,
        fill.to_css()
    ));
}

fn emit_sparkline_overlay(
    b: &CellBox,
    style: &TableStyle<'_>,
    spark: &Sparkline<'_>,
    out: &mut String,
) {
    let values = spark.values;
    if values.len() < 2 {
        return;
    }
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(0.0001);
    // Same geometry as the PPTX sparkline: the middle half of the cell, 3pt in from each side.
    let py = (b.height * 0.25).max(3.0).min(b.height * 0.5);
    let pts = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{:.2},{:.2}",
                b.x + 3.0 + i as f32 * (b.width - 6.0) / (values.len() - 1) as f32,
                b.y + b.height - py - (*v - min) / span * (b.height - 2.0 * py)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let stroke = overlay_color(style, spark.color);
    out.push_str(&format!(
        "  <polyline data-overlay=\"sparkline\" points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
        stroke.to_css(),
        spark.width
    ));
}

fn emit_nested_shape_overlay(
    b: &CellBox,
    style: &TableStyle<'_>,
    shape: ShapeKind,
    color: Option<&str>,
    out: &mut String,
) {
    let fill = overlay_color(style, color);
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
