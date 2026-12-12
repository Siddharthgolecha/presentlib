//! Node sizes, subgraph bounds and the fit-to-target transform.

use presentlib_ir::ShapeKind;

use super::Rect;
use crate::flowchart::FlowGraph;

const NODE_MIN_W: f32 = 88.0;
const NODE_H: f32 = 40.0;
const DIAMOND_H: f32 = 52.0;
const CIRCLE_D: f32 = 54.0;
/// Space between layers along a horizontal flow (the old column gap).
pub(super) const H_GAP: f32 = 34.0;
/// Space between layers along a vertical flow (the old row gap).
pub(super) const V_GAP: f32 = 42.0;
const SUBGRAPH_PAD: f32 = 16.0;
const SUBGRAPH_HEADER: f32 = 22.0;
const OUTER_MARGIN: f32 = 10.0;

/// Least thickness of a row of nodes along the flow axis.
pub(super) fn min_layer_flow(horizontal: bool) -> f32 {
    if horizontal { NODE_MIN_W } else { NODE_H }
}

/// Unscaled `(width, height)` of each node from its label and shape.
pub(super) fn node_sizes(graph: &FlowGraph) -> Vec<(f32, f32)> {
    graph
        .nodes
        .iter()
        .map(|nd| {
            let text_w = (nd.label.chars().count() as f32 * 6.8 + 24.0).max(NODE_MIN_W);
            match nd.shape {
                ShapeKind::Circle => {
                    let d = text_w.clamp(CIRCLE_D, 88.0);
                    (d, d)
                }
                ShapeKind::Diamond => (text_w + 22.0, DIAMOND_H),
                _ => (text_w, NODE_H),
            }
        })
        .collect()
}

/// Bounding box `(x0, y0, x1, y1)` around each subgraph's member nodes, if it has any.
pub(super) fn subgraph_bounds(graph: &FlowGraph, raw_rects: &[Rect]) -> Vec<Option<Rect>> {
    let mut sg_rects: Vec<Option<Rect>> = vec![None; graph.subgraphs.len()];
    for (idx, nd) in graph.nodes.iter().enumerate() {
        if let Some(sg) = nd.subgraph {
            let (nx, ny, nw, nh) = raw_rects[idx];
            let x0 = nx - SUBGRAPH_PAD;
            let y0 = ny - SUBGRAPH_PAD - SUBGRAPH_HEADER;
            let x1 = nx + nw + SUBGRAPH_PAD;
            let y1 = ny + nh + SUBGRAPH_PAD;
            sg_rects[sg] = Some(match sg_rects[sg] {
                None => (x0, y0, x1, y1),
                Some((ax0, ay0, ax1, ay1)) => (ax0.min(x0), ay0.min(y0), ax1.max(x1), ay1.max(y1)),
            });
        }
    }
    sg_rects
}

/// Uniform scale plus offset that centres the unscaled layout inside the target box.
pub(super) struct FitTransform {
    pub(super) scale: f32,
    ox: f32,
    oy: f32,
}

impl FitTransform {
    /// `extents` are `(x, y, width, height)` rects of everything that must fit (nodes, edge
    /// tracks and labels); `sg_rects` are subgraph bounds as `(x0, y0, x1, y1)`.
    pub(super) fn new(
        extents: &[Rect],
        sg_rects: &[Option<Rect>],
        target_w: f32,
        target_h: f32,
    ) -> Self {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for &(x, y, w, h) in extents {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x + w);
            max_y = max_y.max(y + h);
        }
        for (x0, y0, x1, y1) in sg_rects.iter().flatten() {
            min_x = min_x.min(*x0);
            min_y = min_y.min(*y0);
            max_x = max_x.max(*x1);
            max_y = max_y.max(*y1);
        }

        let raw_w = (max_x - min_x).max(1.0);
        let raw_h = (max_y - min_y).max(1.0);
        let avail_w = (target_w - 2.0 * OUTER_MARGIN).max(20.0);
        let avail_h = (target_h - 2.0 * OUTER_MARGIN).max(20.0);
        let scale = (avail_w / raw_w).min(avail_h / raw_h).min(1.15);
        Self {
            scale,
            ox: (target_w - raw_w * scale) * 0.5 - min_x * scale,
            oy: (target_h - raw_h * scale) * 0.5 - min_y * scale,
        }
    }

    pub(super) fn map_rect(&self, (x, y, w, h): Rect) -> Rect {
        (
            self.ox + x * self.scale,
            self.oy + y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }

    pub(super) fn map_point(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.ox + x * self.scale, self.oy + y * self.scale)
    }
}
