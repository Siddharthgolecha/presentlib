//! Recursive clustering of flow nodes into `<grid>`, `<col>` and `<row>` containers.

use presentlib_layout::Rect;

use super::geometry::union_rects;
use super::{InferredKind, InferredNode};

/// Elements closer than this (pt) along an axis still belong to the same row/column band.
const BAND_GAP_TOLERANCE_PT: f32 = 3.0;
const FALLBACK_COLUMN_GAP_PT: f32 = 8.0;
/// Gap (pt) assumed for a grid whose first row has no measurable gaps.
const DEFAULT_GRID_GAP_PT: f32 = 12.0;
/// Maximum X offset (pt) between same-column items of different rows in a uniform grid.
const GRID_COLUMN_ALIGN_TOLERANCE_PT: f32 = 10.0;
/// Recursion limit for nested row/column clustering.
const MAX_CLUSTER_DEPTH: usize = 6;

/// Clusters flow nodes into top-level children, unwrapping a root `<col>` into its children and gap.
pub(super) fn cluster_flow(flow: Vec<InferredNode>) -> (Vec<InferredNode>, f32) {
    if flow.is_empty() {
        return (Vec::new(), 0.0);
    }
    let clustered = cluster_nodes(flow, 0);
    match clustered.kind {
        InferredKind::Col { gap_pt, children } => (children, gap_pt),
        _ => (vec![clustered], 0.0),
    }
}

fn cluster_nodes(mut nodes: Vec<InferredNode>, depth: usize) -> InferredNode {
    if nodes.len() == 1
        && let Some(only) = nodes.pop()
    {
        return only;
    }
    let bounds = union_rects(nodes.iter().map(|n| n.slide_rect)).unwrap_or_default();
    if depth > MAX_CLUSTER_DEPTH {
        return InferredNode::flow(
            bounds,
            InferredKind::Col {
                gap_pt: FALLBACK_COLUMN_GAP_PT,
                children: nodes,
            },
        );
    }

    // 1. Try horizontal band cut (Grid or Col)
    let bands = partition_by_y(&nodes);
    if bands.len() > 1 {
        return cluster_horizontal_bands(nodes, bands, bounds, depth);
    }

    // 2. Try vertical strip cut (Row)
    let strips = partition_by_x(&nodes);
    if strips.len() > 1 {
        return cluster_vertical_strips(nodes, strips, bounds, depth);
    }

    // 3. Fallback: sort top-to-bottom in a Col
    sorted_column(nodes, bounds)
}

/// Bands that form a uniform grid (same count >= 2 per band, aligned X columns) become a `Grid`;
/// otherwise each band is clustered recursively inside a `Col`.
fn cluster_horizontal_bands(
    nodes: Vec<InferredNode>,
    bands: Vec<Vec<usize>>,
    bounds: Rect,
    depth: usize,
) -> InferredNode {
    if let Some((columns, gap_pt)) = detect_uniform_grid(&nodes, &bands) {
        return InferredNode::flow(
            bounds,
            InferredKind::Grid {
                columns,
                gap_pt,
                children: grid_order(nodes, bands),
            },
        );
    }
    let children = cluster_groups(nodes, bands, depth);
    let gap_pt = average_vertical_gap(&children);
    InferredNode::flow(bounds, InferredKind::Col { gap_pt, children })
}

/// Each vertical strip is clustered recursively inside a `Row`.
fn cluster_vertical_strips(
    nodes: Vec<InferredNode>,
    strips: Vec<Vec<usize>>,
    bounds: Rect,
    depth: usize,
) -> InferredNode {
    let children = cluster_groups(nodes, strips, depth);
    let gap_pt = average_horizontal_gap(&children);
    InferredNode::flow(bounds, InferredKind::Row { gap_pt, children })
}

/// Clusters each index group of `nodes` one level deeper.
fn cluster_groups(
    nodes: Vec<InferredNode>,
    groups: Vec<Vec<usize>>,
    depth: usize,
) -> Vec<InferredNode> {
    take_groups(nodes, groups)
        .into_iter()
        .map(|sub| cluster_nodes(sub, depth + 1))
        .collect()
}

/// Nodes that cannot be cut apart, stacked top-to-bottom (then left-to-right) in a `Col`.
fn sorted_column(mut nodes: Vec<InferredNode>, bounds: Rect) -> InferredNode {
    nodes.sort_by(|a, b| {
        a.slide_rect
            .y
            .total_cmp(&b.slide_rect.y)
            .then_with(|| a.slide_rect.x.total_cmp(&b.slide_rect.x))
    });
    let gap_pt = average_vertical_gap(&nodes);
    InferredNode::flow(
        bounds,
        InferredKind::Col {
            gap_pt,
            children: nodes,
        },
    )
}

