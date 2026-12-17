use std::f32::consts::PI;

use presentlib_ir::{Color, HAlign, RichSpan, SmartArtItem, VAlign};

use super::builder::{ConnectorEnd, LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::contrasting_text;

const VENN_DIAMETER_RATIO_SMALL: f32 = 0.72;
const VENN_DIAMETER_RATIO_LARGE: f32 = 0.56;
const VENN_MIN_DIAMETER_PT: f32 = 60.0;
const VENN_MAX_DIAMETER_PT: f32 = 220.0;
const VENN_OFFSET_RATIO_SMALL: f32 = 0.30;
const VENN_OFFSET_RATIO_LARGE: f32 = 0.28;
const VENN_FILL_OPACITY: f32 = 0.70;
const VENN_TEXT_SHIFT_RATIO: f32 = 0.19;

const CONVERGING_LEFT_WIDTH_RATIO: f32 = 0.52;
const CONVERGING_TARGET_HEIGHT_RATIO: f32 = 0.62;
const CONVERGING_TARGET_MIN_HEIGHT_PT: f32 = 56.0;

const TARGET_RING_BASE_FRAC: f32 = 0.34;
const TARGET_RING_SCALE_FRAC: f32 = 0.66;
const TARGET_RING_CENTER_OFFSET_RATIO: f32 = 0.34;

const EQUATION_OP_DIAMETER_RATIO: f32 = 0.32;
const EQUATION_OP_MIN_D_PT: f32 = 22.0;
const EQUATION_OP_MAX_D_PT: f32 = 34.0;

pub(super) fn layout_venn(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    if !(2..=5).contains(&n) {
        b.diagnostics.push(SmartArtLint {
            is_error: false,
            message: format!("Venn diagram works best with 2–5 items, got {n}"),
        });
    }
    let cx = w * 0.5;
    let cy = h * 0.5;
    let d_ratio = if n <= 2 {
        VENN_DIAMETER_RATIO_SMALL
    } else {
        VENN_DIAMETER_RATIO_LARGE
    };
    let d = (w.min(h) * d_ratio).clamp(VENN_MIN_DIAMETER_PT, VENN_MAX_DIAMETER_PT);
    let offset = d * if n <= 2 {
        VENN_OFFSET_RATIO_SMALL
    } else {
        VENN_OFFSET_RATIO_LARGE
    };

    for (i, item) in b.spec.items.iter().enumerate() {
        let (ux, uy) = if n == 1 {
            (0.0f32, 0.0f32)
        } else if n == 2 {
            (if i == 0 { -1.0 } else { 1.0 }, 0.0)
        } else {
            let angle = -PI * 0.5 + (i as f32) * (2.0 * PI / (n as f32));
            (angle.cos(), angle.sin())
        };
        let nx = cx + offset * ux;
        let ny = cy + offset * uy;
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Venn {}", i + 1),
            geom: DiagramGeom::Ellipse,
            x: nx - d * 0.5,
            y: ny - d * 0.5,
            w: d,
            h: d,
            fill,
            fill_opacity: VENN_FILL_OPACITY,
            stroke: b.item_stroke(item, i, n, Some((Color::WHITE, 1.5))),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if n >= 2
            && let Some(last) = b.shapes.last_mut()
        {
            let shift = d * VENN_TEXT_SHIFT_RATIO;
            last.text_offset_x = ux * shift;
            last.text_offset_y = uy * shift;
        }
        if let Some(last) = b.shapes.last_mut() {
            last.href = item.href.clone();
        }
    }
}

pub(super) fn layout_converging(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let (inputs, target): (&[SmartArtItem], Option<&SmartArtItem>) = if n >= 2 {
        (&b.spec.items[..n - 1], Some(&b.spec.items[n - 1]))
    } else {
        (&b.spec.items[..], None)
    };

    let arrow_gap = b.gap(34.0).max(20.0);
    let left_w = if target.is_some() {
        (w - arrow_gap) * CONVERGING_LEFT_WIDTH_RATIO
    } else {
        w
    };
    let right_w = (w - left_w - arrow_gap).max(60.0);
    let v_gap = b.gap(10.0);
    let in_count = inputs.len().max(1);
    let row_h = (h - v_gap * (in_count.saturating_sub(1) as f32)) / (in_count as f32);
    let arrow_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(111, 111, 111));

    let right_x = left_w + arrow_gap;
    let target_cy = h * 0.5;

    for (i, item) in inputs.iter().enumerate() {
        let y = (i as f32) * (row_h + v_gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Input {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x: 0.0,
            y,
            w: left_w,
            h: row_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, None),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Left,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);
        if target.is_some() {
            b.push_connector(
                vec![(left_w + 2.0, y + row_h * 0.5), (right_x - 3.0, target_cy)],
                arrow_color,
                1.75,
                ConnectorEnd::Arrow,
            );
        }
    }

    if let Some(tgt) = target {
        push_converging_outcome(b, tgt, (right_x, right_w, h), inputs.len(), n);
    }
}

