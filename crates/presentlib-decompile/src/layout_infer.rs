//! Hybrid layout reconstruction: infers clean `<box>` cards, `<grid>`, `<row>`, and `<col>`
//! containers from absolute PPTX coordinates while preserving exact coordinates for overrides
//! and overlapping elements.

use presentlib_ir::ShapeKind;
use presentlib_layout::Rect;

use crate::LayoutMode;
use crate::slide::{ElementPayload, ElementStyle, ParsedElement, ParsedSlide};

/// Elements closer than this (pt) along an axis still belong to the same row/column band.
const BAND_GAP_TOLERANCE_PT: f32 = 3.0;
const FALLBACK_COLUMN_GAP_PT: f32 = 8.0;
/// Gap (pt) assumed for a grid whose first row has no measurable gaps.
const DEFAULT_GRID_GAP_PT: f32 = 12.0;
/// Slack (pt) when deciding that a rectangle encloses another element.
const ENCLOSE_TOLERANCE_PT: f32 = 4.0;
/// Overlap ratio above which an element is treated as an overlay rather than flow content.
const OVERLAY_OVERLAP_RATIO: f32 = 0.15;
/// Minimum size (pt) for a rectangle to count as a card background.
const CARD_MIN_WIDTH_PT: f32 = 60.0;
const CARD_MIN_HEIGHT_PT: f32 = 40.0;
/// An enclosed element must cover less than this share of the enclosing rectangle's area.
const ENCLOSE_MAX_AREA_RATIO: f32 = 0.95;
/// Maximum X offset (pt) between same-column items of different rows in a uniform grid.
const GRID_COLUMN_ALIGN_TOLERANCE_PT: f32 = 10.0;
/// Recursion limit for nested row/column clustering.
const MAX_CLUSTER_DEPTH: usize = 6;

// `Box` variant embeds `ElementStyle` inline for direct layout/style emission without extra heap indirection.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum InferredKind {
    Row {
        gap_pt: f32,
        children: Vec<InferredNode>,
    },
    Col {
        gap_pt: f32,
        children: Vec<InferredNode>,
    },
    Grid {
        columns: usize,
        gap_pt: f32,
        children: Vec<InferredNode>,
    },
    /// A visual card/container `<box>` (either absorbed from an enclosing rectangle or a `<p:grpSp>`).
    Box {
        grouped: bool,
        style: ElementStyle,
        padding_pt: (f32, f32, f32, f32),
        gap_pt: f32,
        children: Vec<InferredNode>,
    },
    Leaf(Box<ParsedElement>),
}

#[derive(Debug, Clone)]
pub struct InferredNode {
    /// Bounding box in slide-root coordinates (pt).
    pub slide_rect: Rect,
    /// Bounding box relative to the direct parent container (pt), used for exact positioning.
    pub rel_rect: Rect,
    /// Whether this node should be emitted with `position: absolute` in `styles.css`.
    pub is_absolute: bool,
    pub kind: InferredKind,
}

#[derive(Debug, Clone)]
pub struct InferredSlide {
    pub slide: ParsedSlide,
    pub padding_pt: (f32, f32, f32, f32),
    pub gap_pt: f32,
    pub flow_children: Vec<InferredNode>,
    pub overlay_children: Vec<InferredNode>,
}