/// Moves `nodes` into one group per index list in `groups`, preserving each list's order.
fn take_groups(nodes: Vec<InferredNode>, groups: Vec<Vec<usize>>) -> Vec<Vec<InferredNode>> {
    let mut slot: Vec<Option<InferredNode>> = nodes.into_iter().map(Some).collect();
    groups
        .into_iter()
        .map(|group| {
            group
                .into_iter()
                .filter_map(|idx| slot[idx].take())
                .collect()
        })
        .collect()
}

/// Flattens `bands` row by row (left to right) for a uniform grid.
fn grid_order(nodes: Vec<InferredNode>, bands: Vec<Vec<usize>>) -> Vec<InferredNode> {
    let mut ordered: Vec<InferredNode> = Vec::with_capacity(nodes.len());
    for mut row_items in take_groups(nodes, bands) {
        row_items.sort_by(|a, b| a.slide_rect.x.total_cmp(&b.slide_rect.x));
        ordered.extend(row_items);
    }
    ordered
}

fn partition_by_y(nodes: &[InferredNode]) -> Vec<Vec<usize>> {
    partition_by_axis(nodes, |r| (r.y, r.y + r.height))
}

fn partition_by_x(nodes: &[InferredNode]) -> Vec<Vec<usize>> {
    partition_by_axis(nodes, |r| (r.x, r.x + r.width))
}

/// Groups node indices into bands along one axis; `span` maps a rect to its `(start, end)` there.
fn partition_by_axis(nodes: &[InferredNode], span: impl Fn(Rect) -> (f32, f32)) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by(|&a, &b| {
        span(nodes[a].slide_rect)
            .0
            .total_cmp(&span(nodes[b].slide_rect).0)
    });

    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut cur_end = f32::NEG_INFINITY;

    for idx in order {
        let (start, end) = span(nodes[idx].slide_rect);
        match groups.last_mut() {
            Some(group) if start < cur_end - BAND_GAP_TOLERANCE_PT => {
                group.push(idx);
                cur_end = cur_end.max(end);
            }
            _ => {
                groups.push(vec![idx]);
                cur_end = end;
            }
        }
    }
    groups
}

/// `(columns, gap_pt)` when every band has the same count (>= 2) of X-aligned nodes.
fn detect_uniform_grid(nodes: &[InferredNode], bands: &[Vec<usize>]) -> Option<(usize, f32)> {
    if bands.len() < 2 {
        return None;
    }
    let cols = bands[0].len();
    if cols < 2 || !bands.iter().all(|b| b.len() == cols) {
        return None;
    }
    if !columns_aligned(nodes, bands) {
        return None;
    }
    Some((cols, first_row_gap(nodes, &bands[0])))
}

/// Sorted left edges of the nodes in `band`.
fn sorted_left_edges(nodes: &[InferredNode], band: &[usize]) -> Vec<f32> {
    let mut xs: Vec<f32> = band.iter().map(|&i| nodes[i].slide_rect.x).collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    xs
}

/// Whether every band's column X positions match the first band's within the tolerance.
fn columns_aligned(nodes: &[InferredNode], bands: &[Vec<usize>]) -> bool {
    let first_row_xs = sorted_left_edges(nodes, &bands[0]);
    !bands[1..].iter().any(|band| {
        sorted_left_edges(nodes, band)
            .iter()
            .zip(&first_row_xs)
            .any(|(b, a)| (a - b).abs() > GRID_COLUMN_ALIGN_TOLERANCE_PT)
    })
}

/// Mean non-negative horizontal gap between neighbours of the first grid row.
fn first_row_gap(nodes: &[InferredNode], first_band: &[usize]) -> f32 {
    let mut first_row: Vec<Rect> = first_band.iter().map(|&i| nodes[i].slide_rect).collect();
    first_row.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut gaps = Vec::new();
    for pair in first_row.windows(2) {
        let g = pair[1].x - (pair[0].x + pair[0].width);
        if g >= 0.0 {
            gaps.push(g);
        }
    }
    if gaps.is_empty() {
        DEFAULT_GRID_GAP_PT
    } else {
        gaps.iter().sum::<f32>() / gaps.len() as f32
    }
}

fn average_vertical_gap(nodes: &[InferredNode]) -> f32 {
    average_positive_gap(nodes, |prev, next| next.y - (prev.y + prev.height))
}

fn average_horizontal_gap(nodes: &[InferredNode]) -> f32 {
    average_positive_gap(nodes, |prev, next| next.x - (prev.x + prev.width))
}

/// Mean of the strictly positive `gap(prev, next)` values over consecutive node pairs (0 if none).
fn average_positive_gap(nodes: &[InferredNode], gap: impl Fn(Rect, Rect) -> f32) -> f32 {
    let (sum, count) = nodes
        .windows(2)
        .map(|pair| gap(pair[0].slide_rect, pair[1].slide_rect))
        .filter(|&g| g > 0.0)
        .fold((0.0_f32, 0usize), |(sum, count), g| (sum + g, count + 1));
    if count > 0 { sum / count as f32 } else { 0.0 }
}
