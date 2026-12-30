//! Hybrid layout reconstruction: infers clean `<box>` cards, `<grid>`, `<row>`, and `<col>`
//! containers from absolute PPTX coordinates while preserving exact coordinates for overrides
//! and overlapping elements.
//!
//! Module map:
//! - [`cards`]: enclosing rectangles and groups become padded `<box>` nodes
//! - [`cluster`]: recursive row/column/grid clustering of flow nodes
//! - [`geometry`]: rectangle math and overlap partitioning

mod cards;
mod cluster;
mod geometry;

use presentlib_ir::ShapeKind;
use presentlib_layout::Rect;

use self::cards::absorb_cards;
use self::cluster::cluster_flow;
use self::geometry::{separate_overlaps, union_rects};
use crate::LayoutMode;
use crate::slide::{ElementPayload, ElementStyle, ParsedElement, ParsedSlide};

const MAX_ROOT_ALIGNMENT_SHIFT_PT: f32 = 48.0;
const MAX_ROW_SPACING_SHIFT_PT: f32 = 24.0;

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
        style: Box<ElementStyle>,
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

impl InferredNode {
    /// A non-absolute node spanning `bounds`.
    fn flow(bounds: Rect, kind: InferredKind) -> Self {
        Self {
            slide_rect: bounds,
            rel_rect: bounds,
            is_absolute: false,
            kind,
        }
    }
}

#[derive(Debug, Clone)]
pub struct InferredSlide {
    pub slide: ParsedSlide,
    pub padding_pt: (f32, f32, f32, f32),
    pub gap_pt: f32,
    pub background_children: Vec<InferredNode>,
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
        return exact_slide(slide);
    }

    // A plain, opaque, full-bleed first rectangle is equivalent to a slide fill.
    promote_full_bleed_background(&mut slide, slide_w, slide_h);

    // Pass 1: Absorb elements enclosed by card-like background rectangles
    let absorbed = absorb_cards(&slide.elements);

    // Pass 2: Separate significantly overlapping items into overlay_children
    let (flow_items, overlay_items) = separate_overlaps(absorbed);

    let padding_pt = content_padding(&flow_items, slide_w, slide_h);

    // Pass 3: Recursively cluster flow items into <grid>/<col>/<row>
    let (flow_children, root_gap) = cluster_flow(flow_items);
    // Preserve coordinates when a shared left edge or a uniform row gap would
    // move objects substantially.
    if mode == LayoutMode::Hybrid
        && flow_children.iter().any(|node| {
            node.slide_rect.x - padding_pt.3 > MAX_ROOT_ALIGNMENT_SHIFT_PT
                || has_irregular_row_spacing(node)
        })
    {
        return exact_slide(slide);
    }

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
        background_children: inherited_nodes(&slide),
        slide,
        padding_pt,
        gap_pt: root_gap,
        flow_children,
        overlay_children,
    }
}

fn has_irregular_row_spacing(node: &InferredNode) -> bool {
    let children = match &node.kind {
        InferredKind::Row { gap_pt, children } => {
            let mut x = node.slide_rect.x;
            for child in children {
                if (child.slide_rect.x - x).abs() > MAX_ROW_SPACING_SHIFT_PT {
                    return true;
                }
                x += child.slide_rect.width + gap_pt;
            }
            children
        }
        InferredKind::Col { children, .. }
        | InferredKind::Grid { children, .. }
        | InferredKind::Box { children, .. } => children,
        InferredKind::Leaf(_) => return false,
    };
    children.iter().any(has_irregular_row_spacing)
}

/// `Exact` layout: every element is pinned absolutely, nothing flows.
fn exact_slide(slide: ParsedSlide) -> InferredSlide {
    let overlay_children = slide
        .elements
        .iter()
        .cloned()
        .map(|el| build_exact_node(el, 0.0, 0.0))
        .collect();
    InferredSlide {
        background_children: inherited_nodes(&slide),
        slide,
        padding_pt: (0.0, 0.0, 0.0, 0.0),
        gap_pt: 0.0,
        flow_children: Vec::new(),
        overlay_children,
    }
}

fn inherited_nodes(slide: &ParsedSlide) -> Vec<InferredNode> {
    slide
        .inherited_elements
        .iter()
        .cloned()
        .map(|element| build_exact_node(element, 0.0, 0.0))
        .collect()
}

/// Slide padding `(top, right, bottom, left)` that places the flow content where it sits today.
fn content_padding(
    flow_items: &[InferredNode],
    slide_w: f32,
    slide_h: f32,
) -> (f32, f32, f32, f32) {
    match union_rects(flow_items.iter().map(|n| n.slide_rect)) {
        Some(b) => (
            b.y.max(0.0),
            (slide_w - (b.x + b.width)).max(0.0),
            (slide_h - (b.y + b.height)).max(0.0),
            b.x.max(0.0),
        ),
        None => (0.0, 0.0, 0.0, 0.0),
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
        || style.corner_radii_pt.is_some()
        || style.freeform.is_some()
        || style.box_shadow.is_some()
        || style.connector_target
        || style.authored_absolute
        || style.alt.is_some()
        || first.animate.is_some()
        || first.style.animation_target.is_some()
        || !first.style.animation_sequence.is_empty()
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
                    style: Box::new(el.style),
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

#[cfg(test)]
mod tests {
    use super::cards::MAX_CARD_DEPTH;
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
            source_layout: None,
            show_master_artwork: true,
            has_inherited_artwork: false,
            index: 0,
            hidden: false,
            name: None,
            notes: None,
            rich_notes: None,
            background: None,
            transition: None,
            advance: Default::default(),
            audio: Default::default(),
            inherited_elements: Vec::new(),
            elements,
            source_words: Vec::new(),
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
    fn hybrid_preserves_separate_heading_rows_with_uneven_gaps() {
        let elements = [(0.0, 26.0), (36.0, 310.0), (538.0, 26.0), (574.0, 314.0)]
            .into_iter()
            .map(|(x, width)| {
                rectangle(Rect {
                    x: x + 40.0,
                    y: 90.0,
                    width,
                    height: 26.0,
                })
            })
            .collect();
        let inferred = reconstruct_slide(slide(elements), LayoutMode::Hybrid, 960.0, 540.0);
        assert!(inferred.flow_children.is_empty());
        assert_eq!(inferred.overlay_children.len(), 4);
        let second_badge = &inferred.overlay_children[2];
        assert!(second_badge.is_absolute);
        assert_eq!(second_badge.rel_rect.x, 578.0);
        assert_eq!(second_badge.rel_rect.height, 26.0);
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