fn push_converging_outcome(
    b: &mut LayoutBuilder<'_>,
    tgt: &SmartArtItem,
    (right_x, right_w, h): (f32, f32, f32),
    idx: usize,
    total: usize,
) {
    let tgt_h = (h * CONVERGING_TARGET_HEIGHT_RATIO).max(CONVERGING_TARGET_MIN_HEIGHT_PT);
    let tgt_y = (h - tgt_h) * 0.5;
    let fill = b.item_fill(tgt, idx, total);
    let tc = tgt.text_color.unwrap_or_else(|| contrasting_text(fill));
    b.push_shape(ShapeSpec {
        name: "Outcome".to_string(),
        geom: DiagramGeom::RoundRect {
            radius_pt: b.radius(tgt),
        },
        x: right_x,
        y: tgt_y,
        w: right_w,
        h: tgt_h,
        fill,
        fill_opacity: 1.0,
        stroke: b.item_stroke(tgt, idx, total, None),
        title: tgt.title.clone(),
        body: item_body_with_children(tgt),
        text_color: tc,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    b.attach_item_extras(tgt, true);
}

pub(super) fn layout_target(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let max_d = w.min(h).max(60.0);
    let cx = w * 0.5;
    let cy = h * 0.5;
    // Draw outer-to-inner concentric rings (anchored slightly toward bottom so top bands hold labels)
    for (i, item) in b.spec.items.iter().enumerate() {
        let frac = ((n - i) as f32) / (n as f32);
        let d = max_d * (TARGET_RING_BASE_FRAC + TARGET_RING_SCALE_FRAC * frac).min(1.0);
        let ring_cy = cy + (max_d - d) * TARGET_RING_CENTER_OFFSET_RATIO;
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let is_bullseye = i + 1 == n;
        b.push_shape(ShapeSpec {
            name: format!("Ring {}", i + 1),
            geom: DiagramGeom::Ellipse,
            x: cx - d * 0.5,
            y: ring_cy - d * 0.5,
            w: d,
            h: d,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, Some((Color::WHITE, 1.5))),
            title: item.title.clone(),
            body: if is_bullseye {
                item.body.clone()
            } else {
                Vec::new()
            },
            text_color: tc,
            h_align: HAlign::Center,
            v_align: if is_bullseye {
                VAlign::Middle
            } else {
                VAlign::Top
            },
        });
        b.bind_item(item);
        if !is_bullseye && let Some(last) = b.shapes.last_mut() {
            last.pad_y = 6.0;
        }
        if let Some(last) = b.shapes.last_mut() {
            last.href = item.href.clone();
        }
    }
}

pub(super) fn layout_equation(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let op_count = n.saturating_sub(1);
    let op_d = (h * EQUATION_OP_DIAMETER_RATIO).clamp(EQUATION_OP_MIN_D_PT, EQUATION_OP_MAX_D_PT);
    let op_gap = b.gap(8.0);
    let total_op_w = (op_count as f32) * (op_d + op_gap * 2.0);
    let box_w = ((w - total_op_w) / (n as f32)).max(44.0);
    let op_bg = b
        .theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(235, 238, 245));
    let op_tc = b
        .theme
        .resolve_color("primary")
        .unwrap_or(Color::DEFAULT_PRIMARY);

    let mut cur_x = 0.0;
    for (i, item) in b.spec.items.iter().enumerate() {
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Term {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x: cur_x,
            y: 0.0,
            w: box_w,
            h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, None),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);
        cur_x += box_w;

        if i + 1 < n {
            let sym = if i + 2 == n { "=" } else { "+" };
            let ox = cur_x + op_gap;
            let oy = (h - op_d) * 0.5;
            b.push_shape(ShapeSpec {
                name: format!("Op {}", i + 1),
                geom: DiagramGeom::Ellipse,
                x: ox,
                y: oy,
                w: op_d,
                h: op_d,
                fill: op_bg,
                fill_opacity: 1.0,
                stroke: Some((op_tc, 1.5)),
                title: vec![RichSpan::plain(sym)],
                body: Vec::new(),
                text_color: op_tc,
                h_align: HAlign::Center,
                v_align: VAlign::Middle,
            });
            if let Some(op_sh) = b.shapes.last_mut() {
                op_sh.is_chrome = true;
                op_sh.pad_x = 2.0;
                op_sh.pad_y = 2.0;
            }
            cur_x += op_d + op_gap * 2.0;
        }
    }
}
