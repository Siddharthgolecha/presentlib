use std::f32::consts::PI;

use presentlib_ir::{Color, HAlign, SmartArtItem, VAlign};

use super::builder::{ConnectorEnd, LayoutBuilder, ShapeSpec, item_body_with_children};
use super::types::*;
use crate::contrasting_text;

const CYCLE_NODE_WIDTH_RATIO: f32 = 0.26;
const CYCLE_NODE_WIDTH_MIN_PT: f32 = 64.0;
const CYCLE_NODE_WIDTH_MAX_PT: f32 = 150.0;
const CYCLE_NODE_HEIGHT_RATIO: f32 = 0.24;
const CYCLE_NODE_HEIGHT_MIN_PT: f32 = 40.0;
const CYCLE_NODE_HEIGHT_MAX_PT: f32 = 76.0;
const CYCLE_CORNER_RADIUS_RATIO: f32 = 0.35;
const CYCLE_MAX_CORNER_RADIUS_PT: f32 = 18.0;
const CYCLE_ARROW_TRIM_MAX_RATIO: f32 = 0.44;

const RADIAL_HUB_DIAMETER_RATIO: f32 = 0.34;
const RADIAL_HUB_MIN_D_PT: f32 = 64.0;
const RADIAL_HUB_MAX_D_PT: f32 = 120.0;
const RADIAL_SPOKE_WIDTH_RATIO: f32 = 0.24;
const RADIAL_SPOKE_WIDTH_MIN_PT: f32 = 64.0;
const RADIAL_SPOKE_WIDTH_MAX_PT: f32 = 140.0;
const RADIAL_SPOKE_HEIGHT_RATIO: f32 = 0.22;
const RADIAL_SPOKE_HEIGHT_MIN_PT: f32 = 38.0;
const RADIAL_SPOKE_HEIGHT_MAX_PT: f32 = 72.0;
const RADIAL_SPOKE_RX_FACTOR: f32 = 0.7;
const RADIAL_SPOKE_RY_FACTOR: f32 = 0.65;

pub(super) fn layout_cycle(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let n = b.spec.items.len();
    let cx = w * 0.5;
    let cy = h * 0.5;
    let node_w =
        (w * CYCLE_NODE_WIDTH_RATIO).clamp(CYCLE_NODE_WIDTH_MIN_PT, CYCLE_NODE_WIDTH_MAX_PT);
    let node_h =
        (h * CYCLE_NODE_HEIGHT_RATIO).clamp(CYCLE_NODE_HEIGHT_MIN_PT, CYCLE_NODE_HEIGHT_MAX_PT);
    let rx = ((w - node_w) * 0.5 - 4.0).max(20.0);
    let ry = ((h - node_h) * 0.5 - 4.0).max(20.0);
    let arrow_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(111, 111, 111));

    let mut centers = Vec::with_capacity(n);
    for (i, item) in b.spec.items.iter().enumerate() {
        let angle = -PI * 0.5 + (i as f32) * (2.0 * PI / (n as f32));
        let nx = cx + rx * angle.cos();
        let ny = cy + ry * angle.sin();
        centers.push((nx, ny));
        let fill = b.item_fill(item, i, n);
        let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Cycle {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: (node_h * CYCLE_CORNER_RADIUS_RATIO).min(CYCLE_MAX_CORNER_RADIUS_PT),
            },
            x: nx - node_w * 0.5,
            y: ny - node_h * 0.5,
            w: node_w,
            h: node_h,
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

    if n >= 2 {
        push_cycle_arrows(b, &centers, node_w, node_h, arrow_color);
    }
}

fn push_cycle_arrows(
    b: &mut LayoutBuilder<'_>,
    centers: &[(f32, f32)],
    node_w: f32,
    node_h: f32,
    arrow_color: Color,
) {
    let n = centers.len();
    for i in 0..n {
        let (x1, y1) = centers[i];
        let (x2, y2) = centers[(i + 1) % n];
        let dx = x2 - x1;
        let dy = y2 - y1;
        let dist = (dx * dx + dy * dy).sqrt().max(1.0);
        let ux = dx / dist;
        let uy = dy / dist;
        let tx = if ux.abs() > 1e-4 {
            (node_w * 0.5) / ux.abs()
        } else {
            f32::INFINITY
        };
        let ty = if uy.abs() > 1e-4 {
            (node_h * 0.5) / uy.abs()
        } else {
            f32::INFINITY
        };
        let trim = (tx.min(ty) + 4.0).min(dist * CYCLE_ARROW_TRIM_MAX_RATIO);
        b.push_connector(
            vec![
                (x1 + ux * trim, y1 + uy * trim),
                (x2 - ux * trim, y2 - uy * trim),
            ],
            arrow_color,
            1.75,
            ConnectorEnd::Arrow,
        );
    }
}

