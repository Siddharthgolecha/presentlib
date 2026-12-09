use presentlib_ir::{Color, HAlign, VAlign};

use super::builder::{LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::{contrasting_text, tint_color};

const HORIZ_LIST_HEADER_HEIGHT_RATIO: f32 = 0.26;
const HORIZ_LIST_HEADER_MIN_H_PT: f32 = 28.0;
const HORIZ_LIST_HEADER_MAX_H_PT: f32 = 52.0;

const ACCENT_LIST_TITLE_WIDTH_RATIO: f32 = 0.30;
const ACCENT_LIST_TITLE_MIN_W_PT: f32 = 80.0;
const ACCENT_LIST_TITLE_MAX_W_PT: f32 = 220.0;
const ACCENT_LIST_DETAIL_FILL_TINT: f32 = 0.86;
const ACCENT_LIST_DETAIL_STROKE_TINT: f32 = 0.55;

pub(super) fn layout_horizontal_list(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(12.0);
    let col_w = (w - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let hdr_h = (h * HORIZ_LIST_HEADER_HEIGHT_RATIO)
        .clamp(HORIZ_LIST_HEADER_MIN_H_PT, HORIZ_LIST_HEADER_MAX_H_PT);
    let body_gap = 4.0;
    let body_h = (h - hdr_h - body_gap).max(20.0);
    let surface = b
        .theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(244, 244, 244));
    let border = b
        .theme
        .resolve_color("border")
        .unwrap_or(Color::rgb(218, 218, 218));
    let body_tc = b.style.text_color;

    for (i, item) in b.spec.items.iter().enumerate() {
        let x = (i as f32) * (col_w + gap);
        let fill = b.item_fill(item, i, n);
        let hdr_tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let r = b.radius(item);

        b.push_shape(ShapeSpec {
            name: format!("List Header {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x,
            y: 0.0,
            w: col_w,
            h: hdr_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, None),
            title: item.title.clone(),
            body: Vec::new(),
            text_color: hdr_tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);

        let body_paras = item_body_with_children(item);
        b.push_shape(ShapeSpec {
            name: format!("List Body {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x,
            y: hdr_h + body_gap,
            w: col_w,
            h: body_h,
            fill: surface,
            fill_opacity: 1.0,
            stroke: Some((border, 1.0)),
            title: Vec::new(),
            body: body_paras,
            text_color: body_tc,
            h_align: HAlign::Left,
            v_align: VAlign::Top,
        });
        if let Some(card) = b.shapes.last_mut() {
            card.is_chrome = true;
        }
    }
}

pub(super) fn layout_vertical_list(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(8.0);
    let row_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (row_h + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Item {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(item),
            },
            x: 0.0,
            y,
            w,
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
    }
}

pub(super) fn layout_accent_list(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(8.0);
    let row_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let left_w = (w * ACCENT_LIST_TITLE_WIDTH_RATIO)
        .clamp(ACCENT_LIST_TITLE_MIN_W_PT, ACCENT_LIST_TITLE_MAX_W_PT);
    let h_gap = 6.0;
    let right_w = (w - left_w - h_gap).max(60.0);
    let body_tc = b.style.text_color;

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (row_h + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let r = b.radius(item);

        b.push_shape(ShapeSpec {
            name: format!("Accent Title {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x: 0.0,
            y,
            w: left_w,
            h: row_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, None),
            title: item.title.clone(),
            body: Vec::new(),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(item, true);

        let soft = tint_color(fill, ACCENT_LIST_DETAIL_FILL_TINT);
        b.push_shape(ShapeSpec {
            name: format!("Accent Detail {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x: left_w + h_gap,
            y,
            w: right_w,
            h: row_h,
            fill: soft,
            fill_opacity: 1.0,
            stroke: Some((tint_color(fill, ACCENT_LIST_DETAIL_STROKE_TINT), 1.0)),
            title: Vec::new(),
            body: item_body_with_children(item),
            text_color: body_tc,
            h_align: HAlign::Left,
            v_align: VAlign::Middle,
        });
        if let Some(card) = b.shapes.last_mut() {
            card.is_chrome = true;
        }
    }
}
