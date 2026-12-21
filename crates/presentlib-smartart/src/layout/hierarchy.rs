use presentlib_ir::{Color, HAlign, SmartArtItem, SmartArtRole, VAlign};

use super::builder::{ConnectorEnd, LayoutBuilder, ShapeSpec};
use super::types::*;
use crate::{contrasting_text, tint_color};

pub(super) fn regular_children(item: &SmartArtItem) -> Vec<&SmartArtItem> {
    item.children
        .iter()
        .filter(|c| c.role != SmartArtRole::Assistant)
        .collect()
}

pub(super) fn assistant_children(item: &SmartArtItem) -> Vec<&SmartArtItem> {
    item.children
        .iter()
        .filter(|c| c.role == SmartArtRole::Assistant)
        .collect()
}

pub(super) fn subtree_leaves(item: &SmartArtItem) -> usize {
    subtree_leaves_at(item, 0)
}

fn subtree_leaves_at(item: &SmartArtItem, depth: usize) -> usize {
    let regs = regular_children(item);
    if regs.is_empty() || depth >= crate::MAX_SMARTART_DEPTH {
        1
    } else {
        regs.iter().map(|c| subtree_leaves_at(c, depth + 1)).sum()
    }
}

pub(super) fn tree_depth(items: &[SmartArtItem]) -> usize {
    tree_depth_at(items, 0)
}

fn tree_depth_at(items: &[SmartArtItem], depth: usize) -> usize {
    if depth >= crate::MAX_SMARTART_DEPTH {
        return 0;
    }
    items
        .iter()
        .map(|it| {
            let regs = regular_children(it);
            let child_d = regs
                .iter()
                .map(|c| tree_depth_at(std::slice::from_ref(*c), depth + 1))
                .max()
                .unwrap_or(0);
            1 + child_d
        })
        .max()
        .unwrap_or(0)
}

pub(super) fn has_any_assistants(items: &[SmartArtItem]) -> bool {
    has_any_assistants_at(items, 0)
}

fn has_any_assistants_at(items: &[SmartArtItem], depth: usize) -> bool {
    if depth >= crate::MAX_SMARTART_DEPTH {
        return false;
    }
    items.iter().any(|it| {
        !assistant_children(it).is_empty() || has_any_assistants_at(&it.children, depth + 1)
    })
}

const CONNECTOR_WIDTH_PT: f32 = 1.5;
const ASSISTANT_CONNECTOR_BRANCH_OFFSET_PT: f32 = 16.0;

const ORG_NODE_WIDTH_MIN_PT: f32 = 48.0;
const ORG_NODE_WIDTH_MAX_PT: f32 = 210.0;
const MID_Y_WITHOUT_ASST_RATIO: f32 = 0.5;
const MID_Y_WITH_ASST_RATIO: f32 = 0.80;

const ASST_HEIGHT_RATIO: f32 = 0.72;
const ASST_HEIGHT_MIN_PT: f32 = 22.0;
const ASST_HEIGHT_MAX_PT: f32 = 38.0;
const ASST_WIDTH_RATIO: f32 = 0.72;
const ASST_WIDTH_MIN_PT: f32 = 64.0;
const ASST_WIDTH_MAX_PT: f32 = 145.0;
const ASST_TRUNK_OFFSET_RATIO: f32 = 0.40;
const ASST_BUS_CLEARANCE_PT: f32 = 4.0;

const HORIZ_NODE_HEIGHT_MIN_PT: f32 = 28.0;
const HORIZ_NODE_HEIGHT_MAX_PT: f32 = 90.0;

fn hierarchy_connector_color(b: &LayoutBuilder<'_>) -> Color {
    b.theme
        .resolve_color("muted")
        .unwrap_or(Color::rgb(120, 120, 120))
}

fn total_root_leaves(b: &LayoutBuilder<'_>) -> usize {
    b.spec
        .items
        .iter()
        .map(subtree_leaves)
        .sum::<usize>()
        .max(1)
}

