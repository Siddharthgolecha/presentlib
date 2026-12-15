use presentlib_ir::{Color, HAlign, VAlign};

use super::builder::{LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::{contrasting_text, tint_color};

const STRIP_IMAGE_WIDTH_RATIO: f32 = 0.34;
const STRIP_IMAGE_MIN_WIDTH_PT: f32 = 60.0;
const STRIP_IMAGE_MAX_WIDTH_PT: f32 = 220.0;
const STRIP_IMAGE_FILL_TINT: f32 = 0.78;

const CAPTION_PHOTO_HEIGHT_RATIO: f32 = 0.60;
const CAPTION_PHOTO_MIN_HEIGHT_PT: f32 = 40.0;
const CAPTION_PHOTO_FILL_TINT: f32 = 0.80;

const ACCENT_AVATAR_MIN_D_PT: f32 = 28.0;
const ACCENT_AVATAR_MAX_D_PT: f32 = 64.0;
const ACCENT_BAR_INDENT_RATIO: f32 = 0.55;
const ACCENT_AVATAR_FILL_TINT: f32 = 0.72;

pub(super) fn layout_picture_strips(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(10.0);
    let row_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let img_w =
        (w * STRIP_IMAGE_WIDTH_RATIO).clamp(STRIP_IMAGE_MIN_WIDTH_PT, STRIP_IMAGE_MAX_WIDTH_PT);
    let h_gap = 8.0;
    let text_w = (w - img_w - h_gap).max(60.0);

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (row_h + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let r = b.radius(item);

        // Picture tile on the left
        b.push_shape(ShapeSpec {
            name: format!("Picture {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x: 0.0,
            y,
            w: img_w,
            h: row_h,
            fill: tint_color(fill, STRIP_IMAGE_FILL_TINT),
            fill_opacity: 1.0,
            stroke: Some((fill, 1.0)),
            title: Vec::new(),
            body: Vec::new(),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.is_chrome = true;
            if let Some(ref src) = item.image {
                sh.image = Some(DiagramImage {
                    src: src.clone(),
                    x: 0.0,
                    y,
                    w: img_w,
                    h: row_h,
                    circular: false,
                    radius_pt: r,
                });
            }
        }

        // Caption strip on the right
        b.push_shape(ShapeSpec {
            name: format!("Strip {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x: img_w + h_gap,
            y,
            w: text_w,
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
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.href = item.href.clone();
        }
    }
}

pub(super) fn layout_captioned_pictures(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(12.0);
    let card_w = (w - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let img_h = (h * CAPTION_PHOTO_HEIGHT_RATIO).max(CAPTION_PHOTO_MIN_HEIGHT_PT);
    let cap_gap = 4.0;
    let cap_h = (h - img_h - cap_gap).max(28.0);

    for (i, item) in b.spec.items.iter().enumerate() {
        let x = (i as f32) * (card_w + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let r = b.radius(item);

        // Top photo frame
        b.push_shape(ShapeSpec {
            name: format!("Photo {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x,
            y: 0.0,
            w: card_w,
            h: img_h,
            fill: tint_color(fill, CAPTION_PHOTO_FILL_TINT),
            fill_opacity: 1.0,
            stroke: Some((fill, 1.0)),
            title: Vec::new(),
            body: Vec::new(),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.is_chrome = true;
            if let Some(ref src) = item.image {
                sh.image = Some(DiagramImage {
                    src: src.clone(),
                    x,
                    y: 0.0,
                    w: card_w,
                    h: img_h,
                    circular: false,
                    radius_pt: r,
                });
            }
        }

        // Bottom caption panel
        b.push_shape(ShapeSpec {
            name: format!("Caption {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x,
            y: img_h + cap_gap,
            w: card_w,
            h: cap_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(item, i, n, None),
            title: item.title.clone(),
            body: item_body_with_children(item),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.href = item.href.clone();
        }
    }
}

pub(super) fn layout_picture_accent(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let gap = b.gap(10.0);
    let row_h = (h - gap * (n.saturating_sub(1) as f32)) / (n as f32);
    let avatar_d = row_h.clamp(ACCENT_AVATAR_MIN_D_PT, ACCENT_AVATAR_MAX_D_PT);
    let bar_x = avatar_d * ACCENT_BAR_INDENT_RATIO;
    let bar_w = (w - bar_x).max(60.0);

    for (i, item) in b.spec.items.iter().enumerate() {
        let y = (i as f32) * (row_h + gap);
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        let r = b.radius(item);

        // Background bar
        b.push_shape(ShapeSpec {
            name: format!("Accent Bar {}", i + 1),
            geom: DiagramGeom::RoundRect { radius_pt: r },
            x: bar_x,
            y,
            w: bar_w,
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
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.pad_x = avatar_d * ACCENT_BAR_INDENT_RATIO + 10.0;
            sh.href = item.href.clone();
        }

        // Overlapping circular photo badge on the left
        let ay = y + (row_h - avatar_d) * 0.5;
        b.push_shape(ShapeSpec {
            name: format!("Avatar {}", i + 1),
            geom: DiagramGeom::Ellipse,
            x: 0.0,
            y: ay,
            w: avatar_d,
            h: avatar_d,
            fill: tint_color(fill, ACCENT_AVATAR_FILL_TINT),
            fill_opacity: 1.0,
            stroke: Some((Color::WHITE, 2.0)),
            title: Vec::new(),
            body: Vec::new(),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.bind_item(item);
        if let Some(sh) = b.shapes.last_mut() {
            sh.is_chrome = true;
            if let Some(ref src) = item.image {
                sh.image = Some(DiagramImage {
                    src: src.clone(),
                    x: 0.0,
                    y: ay,
                    w: avatar_d,
                    h: avatar_d,
                    circular: true,
                    radius_pt: avatar_d * 0.5,
                });
            }
        }
    }
}
