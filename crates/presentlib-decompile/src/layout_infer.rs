//! Hybrid layout reconstruction: infers clean `<box>` cards, `<grid>`, `<row>`, and `<col>`
//! containers from absolute PPTX coordinates while preserving exact coordinates for overrides
//! and overlapping elements.

use presentlib_ir::ShapeKind;
use presentlib_layout::Rect;

use crate::LayoutMode;
use crate::slide::{ElementPayload, ElementStyle, ParsedElement, ParsedSlide};

/// Elements closer than this (pt) along an axis still belong to the same row/column band.
const BAND_GAP_TOLERANCE_PT: f32 = 3.0;
/// Gap (pt) assumed inside a reconstructed group or fallback column.
const GROUP_GAP_PT: f32 = 4.0;
const FALLBACK_COLUMN_GAP_PT: f32 = 8.0;
/// Gap (pt) assumed for a grid whose first row has no measurable gaps.
const DEFAULT_GRID_GAP_PT: f32 = 12.0;
/// Slack (pt) when deciding that a rectangle encloses another element.
const ENCLOSE_TOLERANCE_PT: f32 = 4.0;
/// Overlap ratio above which an element is treated as an overlay rather than flow content.
const OVERLAY_OVERLAP_RATIO: f32 = 0.15;
/// Recursion limit for nested row/column clustering.
const MAX_CLUSTER_DEPTH: usize = 6;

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
    slide: ParsedSlide,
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
    let (flow_children, root_gap) = if flow_items.is_empty() {
        (Vec::new(), 0.0)
    } else {
        let clustered = cluster_nodes(flow_items, 0);
        match clustered.kind {
            InferredKind::Col { gap_pt, children } => (children, gap_pt),
            _ => (vec![clustered], 0.0),
        }
    };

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

