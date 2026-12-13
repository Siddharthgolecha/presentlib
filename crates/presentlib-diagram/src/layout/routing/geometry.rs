//! The routed result of a flowchart and the polyline helpers that act on it.

use super::super::Rect;

/// Where an edge label is drawn, and the room it needs.
pub(in crate::layout) struct LabelSpot {
    pub at: (f32, f32),
    pub size: (f32, f32),
}

/// One edge as an orthogonal polyline running from the edge's source to its target.
pub(in crate::layout) struct RoutedEdge {
    /// Index into `FlowGraph::edges`.
    pub edge: usize,
    pub points: Vec<(f32, f32)>,
    pub label: Option<LabelSpot>,
}

/// Unscaled geometry of a whole flowchart.
pub(in crate::layout) struct Geometry {
    /// One rectangle per real node.
    pub rects: Vec<Rect>,
    pub edges: Vec<RoutedEdge>,
}

impl Geometry {
    /// Rectangles that must all fit on the canvas: nodes, routes and label boxes.
    pub(in crate::layout) fn extents(&self) -> Vec<Rect> {
        let mut out = self.rects.clone();
        for edge in &self.edges {
            out.push(bounds(&edge.points));
            if let Some(label) = &edge.label {
                let ((x, y), (w, h)) = (label.at, label.size);
                out.push((x - w * 0.5, y - h * 0.5, w, h));
            }
        }
        out
    }
}

pub(in crate::layout) fn bounds(points: &[(f32, f32)]) -> Rect {
    let min = |f: fn(&(f32, f32)) -> f32| points.iter().map(f).fold(f32::INFINITY, f32::min);
    let max = |f: fn(&(f32, f32)) -> f32| points.iter().map(f).fold(f32::NEG_INFINITY, f32::max);
    let (x0, y0) = (min(|p| p.0), min(|p| p.1));
    (x0, y0, max(|p| p.0) - x0, max(|p| p.1) - y0)
}

pub(super) fn geometry_cost(geometry: &Geometry) -> (usize, usize, f32) {
    let bends = geometry
        .edges
        .iter()
        .map(|e| e.points.len().saturating_sub(2))
        .sum();
    let corners: Vec<_> = geometry
        .extents()
        .into_iter()
        .flat_map(|(x, y, w, h)| [(x, y), (x + w, y + h)])
        .collect();
    let (_, _, width, height) = bounds(&corners);
    let detours = geometry.edges.iter().filter(|e| e.points.len() > 4).count();
    (bends, detours, width * height)
}

/// Drop repeated points and points in the middle of a straight run.
pub(super) fn simplify(points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| *q == p) {
            continue;
        }
        while let [.., a, b] = out[..] {
            if !((a.0 == b.0 && b.0 == p.0) || (a.1 == b.1 && b.1 == p.1)) {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    out
}
