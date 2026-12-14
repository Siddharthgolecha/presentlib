use presentlib_ir::{Color, HAlign, VAlign};

use super::builder::{ConnectorEnd, LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::contrasting_text;

const CHEVRON_OVERLAP_RATIO: f32 = 0.08;
const CHEVRON_MAX_OVERLAP_PT: f32 = 14.0;

const STEPS_TOTAL_RISE_RATIO: f32 = 0.30;
const STEPS_MIN_CARD_HEIGHT_RATIO: f32 = 0.52;

const TIMELINE_CARD_WIDTH_FACTOR: f32 = 1.15;
const TIMELINE_CARD_MIN_WIDTH_PT: f32 = 72.0;
const TIMELINE_CARD_MAX_WIDTH_RATIO: f32 = 1.4;
const TIMELINE_CARD_HEIGHT_RATIO: f32 = 0.36;
const TIMELINE_CARD_MIN_HEIGHT_PT: f32 = 36.0;
const TIMELINE_CARD_MAX_HEIGHT_PT: f32 = 82.0;

pub(super) fn layout_chevron(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(4.0);
    let overlap = if n > 1 {
        (w / n as f32 * CHEVRON_OVERLAP_RATIO).min(CHEVRON_MAX_OVERLAP_PT)
    } else {
        0.0
    };
    let step_w = (w + overlap * (n.saturating_sub(1) as f32) - gap * (n.saturating_sub(1) as f32))
        / (n as f32);

    for (i, item) in b.spec.items.iter().enumerate() {
        let x = (i as f32) * (step_w - overlap + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let stroke = b.item_stroke(item, i, n, Some((Color::WHITE, 1.0)));
        let geom = if i == 0 {
            DiagramGeom::HomePlate
        } else {
            DiagramGeom::Chevron
        };
        b.push_shape(ShapeSpec {
            name: format!("Step {}", i + 1),
            geom,
            x,
            y: 0.0,
            w: step_w,
            h,
            fill,
            fill_opacity: 1.0,
            stroke,
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);
    }
}

pub(super) fn layout_arrow_process(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let arrow_gap = b.gap(22.0).max(14.0);
    let box_w = (w - arrow_gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let arrow_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(111, 111, 111));

    for (i, item) in b.spec.items.iter().enumerate() {
        let x = (i as f32) * (box_w + arrow_gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let stroke = b.item_stroke(item, i, n, None);
        b.push_shape(ShapeSpec {
            name: format!("Process {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x,
            y: 0.0,
            w: box_w,
            h,
            fill,
            fill_opacity: 1.0,
            stroke,
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);
        if i + 1 < n {
            let x1 = x + box_w + 3.0;
            let x2 = x + box_w + arrow_gap - 3.0;
            let mid_y = h * 0.5;
            b.push_connector(
                vec![(x1, mid_y), (x2, mid_y)],
                arrow_color,
                2.0,
                ConnectorEnd::Arrow,
            );
        }
    }
}

pub(super) fn layout_steps(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(14.0);
    let box_w = (w - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let rise = if n > 1 {
        (h * STEPS_TOTAL_RISE_RATIO) / ((n - 1) as f32)
    } else {
        0.0
    };
    let card_h = (h - rise * ((n - 1) as f32)).max(h * STEPS_MIN_CARD_HEIGHT_RATIO);
    let arrow_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(111, 111, 111));

    for (i, item) in b.spec.items.iter().enumerate() {
        let x = (i as f32) * (box_w + gap);
        let y = (h - card_h) - (i as f32) * rise;
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let stroke = b.item_stroke(item, i, n, None);
        b.push_shape(ShapeSpec {
            name: format!("Step {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x,
            y,
            w: box_w,
            h: card_h,
            fill,
            fill_opacity: 1.0,
            stroke,
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Left,
            v_align: VAlign::Top,
        });
        b.attach_item_extras(item, true);
        if i + 1 < n {
            let next_y = (h - card_h) - ((i + 1) as f32) * rise;
            b.push_connector(
                vec![
                    (x + box_w + 2.0, y + card_h * 0.5),
                    (x + box_w + gap - 2.0, next_y + card_h * 0.5),
                ],
                arrow_color,
                1.75,
                ConnectorEnd::Arrow,
            );
        }
    }
}

pub(super) fn layout_timeline(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let spine_y = h * 0.5;
    let spine_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(120, 120, 120));

    // Horizontal spine with arrowhead
    b.push_connector(
        vec![(4.0, spine_y), (w - 4.0, spine_y)],
        spine_color,
        2.5,
        ConnectorEnd::Arrow,
    );

    let step_x = (w - 32.0) / (n as f32);
    let max_w = ((w / n as f32) * TIMELINE_CARD_MAX_WIDTH_RATIO).max(20.0);
    let min_w = TIMELINE_CARD_MIN_WIDTH_PT.min(max_w);
    let card_w = (step_x * TIMELINE_CARD_WIDTH_FACTOR)
        .clamp(min_w, max_w)
        .min((w - 16.0).max(20.0));
    let card_h = (h * TIMELINE_CARD_HEIGHT_RATIO)
        .clamp(TIMELINE_CARD_MIN_HEIGHT_PT, TIMELINE_CARD_MAX_HEIGHT_PT);
    let dot_r = 7.0;

    for (i, item) in b.spec.items.iter().enumerate() {
        let cx = 16.0 + step_x * (i as f32 + 0.5);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let above = i % 2 == 0;
        let card_x = (cx - card_w * 0.5).clamp(2.0, (w - card_w - 2.0).max(2.0));
        let card_y = if above {
            (spine_y - dot_r - 12.0 - card_h).max(2.0)
        } else {
            (spine_y + dot_r + 12.0).min((h - card_h - 2.0).max(spine_y + dot_r + 4.0))
        };

        // Vertical stem from spine to card
        let stem_end_y = if above { card_y + card_h } else { card_y };
        b.push_connector(
            vec![(cx, spine_y), (cx, stem_end_y)],
            fill,
            1.75,
            ConnectorEnd::Plain,
        );

        // Milestone dot on spine (chrome)
        push_timeline_milestone_dot(b, i, (cx, spine_y), dot_r, fill);

        // Milestone card
        b.push_shape(ShapeSpec {
            name: format!("Event {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x: card_x,
            y: card_y,
            w: card_w,
            h: card_h,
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
    }
}

fn push_timeline_milestone_dot(
    b: &mut LayoutBuilder<'_>,
    i: usize,
    (cx, spine_y): (f32, f32),
    dot_r: f32,
    fill: Color,
) {
    b.push_shape(ShapeSpec {
        name: format!("Milestone {}", i + 1),
        geom: DiagramGeom::Ellipse,
        x: cx - dot_r,
        y: spine_y - dot_r,
        w: dot_r * 2.0,
        h: dot_r * 2.0,
        fill,
        fill_opacity: 1.0,
        stroke: Some((Color::WHITE, 2.0)),
        title: Vec::new(),
        body: Vec::new(),
        text_color: Color::WHITE,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    if let Some(dot) = b.shapes.last_mut() {
        dot.is_chrome = true;
    }
}
