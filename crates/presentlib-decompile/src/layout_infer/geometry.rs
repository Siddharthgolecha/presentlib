//! Rectangle geometry and overlap partitioning of inferred nodes.

use presentlib_layout::Rect;

use super::InferredNode;

/// Overlap ratio above which an element is treated as an overlay rather than flow content.
const OVERLAY_OVERLAP_RATIO: f32 = 0.15;
/// An enclosed element must cover less than this share of the enclosing rectangle's area.
const ENCLOSE_MAX_AREA_RATIO: f32 = 0.95;

/// Splits `nodes` into flow nodes and nodes that overlap an earlier flow node (overlays).
pub(super) fn separate_overlaps(
    nodes: Vec<InferredNode>,
) -> (Vec<InferredNode>, Vec<InferredNode>) {
    let mut flow: Vec<InferredNode> = Vec::new();
    let mut overlay: Vec<InferredNode> = Vec::new();

    for node in nodes {
        let overlaps_existing = flow
            .iter()
            .any(|other| overlap_ratio(other.slide_rect, node.slide_rect) > OVERLAY_OVERLAP_RATIO);
        if node.is_absolute || overlaps_existing {
            overlay.push(node);
        } else {
            flow.push(node);
        }
    }

    (flow, overlay)
}

/// Marks overlapping nodes as absolutely positioned.
pub(super) fn into_absolute(nodes: Vec<InferredNode>) -> impl Iterator<Item = InferredNode> {
    nodes.into_iter().map(|mut node| {
        node.is_absolute = true;
        node
    })
}

/// Whether `outer` (grown by `tol` pt on every side) strictly contains `inner`.
pub(super) fn encloses(outer: Rect, inner: Rect, tol: f32) -> bool {
    inner.x >= outer.x - tol
        && inner.y >= outer.y - tol
        && inner.x + inner.width <= outer.x + outer.width + tol
        && inner.y + inner.height <= outer.y + outer.height + tol
        && (inner.width * inner.height) < (outer.width * outer.height) * ENCLOSE_MAX_AREA_RATIO
}

/// Intersection area as a share of the smaller rectangle's area.
fn overlap_ratio(a: Rect, b: Rect) -> f32 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.width).min(b.x + b.width);
    let y2 = (a.y + a.height).min(b.y + b.height);
    if x2 <= x1 || y2 <= y1 {
        return 0.0;
    }
    let inter = (x2 - x1) * (y2 - y1);
    let min_area = (a.width * a.height).min(b.width * b.height).max(1.0);
    inter / min_area
}

/// Smallest rectangle containing every rect, or `None` when there are none.
pub(super) fn union_rects(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    for r in rects {
        any = true;
        min_x = min_x.min(r.x);
        min_y = min_y.min(r.y);
        max_x = max_x.max(r.x + r.width);
        max_y = max_y.max(r.y + r.height);
    }
    if !any {
        return None;
    }
    Some(Rect {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(0.0),
        height: (max_y - min_y).max(0.0),
    })
}