fn absorb_cards(elements: &[ParsedElement]) -> Vec<InferredNode> {
    let n = elements.len();
    let mut consumed = vec![false; n];
    let mut result = Vec::new();

    for i in 0..n {
        if consumed[i] {
            continue;
        }
        let el = &elements[i];

        // Groups become <box group>
        if let ElementPayload::Group { ref children } = el.payload {
            let inner = absorb_cards(children);
            let (flow, ov) = separate_overlaps(inner);
            let mut kids = Vec::new();
            if !flow.is_empty() {
                let c = cluster_nodes(flow, 0);
                match c.kind {
                    InferredKind::Col { children, .. } => kids.extend(children),
                    _ => kids.push(c),
                }
            }
            for mut o in ov {
                o.is_absolute = true;
                kids.push(o);
            }
            result.push(InferredNode {
                slide_rect: el.rect,
                rel_rect: el.rect,
                is_absolute: false,
                kind: InferredKind::Box {
                    grouped: true,
                    style: el.style.clone(),
                    padding_pt: (0.0, 0.0, 0.0, 0.0),
                    gap_pt: GROUP_GAP_PT,
                    children: kids,
                },
            });
            consumed[i] = true;
            continue;
        }

        // Check if this element is a card background (rect/rounded with fill or border, no text)
        let is_card_bg = matches!(
            &el.payload,
            ElementPayload::Shape {
                kind: ShapeKind::Rect | ShapeKind::Rounded,
                text: None,
            }
        ) && (el.style.background.is_some() || el.style.border_width_pt > 0.0)
            && el.rect.width >= 60.0
            && el.rect.height >= 40.0;

        if is_card_bg {
            // Find later elements strictly enclosed by this card (in z-order after `i`)
            let mut inside_indices = Vec::new();
            for j in (i + 1)..n {
                if consumed[j] {
                    continue;
                }
                if encloses(el.rect, elements[j].rect, ENCLOSE_TOLERANCE_PT) {
                    inside_indices.push(j);
                }
            }
            if !inside_indices.is_empty() {
                consumed[i] = true;
                let mut inside_els = Vec::new();
                for j in inside_indices {
                    consumed[j] = true;
                    inside_els.push(elements[j].clone());
                }
                let inner_nodes = absorb_cards(&inside_els);
                let inner_bounds =
                    union_rects(inner_nodes.iter().map(|c| c.slide_rect)).unwrap_or(el.rect);
                let pad_t = (inner_bounds.y - el.rect.y).max(0.0);
                let pad_l = (inner_bounds.x - el.rect.x).max(0.0);
                let pad_r =
                    ((el.rect.x + el.rect.width) - (inner_bounds.x + inner_bounds.width)).max(0.0);
                let pad_b = ((el.rect.y + el.rect.height) - (inner_bounds.y + inner_bounds.height))
                    .max(0.0);

                let (flow, ov) = separate_overlaps(inner_nodes);
                let (mut kids, gap) = if !flow.is_empty() {
                    let c = cluster_nodes(flow, 0);
                    match c.kind {
                        InferredKind::Col { gap_pt, children } => (children, gap_pt),
                        _ => (vec![c], 0.0),
                    }
                } else {
                    (Vec::new(), 0.0)
                };
                for mut o in ov {
                    o.is_absolute = true;
                    kids.push(o);
                }

                result.push(InferredNode {
                    slide_rect: el.rect,
                    rel_rect: el.rect,
                    is_absolute: false,
                    kind: InferredKind::Box {
                        grouped: false,
                        style: el.style.clone(),
                        padding_pt: (pad_t, pad_r, pad_b, pad_l),
                        gap_pt: gap,
                        children: kids,
                    },
                });
                continue;
            }
        }

        consumed[i] = true;
        result.push(InferredNode {
            slide_rect: el.rect,
            rel_rect: el.rect,
            is_absolute: false,
            kind: InferredKind::Leaf(Box::new(el.clone())),
        });
    }

    result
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

fn cluster_nodes(mut nodes: Vec<InferredNode>, depth: usize) -> InferredNode {
    if nodes.len() == 1
        && let Some(only) = nodes.pop()
    {
        return only;
    }
    let bounds = union_rects(nodes.iter().map(|n| n.slide_rect)).unwrap_or_default();
    if depth > MAX_CLUSTER_DEPTH {
        return InferredNode {
            slide_rect: bounds,
            rel_rect: bounds,
            is_absolute: false,
            kind: InferredKind::Col {
                gap_pt: FALLBACK_COLUMN_GAP_PT,
                children: nodes,
            },
        };
    }

    // 1. Try horizontal band cut (Col)
    let bands = partition_by_y(&nodes);
    if bands.len() > 1 {
        // Check if bands form a uniform Grid (each band has the same count >= 2 and aligned X columns)
        if let Some((cols, gap)) = detect_uniform_grid(&nodes, &bands) {
            let mut ordered: Vec<InferredNode> = Vec::with_capacity(nodes.len());
            let mut slot: Vec<Option<InferredNode>> = nodes.into_iter().map(Some).collect();
            for band in bands {
                let mut row_items: Vec<InferredNode> = band
                    .into_iter()
                    .filter_map(|idx| slot[idx].take())
                    .collect();
                row_items.sort_by(|a, b| a.slide_rect.x.total_cmp(&b.slide_rect.x));
                ordered.extend(row_items);
            }
            return InferredNode {
                slide_rect: bounds,
                rel_rect: bounds,
                is_absolute: false,
                kind: InferredKind::Grid {
                    columns: cols,
                    gap_pt: gap,
                    children: ordered,
                },
            };
        }

        let mut slot: Vec<Option<InferredNode>> = nodes.into_iter().map(Some).collect();
        let mut col_children = Vec::with_capacity(bands.len());
        for band in bands {
            let sub: Vec<InferredNode> = band
                .into_iter()
                .filter_map(|idx| slot[idx].take())
                .collect();
            col_children.push(cluster_nodes(sub, depth + 1));
        }
        let gap_pt = average_vertical_gap(&col_children);
        return InferredNode {
            slide_rect: bounds,
            rel_rect: bounds,
            is_absolute: false,
            kind: InferredKind::Col {
                gap_pt,
                children: col_children,
            },
        };
    }

    // 2. Try vertical strip cut (Row)
    let strips = partition_by_x(&nodes);
    if strips.len() > 1 {
        let mut slot: Vec<Option<InferredNode>> = nodes.into_iter().map(Some).collect();
        let mut row_children = Vec::with_capacity(strips.len());
        for strip in strips {
            let sub: Vec<InferredNode> = strip
                .into_iter()
                .filter_map(|idx| slot[idx].take())
                .collect();
            row_children.push(cluster_nodes(sub, depth + 1));
        }
        let gap_pt = average_horizontal_gap(&row_children);
        return InferredNode {
            slide_rect: bounds,
            rel_rect: bounds,
            is_absolute: false,
            kind: InferredKind::Row {
                gap_pt,
                children: row_children,
            },
        };
    }

    // 3. Fallback: sort top-to-bottom in a Col
    nodes.sort_by(|a, b| {
        a.slide_rect
            .y
            .total_cmp(&b.slide_rect.y)
            .then_with(|| a.slide_rect.x.total_cmp(&b.slide_rect.x))
    });
    let gap_pt = average_vertical_gap(&nodes);
    InferredNode {
        slide_rect: bounds,
        rel_rect: bounds,
        is_absolute: false,
        kind: InferredKind::Col {
            gap_pt,
            children: nodes,
        },
    }
}

fn partition_by_y(nodes: &[InferredNode]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by(|&a, &b| nodes[a].slide_rect.y.total_cmp(&nodes[b].slide_rect.y));

    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut cur_end = f32::NEG_INFINITY;

    for idx in order {
        let r = nodes[idx].slide_rect;
        match groups.last_mut() {
            Some(group) if r.y < cur_end - BAND_GAP_TOLERANCE_PT => {
                group.push(idx);
                cur_end = cur_end.max(r.y + r.height);
            }
            _ => {
                groups.push(vec![idx]);
                cur_end = r.y + r.height;
            }
        }
    }
    groups
}

fn partition_by_x(nodes: &[InferredNode]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by(|&a, &b| nodes[a].slide_rect.x.total_cmp(&nodes[b].slide_rect.x));

    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut cur_end = f32::NEG_INFINITY;

    for idx in order {
        let r = nodes[idx].slide_rect;
        match groups.last_mut() {
            Some(group) if r.x < cur_end - BAND_GAP_TOLERANCE_PT => {
                group.push(idx);
                cur_end = cur_end.max(r.x + r.width);
            }
            _ => {
                groups.push(vec![idx]);
                cur_end = r.x + r.width;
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

    // Check column X alignment across rows within 10pt tolerance
    let mut first_row_xs: Vec<f32> = bands[0].iter().map(|&i| nodes[i].slide_rect.x).collect();
    first_row_xs.sort_by(|a, b| a.total_cmp(b));

    for band in &bands[1..] {
        let mut xs: Vec<f32> = band.iter().map(|&i| nodes[i].slide_rect.x).collect();
        xs.sort_by(|a, b| a.total_cmp(b));
        for (a, b) in first_row_xs.iter().zip(xs.iter()) {
            if (a - b).abs() > 10.0 {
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
    let mut sum = 0.0;
    let mut count = 0usize;
    for pair in nodes.windows(2) {
        let g = pair[1].slide_rect.y - (pair[0].slide_rect.y + pair[0].slide_rect.height);
        if g > 0.0 {
            sum += g;
            count += 1;
        }
    }
    if count > 0 { sum / count as f32 } else { 0.0 }
}

fn average_horizontal_gap(nodes: &[InferredNode]) -> f32 {
    let mut sum = 0.0;
    let mut count = 0usize;
    for pair in nodes.windows(2) {
        let g = pair[1].slide_rect.x - (pair[0].slide_rect.x + pair[0].slide_rect.width);
        if g > 0.0 {
            sum += g;
            count += 1;
        }
    }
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
        && (inner.width * inner.height) < (outer.width * outer.height) * 0.95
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