/// Spacing and style shared by every node of one org-chart layout pass.
#[derive(Clone, Copy)]
struct OrgChartParams {
    total_depth: usize,
    level_h: f32,
    v_gap: f32,
    h_gap: f32,
    conn_color: Color,
}

pub(super) fn layout_org_chart(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let depth = tree_depth(&b.spec.items).max(1);
    let has_asst = has_any_assistants(&b.spec.items);
    let v_gap = if has_asst {
        b.gap(34.0).max(28.0)
    } else {
        b.gap(22.0).max(14.0)
    };
    let h_gap = b.gap(10.0).max(6.0);
    let params = OrgChartParams {
        total_depth: depth,
        level_h: (h - v_gap * ((depth - 1) as f32)) / (depth as f32),
        v_gap,
        h_gap,
        conn_color: hierarchy_connector_color(b),
    };
    let total_leaves = total_root_leaves(b);

    let mut cur_x = 0.0;
    for root in &b.spec.items {
        let r_leaves = subtree_leaves(root);
        let r_span = w * (r_leaves as f32 / total_leaves as f32);
        place_subtree(
            b,
            &params,
            root,
            SubtreeBand {
                depth_idx: 0,
                start: cur_x,
                span: r_span,
            },
        );
        cur_x += r_span;
    }
}

#[derive(Clone, Copy)]
struct SubtreeBand {
    depth_idx: usize,
    start: f32,
    span: f32,
}

#[derive(Clone, Copy)]
struct ManagerAnchor {
    fill: Color,
    cx: f32,
    bottom: f32,
    box_w: f32,
}