pub(super) fn layout_radial(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let hub = &b.spec.items[0];
    let spokes: Vec<&SmartArtItem> = if !hub.children.is_empty() {
        hub.children.iter().collect()
    } else {
        b.spec.items.iter().skip(1).collect()
    };
    let total = 1 + spokes.len();

    let hub_d =
        (w.min(h) * RADIAL_HUB_DIAMETER_RATIO).clamp(RADIAL_HUB_MIN_D_PT, RADIAL_HUB_MAX_D_PT);
    let spoke_w =
        (w * RADIAL_SPOKE_WIDTH_RATIO).clamp(RADIAL_SPOKE_WIDTH_MIN_PT, RADIAL_SPOKE_WIDTH_MAX_PT);
    let spoke_h = (h * RADIAL_SPOKE_HEIGHT_RATIO)
        .clamp(RADIAL_SPOKE_HEIGHT_MIN_PT, RADIAL_SPOKE_HEIGHT_MAX_PT);
    let rx = ((w - spoke_w) * 0.5 - 4.0).max(hub_d * RADIAL_SPOKE_RX_FACTOR);
    let ry = ((h - spoke_h) * 0.5 - 4.0).max(hub_d * RADIAL_SPOKE_RY_FACTOR);
    let conn_color = b
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(120, 120, 120));

    let m = spokes.len();
    for i in 0..m {
        let angle = -PI * 0.5 + (i as f32) * (2.0 * PI / (m as f32));
        let sx = cx + rx * angle.cos();
        let sy = cy + ry * angle.sin();
        b.push_connector(
            vec![(cx, cy), (sx, sy)],
            conn_color,
            1.5,
            ConnectorEnd::Plain,
        );
    }

    let hub_fill = b.item_fill(hub, 0, total);
    let hub_tc = hub.text_color.unwrap_or_else(|| contrasting_text(hub_fill));
    b.push_shape(ShapeSpec {
        name: "Hub".to_string(),
        geom: DiagramGeom::Ellipse,
        x: cx - hub_d * 0.5,
        y: cy - hub_d * 0.5,
        w: hub_d,
        h: hub_d,
        fill: hub_fill,
        fill_opacity: 1.0,
        stroke: b.item_stroke(hub, 0, total, Some((Color::WHITE, 2.0))),
        title: hub.title.clone(),
        body: hub.body.clone(),
        text_color: hub_tc,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    b.bind_item(hub);

    push_radial_spokes(
        b,
        &spokes,
        RadialRing {
            cx,
            cy,
            rx,
            ry,
            spoke_w,
            spoke_h,
            total,
        },
    );
}

#[derive(Clone, Copy)]
struct RadialRing {
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    spoke_w: f32,
    spoke_h: f32,
    total: usize,
}

fn push_radial_spokes(b: &mut LayoutBuilder<'_>, spokes: &[&SmartArtItem], ring: RadialRing) {
    let m = spokes.len();
    for (i, sp) in spokes.iter().enumerate() {
        let angle = -PI * 0.5 + (i as f32) * (2.0 * PI / (m as f32));
        let sx = ring.cx + ring.rx * angle.cos();
        let sy = ring.cy + ring.ry * angle.sin();
        let fill = b.item_fill(sp, i + 1, ring.total);
        let tc = sp.text_color.unwrap_or_else(|| contrasting_text(fill));
        b.push_shape(ShapeSpec {
            name: format!("Spoke {}", i + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(sp),
            },
            x: sx - ring.spoke_w * 0.5,
            y: sy - ring.spoke_h * 0.5,
            w: ring.spoke_w,
            h: ring.spoke_h,
            fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(sp, i + 1, ring.total, None),
            title: sp.title.clone(),
            body: item_body_with_children(sp),
            text_color: tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(sp, true);
    }
}