pub fn reconstruct_slide(
    mut slide: ParsedSlide,
    mode: LayoutMode,
    slide_w: f32,
    slide_h: f32,
) -> InferredSlide {
    if mode == LayoutMode::Exact || slide.elements.is_empty() {
        let overlay_children = slide
            .elements
            .iter()
            .cloned()
            .map(|el| build_exact_node(el, 0.0, 0.0))
            .collect();
        return InferredSlide {
            slide,
            padding_pt: (0.0, 0.0, 0.0, 0.0),
            gap_pt: 0.0,
            flow_children: Vec::new(),
            overlay_children,
        };
    }

    // A plain, opaque, full-bleed first rectangle is equivalent to a slide fill.
    promote_full_bleed_background(&mut slide, slide_w, slide_h);

    // Pass 1: Absorb elements enclosed by card-like background rectangles
    let absorbed = absorb_cards(&slide.elements);

    // Pass 2: Separate significantly overlapping items into overlay_children
    let (flow_items, overlay_items) = separate_overlaps(absorbed);

    // Compute slide content bounds for padding
    let (pad_t, pad_r, pad_b, pad_l) =
        if let Some(b) = union_rects(flow_items.iter().map(|n| n.slide_rect)) {
            (
                b.y.max(0.0),
                (slide_w - (b.x + b.width)).max(0.0),
                (slide_h - (b.y + b.height)).max(0.0),
                b.x.max(0.0),
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

    // Pass 3: Recursively cluster flow items into <grid>/<col>/<row>
    let (flow_children, root_gap) = cluster_flow(flow_items);

    // Pass 4: Populate rel_rect for every node in flow_children (relative to slide root padding box)
    let flow_children = flow_children
        .into_iter()
        .map(|n| assign_rel_rects(n, 0.0, 0.0))
        .collect();

    let overlay_children = overlay_items
        .into_iter()
        .map(|mut n| {
            n.is_absolute = true;
            assign_rel_rects(n, 0.0, 0.0)
        })
        .collect();

    InferredSlide {
        slide,
        padding_pt: (pad_t, pad_r, pad_b, pad_l),
        gap_pt: root_gap,
        flow_children,
        overlay_children,
    }
}

/// Promote only a provably safe background: the bottommost opaque solid rectangle
/// covers the complete slide and has no independent visible or interactive semantics.
fn promote_full_bleed_background(slide: &mut ParsedSlide, width: f32, height: f32) {
    let Some(first) = slide.elements.first() else {
        return;
    };
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let rect = first.rect;
    let style = &first.style;
    if !matches!(
        &first.payload,
        ElementPayload::Shape {
            kind: ShapeKind::Rect,
            text: None,
        }
    ) || rect.x > 0.0
        || rect.y > 0.0
        || rect.x + rect.width < width
        || rect.y + rect.height < height
        || style.opacity < 1.0
        || style.rotate_deg != 0.0
        || style.border_width_pt != 0.0
        || style.border_radius_pt != 0.0
        || style.box_shadow.is_some()
        || style.connector_target
        || style.alt.is_some()
        || first.animate.is_some()
    {
        return;
    }
    let Some(presentlib_style::Background::Solid(color)) = &style.background else {
        return;
    };
    if color.a < 1.0 {
        return;
    }
    slide.background = style.background.clone();
    slide.elements.remove(0);
}

/// Clusters flow nodes into top-level children, unwrapping a root `<col>` into its children and gap.
fn cluster_flow(flow: Vec<InferredNode>) -> (Vec<InferredNode>, f32) {
    if flow.is_empty() {
        return (Vec::new(), 0.0);
    }
    let clustered = cluster_nodes(flow, 0);
    match clustered.kind {
        InferredKind::Col { gap_pt, children } => (children, gap_pt),
        _ => (vec![clustered], 0.0),
    }
}

fn build_exact_node(el: ParsedElement, parent_x: f32, parent_y: f32) -> InferredNode {
    let slide_rect = el.rect;
    let rel_rect = Rect {
        x: slide_rect.x - parent_x,
        y: slide_rect.y - parent_y,
        width: slide_rect.width,
        height: slide_rect.height,
    };
    match el.payload {
        ElementPayload::Group { children } => {
            let child_nodes = children
                .into_iter()
                .map(|c| build_exact_node(c, slide_rect.x, slide_rect.y))
                .collect();
            InferredNode {
                slide_rect,
                rel_rect,
                is_absolute: true,
                kind: InferredKind::Box {
                    grouped: true,
                    style: el.style,
                    padding_pt: (0.0, 0.0, 0.0, 0.0),
                    gap_pt: 0.0,
                    children: child_nodes,
                },
            }
        }
        _ => InferredNode {
            slide_rect,
            rel_rect,
            is_absolute: true,
            kind: InferredKind::Leaf(Box::new(el)),
        },
    }
}

const MAX_CARD_DEPTH: usize = 16;

fn absorb_cards(elements: &[ParsedElement]) -> Vec<InferredNode> {
    absorb_cards_at(elements, 0)
}

fn absorb_cards_at(elements: &[ParsedElement], depth: usize) -> Vec<InferredNode> {
    let n = elements.len();
    let mut consumed = vec![false; n];
    let mut result = Vec::new();

    for i in 0..n {
        if consumed[i] {
            continue;
        }
        let el = &elements[i];
        consumed[i] = true;

        if let ElementPayload::Group { children } = &el.payload {
            result.push(group_node(el, children, depth));
            continue;
        }

        if depth < MAX_CARD_DEPTH && is_card_background(el) {
            let inside = enclosed_indices(elements, i, &consumed);
            if !inside.is_empty() {
                let inside_els: Vec<ParsedElement> = inside
                    .into_iter()
                    .map(|j| {
                        consumed[j] = true;
                        elements[j].clone()
                    })
                    .collect();
                result.push(card_node(el, &inside_els, depth));
                continue;
            }
        }

        result.push(InferredNode {
            slide_rect: el.rect,
            rel_rect: el.rect,
            is_absolute: false,
            kind: InferredKind::Leaf(Box::new(el.clone())),
        });
    }

    result
}

/// A group element becomes a `<box group>`; its overlapping children stay absolute.
fn group_node(el: &ParsedElement, children: &[ParsedElement], depth: usize) -> InferredNode {
    let inner = if depth < MAX_CARD_DEPTH {
        absorb_cards_at(children, depth + 1)
    } else {
        children
            .iter()
            .map(|c| InferredNode {
                slide_rect: c.rect,
                rel_rect: c.rect,
                is_absolute: false,
                kind: InferredKind::Leaf(Box::new(c.clone())),
            })
            .collect()
    };
    let (flow, overlapping) = separate_overlaps(inner);
    let (mut kids, gap) = cluster_flow(flow);
    kids.extend(into_absolute(overlapping));
    InferredNode {
        slide_rect: el.rect,
        rel_rect: el.rect,
        is_absolute: false,
        kind: InferredKind::Box {
            grouped: true,
            style: el.style.clone(),
            padding_pt: (0.0, 0.0, 0.0, 0.0),
            gap_pt: gap,
            children: kids,
        },
    }
}

/// A filled or bordered rectangle without text that is big enough to hold content.
fn is_card_background(el: &ParsedElement) -> bool {
    !el.style.connector_target
        && matches!(
            &el.payload,
            ElementPayload::Shape {
                kind: ShapeKind::Rect | ShapeKind::Rounded,
                text: None,
            }
        )
        && (el.style.background.is_some() || el.style.border_width_pt > 0.0)
        && el.rect.width >= CARD_MIN_WIDTH_PT
        && el.rect.height >= CARD_MIN_HEIGHT_PT
}

/// Later (higher z-order) unconsumed elements strictly enclosed by the card at `card`.
fn enclosed_indices(elements: &[ParsedElement], card: usize, consumed: &[bool]) -> Vec<usize> {
    let rect = elements[card].rect;
    ((card + 1)..elements.len())
        .filter(|&j| !consumed[j] && encloses(rect, elements[j].rect, ENCLOSE_TOLERANCE_PT))
        .collect()
}

/// A card background plus the elements inside it become a padded `<box>`.
fn card_node(card: &ParsedElement, inside: &[ParsedElement], depth: usize) -> InferredNode {
    let inner_nodes = absorb_cards_at(inside, depth + 1);
    let inner_bounds = union_rects(inner_nodes.iter().map(|c| c.slide_rect)).unwrap_or(card.rect);
    let rect = card.rect;
    let pad_t = (inner_bounds.y - rect.y).max(0.0);
    let pad_l = (inner_bounds.x - rect.x).max(0.0);
    let pad_r = ((rect.x + rect.width) - (inner_bounds.x + inner_bounds.width)).max(0.0);
    let pad_b = ((rect.y + rect.height) - (inner_bounds.y + inner_bounds.height)).max(0.0);

    let (flow, overlapping) = separate_overlaps(inner_nodes);
    let (mut kids, gap) = cluster_flow(flow);
    kids.extend(into_absolute(overlapping));

    InferredNode {
        slide_rect: rect,
        rel_rect: rect,
        is_absolute: false,
        kind: InferredKind::Box {
            grouped: false,
            style: card.style.clone(),
            padding_pt: (pad_t, pad_r, pad_b, pad_l),
            gap_pt: gap,
            children: kids,
        },
    }
}

/// Marks overlapping nodes as absolutely positioned.
fn into_absolute(nodes: Vec<InferredNode>) -> impl Iterator<Item = InferredNode> {
    nodes.into_iter().map(|mut node| {
        node.is_absolute = true;
        node
    })
}

fn separate_overlaps(nodes: Vec<InferredNode>) -> (Vec<InferredNode>, Vec<InferredNode>) {
    let mut flow: Vec<InferredNode> = Vec::new();
    let mut overlay: Vec<InferredNode> = Vec::new();

    for node in nodes {
        let overlaps_existing = flow
            .iter()
            .any(|other| overlap_ratio(other.slide_rect, node.slide_rect) > OVERLAY_OVERLAP_RATIO);
        if overlaps_existing {
            overlay.push(node);
        } else {
            flow.push(node);
        }
    }

    (flow, overlay)
}

/// A non-absolute node spanning `bounds`.
fn flow_node(bounds: Rect, kind: InferredKind) -> InferredNode {
    InferredNode {
        slide_rect: bounds,
        rel_rect: bounds,
        is_absolute: false,
        kind,
    }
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

fn cluster_nodes(mut nodes: Vec<InferredNode>, depth: usize) -> InferredNode {
    if nodes.len() == 1
        && let Some(only) = nodes.pop()
    {
        return only;
    }
    let bounds = union_rects(nodes.iter().map(|n| n.slide_rect)).unwrap_or_default();
    if depth > MAX_CLUSTER_DEPTH {
        return flow_node(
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
        return flow_node(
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
    flow_node(bounds, InferredKind::Col { gap_pt, children })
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
    flow_node(bounds, InferredKind::Row { gap_pt, children })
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
    flow_node(
        bounds,
        InferredKind::Col {
            gap_pt,
            children: nodes,
        },
    )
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

fn detect_uniform_grid(nodes: &[InferredNode], bands: &[Vec<usize>]) -> Option<(usize, f32)> {
    if bands.len() < 2 {
        return None;
    }
    let cols = bands[0].len();
    if cols < 2 || !bands.iter().all(|b| b.len() == cols) {
        return None;
    }

    // Check column X alignment across rows within the tolerance
    let mut first_row_xs: Vec<f32> = bands[0].iter().map(|&i| nodes[i].slide_rect.x).collect();
    first_row_xs.sort_by(|a, b| a.total_cmp(b));

    for band in &bands[1..] {
        let mut xs: Vec<f32> = band.iter().map(|&i| nodes[i].slide_rect.x).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        for (a, b) in first_row_xs.iter().zip(xs.iter()) {
            if (a - b).abs() > GRID_COLUMN_ALIGN_TOLERANCE_PT {
                return None;
            }
        }
    }

    // Compute approximate gap from first row
    let mut first_row: Vec<Rect> = bands[0].iter().map(|&i| nodes[i].slide_rect).collect();
    first_row.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut gaps = Vec::new();
    for pair in first_row.windows(2) {
        let g = pair[1].x - (pair[0].x + pair[0].width);
        if g >= 0.0 {
            gaps.push(g);
        }
    }
    let avg_gap = if gaps.is_empty() {
        DEFAULT_GRID_GAP_PT
    } else {
        gaps.iter().sum::<f32>() / gaps.len() as f32
    };
    Some((cols, avg_gap))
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

fn assign_rel_rects(mut node: InferredNode, parent_x: f32, parent_y: f32) -> InferredNode {
    node.rel_rect = Rect {
        x: node.slide_rect.x - parent_x,
        y: node.slide_rect.y - parent_y,
        width: node.slide_rect.width,
        height: node.slide_rect.height,
    };
    let next_px = node.slide_rect.x;
    let next_py = node.slide_rect.y;
    match &mut node.kind {
        InferredKind::Row { children, .. }
        | InferredKind::Col { children, .. }
        | InferredKind::Grid { children, .. }
        | InferredKind::Box { children, .. } => {
            let moved = std::mem::take(children);
            *children = moved
                .into_iter()
                .map(|c| assign_rel_rects(c, next_px, next_py))
                .collect();
        }
        InferredKind::Leaf(_) => {}
    }
    node
}

fn encloses(outer: Rect, inner: Rect, tol: f32) -> bool {
    inner.x >= outer.x - tol
        && inner.y >= outer.y - tol
        && inner.x + inner.width <= outer.x + outer.width + tol
        && inner.y + inner.height <= outer.y + outer.height + tol
        && (inner.width * inner.height) < (outer.width * outer.height) * ENCLOSE_MAX_AREA_RATIO
}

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

fn union_rects(rects: impl Iterator<Item = Rect>) -> Option<Rect> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::Color;
    use presentlib_style::Background;

    fn rectangle(rect: Rect) -> ParsedElement {
        ParsedElement {
            spid: None,
            name: None,
            rect,
            style: ElementStyle {
                background: Some(Background::Solid(Color::WHITE)),
                ..Default::default()
            },
            animate: None,
            payload: ElementPayload::Shape {
                kind: ShapeKind::Rect,
                text: None,
            },
        }
    }

    fn slide(elements: Vec<ParsedElement>) -> ParsedSlide {
        ParsedSlide {
            index: 0,
            name: None,
            notes: None,
            rich_notes: None,
            background: None,
            transition: None,
            elements,
        }
    }

    #[test]
    fn full_bleed_bottom_rectangle_becomes_slide_background() {
        let background = rectangle(Rect {
            x: 0.0,
            y: 0.0,
            width: 960.0,
            height: 540.0,
        });
        let content = rectangle(Rect {
            x: 20.0,
            y: 20.0,
            width: 200.0,
            height: 100.0,
        });
        let inferred = reconstruct_slide(
            slide(vec![background, content]),
            LayoutMode::Hybrid,
            960.0,
            540.0,
        );
        assert!(inferred.slide.background.is_some());
        assert_eq!(inferred.flow_children.len(), 1);
        assert!(inferred.overlay_children.is_empty());
    }

    #[test]
    fn exact_mode_keeps_the_original_shape() {
        let background = rectangle(Rect {
            x: 0.0,
            y: 0.0,
            width: 960.0,
            height: 540.0,
        });
        let inferred = reconstruct_slide(slide(vec![background]), LayoutMode::Exact, 960.0, 540.0);
        assert!(inferred.slide.background.is_none());
        assert_eq!(inferred.overlay_children.len(), 1);
    }

    #[test]
    fn absorb_cards_caps_nesting_depth_for_geometrically_shrinking_rects() {
        fn max_depth(nodes: &[InferredNode]) -> usize {
            nodes
                .iter()
                .map(|n| match &n.kind {
                    InferredKind::Box { children, .. }
                    | InferredKind::Row { children, .. }
                    | InferredKind::Col { children, .. }
                    | InferredKind::Grid { children, .. } => 1 + max_depth(children),
                    InferredKind::Leaf(_) => 1,
                })
                .max()
                .unwrap_or(0)
        }
        let mut rects = Vec::new();
        for i in 0..80 {
            let inset = (i as f32) * 3.0;
            rects.push(rectangle(Rect {
                x: inset,
                y: inset,
                width: (960.0 - 2.0 * inset).max(60.0),
                height: (540.0 - 2.0 * inset).max(40.0),
            }));
        }
        let inferred = reconstruct_slide(slide(rects), LayoutMode::Hybrid, 960.0, 540.0);
        assert!(max_depth(&inferred.flow_children) <= MAX_CARD_DEPTH + 4);
    }
}
