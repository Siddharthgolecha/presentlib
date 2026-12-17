use presentlib_ir::{Color, HAlign, VAlign};

use super::builder::{LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::contrasting_text;

const PYRAMID_MAX_INSET_RATIO: f32 = 0.45;
const PYRAMID_APEX_TEXT_OFFSET_RATIO: f32 = 0.14;
const FUNNEL_MIN_WIDTH_FRACTION: f32 = 0.36;
const FUNNEL_MAX_INSET_RATIO: f32 = 0.42;

pub(super) fn layout_pyramid(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    if n > 6 {
        b.diagnostics.push(SmartArtLint {
            is_error: false,
            message: format!("Pyramid layout works best with 2–6 levels, got {n}"),
        });
    }
    let gap = b.gap(5.0);
    let level_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (level_h + gap);
        let top_frac = (i as f32) / (n as f32);
        let bot_frac = ((i + 1) as f32) / (n as f32);
        let bot_w = w * bot_frac;
        let top_w = w * top_frac;
        let x = (w - bot_w) * 0.5;
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let geom = if i == 0 {
            DiagramGeom::Triangle
        } else {
            let inset_ratio =
                ((bot_w - top_w) * 0.5 / bot_w.max(1.0)).clamp(0.0, PYRAMID_MAX_INSET_RATIO);
            DiagramGeom::Trapezoid {
                top_inset_ratio: inset_ratio,
            }
        };
        b.push_shape(ShapeSpec {
            name: format!("Level {}", i + 1),
            geom,
            x,
            y,
            w: bot_w,
            h: level_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, Some((Color::WHITE, 1.0))),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if i == 0
            && let Some(last) = b.shapes.last_mut()
        {
            last.text_offset_y = level_h * PYRAMID_APEX_TEXT_OFFSET_RATIO;
        }
        if let Some(last) = b.shapes.last_mut() {
            last.href = item.href.clone();
        }
    }
}

pub(super) fn layout_inverted_pyramid(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    if n > 6 {
        b.diagnostics.push(SmartArtLint {
            is_error: false,
            message: format!("Inverted Pyramid works best with 2–6 levels, got {n}"),
        });
    }
    let gap = b.gap(5.0);
    let level_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (level_h + gap);
        let top_frac = ((n - i) as f32) / (n as f32);
        let bot_frac = ((n - i - 1) as f32) / (n as f32);
        let top_w = w * top_frac;
        let bot_w = w * bot_frac;
        let x = (w - top_w) * 0.5;
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let geom = if i + 1 == n {
            DiagramGeom::InvertedTriangle
        } else {
            let inset_ratio =
                ((top_w - bot_w) * 0.5 / top_w.max(1.0)).clamp(0.0, PYRAMID_MAX_INSET_RATIO);
            DiagramGeom::InvertedTrapezoid {
                bottom_inset_ratio: inset_ratio,
            }
        };
        b.push_shape(ShapeSpec {
            name: format!("Level {}", i + 1),
            geom,
            x,
            y,
            w: top_w,
            h: level_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, Some((Color::WHITE, 1.0))),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if i + 1 == n
            && let Some(last) = b.shapes.last_mut()
        {
            last.text_offset_y = -level_h * PYRAMID_APEX_TEXT_OFFSET_RATIO;
        }
        if let Some(last) = b.shapes.last_mut() {
            last.href = item.href.clone();
        }
    }
}

pub(super) fn layout_funnel(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(5.0);
    let level_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    // Taper from 100% width at top down to 36% width at the funnel spout (never pinching to 0)
    let min_frac = FUNNEL_MIN_WIDTH_FRACTION;

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (level_h + gap);
        let t0 = (i as f32) / (n as f32);
        let t1 = ((i + 1) as f32) / (n as f32);
        let top_w = w * (1.0 - (1.0 - min_frac) * t0);
        let bot_w = w * (1.0 - (1.0 - min_frac) * t1);
        let x = (w - top_w) * 0.5;
        let inset_ratio =
            ((top_w - bot_w) * 0.5 / top_w.max(1.0)).clamp(0.0, FUNNEL_MAX_INSET_RATIO);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Stage {}", i + 1),
            geom: DiagramGeom::InvertedTrapezoid {
                bottom_inset_ratio: inset_ratio,
            },
            x,
            y,
            w: top_w,
            h: level_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, Some((Color::WHITE, 1.0))),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if let Some(last) = b.shapes.last_mut() {
            last.href = item.href.clone();
        }
    }
}
