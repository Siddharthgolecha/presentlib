use presentlib_ir::{Color, HAlign, RichSpan, VAlign};

use super::builder::{LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::contrasting_text;

pub(super) fn layout_matrix(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    if b.spec.items.len() > 4 {
        b.diagnostics.push(SmartArtLint {
            is_error: false,
            message: format!(
                "2x2 Matrix supports up to 4 top-level items, got {}; extra items omitted",
                b.spec.items.len()
            ),
        });
    }
    let gap = b.gap(10.0);
    let cell_w = (w - gap) * 0.5;
    let cell_h = (h - gap) * 0.5;
    let total = b.spec.items.len().min(4);

    for (i, item) in b.spec.items.iter().take(4).enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let x = col * (cell_w + gap);
        let y = row * (cell_h + gap);
        let fill = b.item_fill(item, i, total);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Quadrant {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x,
            y,
            w: cell_w,
            h: cell_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, total, None),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, false);
    }
}

/// Colours shared by the axis label bars of a titled matrix.
struct AxisStyle {
    bg: Color,
    text: Color,
}

/// Push a rounded label bar at `(x, y, w, h)` and mark it as chrome rather than content.
fn push_axis_bar(
    b: &mut LayoutBuilder<'_>,
    name: &str,
    label: &str,
    (x, y, w, h): (f32, f32, f32, f32),
    style: &AxisStyle,
) {
    b.push_shape(ShapeSpec {
        name: name.to_string(),
        geom: DiagramGeom::RoundRect { radius_pt: 4.0 },
        x,
        y,
        w,
        h,
        fill: style.bg,
        fill_opacity: 1.0,
        stroke: None,
        title: vec![RichSpan::plain(label.to_string())],
        body: Vec::new(),
        text_color: style.text,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    if let Some(sh) = b.shapes.last_mut() {
        sh.is_chrome = true;
    }
}

pub(super) fn layout_titled_matrix(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    if b.spec.items.len() > 4 {
        b.diagnostics.push(SmartArtLint {
            is_error: false,
            message: format!(
                "Titled 2x2 Matrix supports up to 4 quadrants, got {}; extra items omitted",
                b.spec.items.len()
            ),
        });
    }
    let gap = b.gap(8.0);
    let (ox, oy) = push_matrix_axes(b, w, h, gap);

    let gw = (w - ox).max(40.0);
    let gh = (h - oy).max(40.0);
    let cell_w = (gw - gap) * 0.5;
    let cell_h = (gh - gap) * 0.5;
    let total = b.spec.items.len().min(4);

    for (i, item) in b.spec.items.iter().take(4).enumerate() {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        let x = ox + col * (cell_w + gap);
        let y = oy + row * (cell_h + gap);
        let fill = b.item_fill(item, i, total);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Quadrant {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x,
            y,
            w: cell_w,
            h: cell_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, total, None),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, false);
    }
}

fn push_matrix_axes(b: &mut LayoutBuilder<'_>, w: f32, h: f32, gap: f32) -> (f32, f32) {
    let y_bar_w = if b.spec.y_axis.is_some() || b.spec.y_axis_labels.is_some() {
        54.0
    } else {
        0.0
    };
    let x_bar_h = if b.spec.x_axis.is_some() || b.spec.x_axis_labels.is_some() {
        24.0
    } else {
        0.0
    };
    let x_title_h = if b.spec.x_axis.is_some() && b.spec.x_axis_labels.is_some() {
        x_bar_h + gap
    } else {
        0.0
    };
    let y_title_w = if b.spec.y_axis.is_some() && b.spec.y_axis_labels.is_some() {
        y_bar_w + gap
    } else {
        0.0
    };
    let ox = y_title_w + if y_bar_w > 0.0 { y_bar_w + gap } else { 0.0 };
    let oy = x_title_h + if x_bar_h > 0.0 { x_bar_h + gap } else { 0.0 };

    let axis_style = AxisStyle {
        bg: b
            .theme
            .resolve_color("surface")
            .unwrap_or(Color::rgb(236, 238, 242)),
        text: b
            .theme
            .resolve_color("muted")
            .unwrap_or(Color::rgb(60, 60, 60)),
    };

    if let Some(labels) = &b.spec.x_axis_labels {
        let cell_w = ((w - ox).max(40.0) - gap) * 0.5;
        for (index, label) in labels.iter().enumerate() {
            push_axis_bar(
                b,
                ["X Axis 1", "X Axis 2"][index],
                label,
                (
                    ox + index as f32 * (cell_w + gap),
                    x_title_h,
                    cell_w,
                    x_bar_h,
                ),
                &axis_style,
            );
        }
    }
    if let Some(ref x_lbl) = b.spec.x_axis {
        push_axis_bar(
            b,
            "X Axis",
            x_lbl,
            (ox, 0.0, (w - ox).max(40.0), x_bar_h),
            &axis_style,
        );
    }

    if let Some(labels) = &b.spec.y_axis_labels {
        let start = b.shapes.len();
        let cell_h = ((h - oy).max(40.0) - gap) * 0.5;
        for (index, label) in labels.iter().enumerate() {
            push_axis_bar(
                b,
                ["Y Axis 1", "Y Axis 2"][index],
                label,
                (
                    y_title_w,
                    oy + index as f32 * (cell_h + gap),
                    y_bar_w,
                    cell_h,
                ),
                &axis_style,
            );
            if let Some(shape) = b.shapes.last_mut() {
                shape.pad_x = 2.0;
            }
        }
        let rows = &mut b.shapes[start..];
        let common_size = rows
            .iter()
            .map(|shape| shape.title_size_pt)
            .fold(f32::INFINITY, f32::min);
        for row in rows {
            row.title_size_pt = common_size;
        }
    }
    if let Some(ref y_lbl) = b.spec.y_axis {
        push_axis_bar(
            b,
            "Y Axis",
            y_lbl,
            (0.0, oy, y_bar_w, (h - oy).max(40.0)),
            &axis_style,
        );
        if let Some(sh) = b.shapes.last_mut() {
            sh.pad_x = 2.0;
        }
    }
    (ox, oy)
}