/// Place `item` and its subtree inside the horizontal band `[start, start + span)`.
/// Returns `(center_x, top_y)` of the placed node for the parent's connector.
fn place_subtree(
    b: &mut LayoutBuilder<'_>,
    p: &OrgChartParams,
    item: &SmartArtItem,
    band: SubtreeBand,
) -> (f32, f32) {
    let SubtreeBand {
        depth_idx,
        start: x0,
        span: span_w,
    } = band;
    let y = (depth_idx as f32) * (p.level_h + p.v_gap);
    let box_w = (span_w - p.h_gap)
        .clamp(ORG_NODE_WIDTH_MIN_PT, ORG_NODE_WIDTH_MAX_PT)
        .min(span_w);
    let x = x0 + (span_w - box_w) * 0.5;
    let fill = b.item_fill(item, depth_idx, p.total_depth);
    let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
    b.push_shape(ShapeSpec {
        name: format!("Node L{}", depth_idx + 1),
        geom: DiagramGeom::RoundRect {
            radius_pt: b.radius(item),
        },
        x,
        y,
        w: box_w,
        h: p.level_h,
        fill,
        fill_opacity: 1.0,
        stroke: b.item_stroke(item, depth_idx, p.total_depth, None),
        title: item.title.clone(),
        body: item.body.clone(),
        text_color: tc,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    b.attach_item_extras(item, true);

    let parent_cx = x + box_w * 0.5;
    let parent_bottom = y + p.level_h;

    let assistants = assistant_children(item);
    place_assistants(
        b,
        p,
        &assistants,
        band,
        ManagerAnchor {
            fill,
            cx: parent_cx,
            bottom: parent_bottom,
            box_w,
        },
    );

    let regs = regular_children(item);
    if !regs.is_empty() && depth_idx + 1 < crate::MAX_SMARTART_DEPTH {
        let leaves: usize = regs.iter().map(|c| subtree_leaves(c)).sum::<usize>().max(1);
        let mut cur_x = x0;
        let mid_y = parent_bottom
            + p.v_gap
                * if assistants.is_empty() {
                    MID_Y_WITHOUT_ASST_RATIO
                } else {
                    MID_Y_WITH_ASST_RATIO
                };
        for child in regs {
            let c_leaves = subtree_leaves(child);
            let c_span = span_w * (c_leaves as f32 / leaves as f32);
            let (child_cx, child_top) = place_subtree(
                b,
                p,
                child,
                SubtreeBand {
                    depth_idx: depth_idx + 1,
                    start: cur_x,
                    span: c_span,
                },
            );
            b.push_connector(
                vec![
                    (parent_cx, parent_bottom),
                    (parent_cx, mid_y),
                    (child_cx, mid_y),
                    (child_cx, child_top),
                ],
                p.conn_color,
                CONNECTOR_WIDTH_PT,
                ConnectorEnd::Plain,
            );
            b.bind_connector(child);
            cur_x += c_span;
        }
    }
    (parent_cx, y)
}

/// Place assistant nodes as alternating side-branches off the manager's vertical trunk.
fn place_assistants(
    b: &mut LayoutBuilder<'_>,
    p: &OrgChartParams,
    assistants: &[&SmartArtItem],
    band: SubtreeBand,
    manager: ManagerAnchor,
) {
    let SubtreeBand {
        depth_idx,
        start: x0,
        span: span_w,
    } = band;
    let ManagerAnchor {
        fill: manager_fill,
        cx: parent_cx,
        bottom: parent_bottom,
        box_w,
    } = manager;
    let asst_h = (p.v_gap * ASST_HEIGHT_RATIO)
        .clamp(ASST_HEIGHT_MIN_PT, ASST_HEIGHT_MAX_PT)
        .min(
            (2.0 * (p.v_gap * (MID_Y_WITH_ASST_RATIO - ASST_TRUNK_OFFSET_RATIO)
                - ASST_BUS_CLEARANCE_PT))
                .max(4.0),
        );
    let asst_w = (box_w * ASST_WIDTH_RATIO).clamp(ASST_WIDTH_MIN_PT, ASST_WIDTH_MAX_PT);
    let trunk_asst_y = parent_bottom + p.v_gap * ASST_TRUNK_OFFSET_RATIO;
    for (a_idx, asst) in assistants.iter().enumerate() {
        let side = if a_idx % 2 == 0 { 1.0f32 } else { -1.0f32 };
        let ax = if side > 0.0 {
            (parent_cx + ASSISTANT_CONNECTOR_BRANCH_OFFSET_PT)
                .min((x0 + span_w - asst_w - 2.0).max(parent_cx + 8.0))
        } else {
            (parent_cx - ASSISTANT_CONNECTOR_BRANCH_OFFSET_PT - asst_w).max(x0 + 2.0)
        };
        let ay = trunk_asst_y - asst_h * 0.5;
        let a_fill = asst.fill.unwrap_or_else(|| tint_color(manager_fill, 0.25));
        let a_tc = asst.text_color.unwrap_or_else(|| contrasting_text(a_fill));
        b.push_shape(ShapeSpec {
            name: format!("Assistant {}", a_idx + 1),
            geom: DiagramGeom::RoundRect {
                radius_pt: b.radius(asst),
            },
            x: ax,
            y: ay,
            w: asst_w,
            h: asst_h,
            fill: a_fill,
            fill_opacity: 1.0,
            stroke: b.item_stroke(asst, depth_idx, p.total_depth, Some((manager_fill, 1.25))),
            title: asst.title.clone(),
            body: asst.body.clone(),
            text_color: a_tc,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
        });
        b.attach_item_extras(asst, true);
        let branch_x = if side > 0.0 { ax } else { ax + asst_w };
        b.push_connector(
            vec![
                (parent_cx, parent_bottom),
                (parent_cx, trunk_asst_y),
                (branch_x, trunk_asst_y),
            ],
            p.conn_color,
            CONNECTOR_WIDTH_PT,
            ConnectorEnd::Plain,
        );
        b.bind_connector(asst);
    }
}

/// Spacing and style shared by every node of one horizontal-hierarchy layout pass.
#[derive(Clone, Copy)]
struct HorizontalHierarchyParams {
    total_depth: usize,
    col_w: f32,
    h_gap: f32,
    v_gap: f32,
    conn_color: Color,
}

pub(super) fn layout_horizontal_hierarchy(b: &mut LayoutBuilder<'_>, w: f32, h: f32) {
    let depth = tree_depth(&b.spec.items).max(1);
    let h_gap = b.gap(24.0).max(14.0);
    let v_gap = b.gap(8.0).max(4.0);
    let params = HorizontalHierarchyParams {
        total_depth: depth,
        col_w: (w - h_gap * ((depth - 1) as f32)) / (depth as f32),
        h_gap,
        v_gap,
        conn_color: hierarchy_connector_color(b),
    };
    let total_leaves = total_root_leaves(b);

    let mut cur_y = 0.0;
    for root in &b.spec.items {
        let r_leaves = subtree_leaves(root);
        let r_span = h * (r_leaves as f32 / total_leaves as f32);
        place_h(
            b,
            &params,
            root,
            SubtreeBand {
                depth_idx: 0,
                start: cur_y,
                span: r_span,
            },
        );
        cur_y += r_span;
    }
}

/// Place `item` and its subtree inside the vertical band `[start, start + span)`.
/// Returns `(left_x, center_y)` of the placed node for the parent's connector.
fn place_h(
    b: &mut LayoutBuilder<'_>,
    p: &HorizontalHierarchyParams,
    item: &SmartArtItem,
    band: SubtreeBand,
) -> (f32, f32) {
    let SubtreeBand {
        depth_idx,
        start: y0,
        span: span_h,
    } = band;
    let x = (depth_idx as f32) * (p.col_w + p.h_gap);
    let box_h = (span_h - p.v_gap)
        .clamp(HORIZ_NODE_HEIGHT_MIN_PT, HORIZ_NODE_HEIGHT_MAX_PT)
        .min(span_h);
    let y = y0 + (span_h - box_h) * 0.5;
    let fill = b.item_fill(item, depth_idx, p.total_depth);
    let tc = item.text_color.unwrap_or_else(|| contrasting_text(fill));
    b.push_shape(ShapeSpec {
        name: format!("HNode L{}", depth_idx + 1),
        geom: DiagramGeom::RoundRect {
            radius_pt: b.radius(item),
        },
        x,
        y,
        w: p.col_w,
        h: box_h,
        fill,
        fill_opacity: 1.0,
        stroke: b.item_stroke(item, depth_idx, p.total_depth, None),
        title: item.title.clone(),
        body: item.body.clone(),
        text_color: tc,
        h_align: HAlign::Center,
        v_align: VAlign::Middle,
    });
    b.attach_item_extras(item, true);

    let parent_right = x + p.col_w;
    let parent_cy = y + box_h * 0.5;
    let regs = regular_children(item);
    if !regs.is_empty() && depth_idx + 1 < crate::MAX_SMARTART_DEPTH {
        let leaves: usize = regs.iter().map(|c| subtree_leaves(c)).sum::<usize>().max(1);
        let mut cur_y = y0;
        let mid_x = parent_right + p.h_gap * 0.5;
        for child in regs {
            let c_leaves = subtree_leaves(child);
            let c_span = span_h * (c_leaves as f32 / leaves as f32);
            let (child_left, child_cy) = place_h(
                b,
                p,
                child,
                SubtreeBand {
                    depth_idx: depth_idx + 1,
                    start: cur_y,
                    span: c_span,
                },
            );
            b.push_connector(
                vec![
                    (parent_right, parent_cy),
                    (mid_x, parent_cy),
                    (mid_x, child_cy),
                    (child_left, child_cy),
                ],
                p.conn_color,
                CONNECTOR_WIDTH_PT,
                ConnectorEnd::Plain,
            );
            b.bind_connector(child);
            cur_y += c_span;
        }
    }
    (x, parent_cy)
}
