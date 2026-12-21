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

/// Unpadded bounds of each group's member nodes, including nodes of child groups.
fn member_bounds(graph: &FlowGraph, rects: &[Rect]) -> Vec<Option<Rect>> {
    let mut bounds = vec![None; graph.subgraphs.len()];
    let union = |a: Option<Rect>, b: Rect| {
        Some(a.map_or(b, |a| {
            (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
        }))
    };
    for (node, &(x, y, w, h)) in graph.nodes.iter().zip(rects) {
        if let Some(group) = node.subgraph {
            bounds[group] = union(bounds[group], (x, y, x + w, y + h));
        }
    }
    for (i, group) in graph.subgraphs.iter().enumerate().rev() {
        if let (Some(parent), Some(bounds_i)) = (group.parent, bounds[i]) {
            bounds[parent] = union(bounds[parent], bounds_i);
        }
    }
    bounds
}

fn member_of(graph: &FlowGraph, mut group: Option<usize>, target: usize) -> bool {
    while let Some(index) = group {
        if index == target {
            return true;
        }
        group = graph.subgraphs[index].parent;
    }
    false
}

pub(super) fn needs_subgraph_bands(graph: &FlowGraph, rects: &[Rect]) -> bool {
    let bounds = member_bounds(graph, rects);
    let overlaps = |a: Rect, b: Rect| a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3;
    bounds.iter().enumerate().any(|(group, &frame)| {
        let Some(frame) = frame else {
            return false;
        };
        bounds
            .iter()
            .enumerate()
            .skip(group + 1)
            .any(|(other, &other_bounds)| {
                other_bounds.is_some_and(|other_bounds| overlaps(frame, other_bounds))
                    && !member_of(graph, Some(other), group)
                    && !member_of(graph, Some(group), other)
            })
            || graph.nodes.iter().zip(rects).any(|(node, &(x, y, w, h))| {
                overlaps(frame, (x, y, x + w, y + h)) && !member_of(graph, node.subgraph, group)
            })
    })
}

/// Padded bounds of each frame. Trim adjoining padding where a group has near neighbours.
pub(super) fn subgraph_bounds(graph: &FlowGraph, rects: &[Rect]) -> Vec<Option<Rect>> {
    let member_bounds = member_bounds(graph, rects);
    member_bounds
        .iter()
        .enumerate()
        .map(|(group, &bounds)| {
            let b = bounds?;
            let mut frame = (
                b.0 - SUBGRAPH_PAD,
                b.1 - SUBGRAPH_PAD - SUBGRAPH_HEADER,
                b.2 + SUBGRAPH_PAD,
                b.3 + SUBGRAPH_PAD,
            );
            let mut trim = |other: Rect| {
                // Choose a separating axis. If both suffice, prefer the wider gap.
                let x_gap = (other.0 - b.2).max(b.0 - other.2);
                let y_gap = (other.1 - b.3).max(b.1 - other.3);
                if x_gap >= y_gap && x_gap >= 0.0 {
                    if other.0 >= b.2 {
                        frame.2 = frame.2.min(b.2 + x_gap / 2.0);
                    } else {
                        frame.0 = frame.0.max(b.0 - x_gap / 2.0);
                    }
                } else if y_gap >= 0.0 {
                    if other.1 >= b.3 {
                        frame.3 = frame.3.min(b.3 + y_gap / 2.0);
                    } else {
                        frame.1 = frame.1.max(b.1 - y_gap / 2.0);
                    }
                }
            };
            for (other, &other_bounds) in member_bounds.iter().enumerate() {
                if !member_of(graph, Some(other), group)
                    && !member_of(graph, Some(group), other)
                    && let Some(other_bounds) = other_bounds
                {
                    trim(other_bounds);
                }
            }
            for (node, &(x, y, w, h)) in graph.nodes.iter().zip(rects) {
                if !member_of(graph, node.subgraph, group) {
                    trim((x, y, x + w, y + h));
                }
            }
            Some(frame)
        })
        .collect()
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
