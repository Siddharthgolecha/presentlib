//! Card absorption: rectangles that enclose other elements, and `<p:grpSp>` groups, become
//! padded `<box>` nodes.

use presentlib_ir::ShapeKind;

use super::cluster::cluster_flow;
use super::geometry::{encloses, into_absolute, separate_overlaps, union_rects};
use super::{InferredKind, InferredNode};
use crate::slide::{ElementPayload, ParsedElement};

/// Slack (pt) when deciding that a rectangle encloses another element.
const ENCLOSE_TOLERANCE_PT: f32 = 4.0;
/// Minimum size (pt) for a rectangle to count as a card background.
const CARD_MIN_WIDTH_PT: f32 = 60.0;
const CARD_MIN_HEIGHT_PT: f32 = 40.0;
/// Recursion limit for nested cards and groups.
pub(super) const MAX_CARD_DEPTH: usize = 16;

/// Wraps enclosed elements into card/group boxes; everything else becomes a flow leaf.
pub(super) fn absorb_cards(elements: &[ParsedElement]) -> Vec<InferredNode> {
    absorb_cards_at(elements, 0)
}

fn absorb_cards_at(elements: &[ParsedElement], depth: usize) -> Vec<InferredNode> {
    let mut consumed = vec![false; elements.len()];
    let mut result = Vec::new();

    for (i, el) in elements.iter().enumerate() {
        if consumed[i] {
            continue;
        }
        consumed[i] = true;

        if el.style.authored_absolute {
            result.push(super::build_exact_node(el.clone(), 0.0, 0.0));
        } else if let ElementPayload::Group { children } = &el.payload {
            result.push(group_node(el, children, depth));
        } else if let Some(card) = take_card(elements, i, &mut consumed, depth) {
            result.push(card);
        } else {
            result.push(leaf_node(el));
        }
    }

    result
}

/// A non-absolute leaf node at the element's own rectangle.
fn leaf_node(el: &ParsedElement) -> InferredNode {
    InferredNode::flow(el.rect, InferredKind::Leaf(Box::new(el.clone())))
}

/// If `elements[card]` is a card background enclosing later elements, consumes them and
/// returns the card box.
fn take_card(
    elements: &[ParsedElement],
    card: usize,
    consumed: &mut [bool],
    depth: usize,
) -> Option<InferredNode> {
    let el = &elements[card];
    if depth >= MAX_CARD_DEPTH || !is_card_background(el) {
        return None;
    }
    let inside = enclosed_indices(elements, card, consumed);
    if inside.is_empty() {
        return None;
    }
    let inside_els: Vec<ParsedElement> = inside
        .into_iter()
        .map(|j| {
            consumed[j] = true;
            elements[j].clone()
        })
        .collect();
    Some(card_node(el, &inside_els, depth))
}

/// A group element becomes a `<box group>`; its overlapping children stay absolute.
fn group_node(el: &ParsedElement, children: &[ParsedElement], depth: usize) -> InferredNode {
    if el.style.rotate_deg != 0.0 {
        return super::build_exact_node(el.clone(), 0.0, 0.0);
    }
    if children
        .iter()
        .any(|child| matches!(child.payload, ElementPayload::Connector(_)))
    {
        let mut group = super::build_exact_node(el.clone(), 0.0, 0.0);
        // The group can still flow with siblings. Its connector network uses the original
        // local offsets so the layout does not move the connected shapes within the group.
        group.is_absolute = false;
        return group;
    }
    let inner = if depth < MAX_CARD_DEPTH {
        absorb_cards_at(children, depth + 1)
    } else {
        children.iter().map(leaf_node).collect()
    };
    let (strips, inner): (Vec<_>, Vec<_>) = inner.into_iter().partition(|child| {
        matches!(&child.kind, InferredKind::Leaf(element) if element.name.as_deref() == Some("border-side"))
    });
    let anchored = !strips.is_empty();
    let (mut kids, gap) = arrange_children(inner);
    kids.extend(into_absolute(strips));
    let mut group = InferredNode::flow(
        el.rect,
        InferredKind::Box {
            grouped: true,
            style: Box::new(el.style.clone()),
            padding_pt: (0.0, 0.0, 0.0, 0.0),
            gap_pt: gap,
            children: kids,
        },
    );
    // Side-border geometry is relative to the exact frame of the exported shape.
    group.is_absolute = anchored;
    group
}

/// A filled or bordered rectangle without text that is big enough to hold content.
fn is_card_background(el: &ParsedElement) -> bool {
    el.style.freeform.is_none()
        && !el.style.connector_target
        && el.style.animation_target.is_none()
        && el.style.animation_sequence.is_empty()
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
        .filter(|&j| {
            !consumed[j]
                && !elements[j].style.authored_absolute
                && encloses(rect, elements[j].rect, ENCLOSE_TOLERANCE_PT)
        })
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

    let (kids, gap) = arrange_children(inner_nodes);
    InferredNode::flow(
        rect,
        InferredKind::Box {
            grouped: false,
            style: Box::new(card.style.clone()),
            padding_pt: (pad_t, pad_r, pad_b, pad_l),
            gap_pt: gap,
            children: kids,
        },
    )
}

/// Clusters the non-overlapping nodes into flow children (plus their gap) and appends the
/// overlapping ones as absolutely positioned children.
fn arrange_children(nodes: Vec<InferredNode>) -> (Vec<InferredNode>, f32) {
    let (flow, overlapping) = separate_overlaps(nodes);
    let (mut kids, gap) = cluster_flow(flow);
    kids.extend(into_absolute(overlapping));
    (kids, gap)
}
