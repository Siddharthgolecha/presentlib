use std::collections::HashMap;

use presentlib_ir::{ArrowHead, ConnectorRouting, ShapeKind};

use super::scope::{ParseContext, SlideScope};
use super::style::parse_shape_style;
use super::transform::GroupTransform;
use super::types::{ConnectorEnd, ElementPayload, ParsedConnector, ParsedElement};
use crate::theme::parse_xfrm_rect;
use crate::xml_util::XmlNode;

pub(super) fn parse_cxn_sp(
    cxn: &XmlNode,
    scope: &SlideScope<'_>,
    xform: GroupTransform,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedElement> {
    let inheritance = scope.inheritance;
    let cnvpr = cxn.child("nvCxnSpPr").and_then(|n| n.child("cNvPr"));
    let (spid, name) = SlideScope::identity(cnvpr);

    let sp_pr = cxn.child("spPr")?;
    let transform = sp_pr.child("xfrm")?;
    let raw_rect = parse_xfrm_rect(transform)?;
    let rect = xform.apply_rect(raw_rect);

    let style = parse_shape_style(
        Some(sp_pr),
        ctx.theme,
        inheritance.clr_map_override.as_ref(),
    );
    let vertical = rect.height > rect.width * 2.0;
    let thickness_pt = if style.border_width_pt > 0.0 {
        style.border_width_pt
    } else {
        1.0
    };
    let animate = scope.animation_for(spid, ctx);
    ctx.stats.shapes += 1;

    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: parse_attachment(cxn, sp_pr, transform, rect).map_or(
            ElementPayload::Divider {
                vertical,
                thickness_pt,
            },
            ElementPayload::Connector,
        ),
    })
}

fn parse_attachment(
    cxn: &XmlNode,
    properties: &XmlNode,
    transform: &XmlNode,
    rect: presentlib_layout::Rect,
) -> Option<ParsedConnector> {
    let nv = cxn.child("nvCxnSpPr")?.child("cNvCxnSpPr")?;
    let tail = nv.child("stCxn");
    let head = nv.child("endCxn");
    if tail.is_none() && head.is_none() {
        return None;
    }
    let flipped = |tag| matches!(transform.attr(tag), Some("1" | "true"));
    let (left, right) = if flipped("flipH") {
        (rect.x + rect.width, rect.x)
    } else {
        (rect.x, rect.x + rect.width)
    };
    let (top, bottom) = if flipped("flipV") {
        (rect.y + rect.height, rect.y)
    } else {
        (rect.y, rect.y + rect.height)
    };
    let endpoint = |value: Option<&XmlNode>, position| ConnectorEnd {
        position,
        reference: value.and_then(|node| node.attr("id")?.parse().ok()),
        site: value.and_then(|node| node.attr("idx")?.parse().ok()),
        anchor: None,
    };
    let routing = match properties
        .child("prstGeom")
        .and_then(|node| node.attr("prst"))
    {
        Some(name) if name.starts_with("bentConnector") => ConnectorRouting::Elbow,
        Some(name) if name.starts_with("curvedConnector") => ConnectorRouting::Curved,
        _ => ConnectorRouting::Straight,
    };
    let line = properties.child("ln");
    let arrow_at = |tag| {
        line.and_then(|line| line.child(tag))
            .and_then(|end| end.attr("type"))
            .is_some_and(|kind| kind != "none")
    };
    let arrow = match (arrow_at("headEnd"), arrow_at("tailEnd")) {
        (true, true) => ArrowHead::Both,
        (true, false) => ArrowHead::Start,
        (false, true) => ArrowHead::End,
        (false, false) => ArrowHead::None,
    };
    let dashed = line
        .and_then(|line| line.child("prstDash"))
        .and_then(|dash| dash.attr("val"))
        .is_some_and(|value| value != "solid");
    Some(ParsedConnector {
        ends: [endpoint(tail, (left, top)), endpoint(head, (right, bottom))],
        routing,
        arrow,
        dashed,
    })
}

/// Resolve DrawingML connection site indices into the matching Presentlib shape anchors.
pub(super) fn resolve_attachments(elements: &mut [ParsedElement]) {
    let mut candidates = HashMap::new();
    collect_shapes(elements, &mut candidates);
    let mut targets = std::collections::HashSet::new();
    resolve_sites(elements, &candidates, &mut targets);
    mark_targets(elements, &targets);
}

fn collect_shapes(elements: &[ParsedElement], map: &mut HashMap<u32, ShapeKind>) {
    for element in elements {
        match &element.payload {
            ElementPayload::Shape { kind, .. } => {
                if let Some(id) = element.spid {
                    map.insert(id, *kind);
                }
            }
            ElementPayload::Text(_) => {
                if let Some(id) = element.spid {
                    map.insert(id, ShapeKind::Rect);
                }
            }
            ElementPayload::Group { children } => collect_shapes(children, map),
            _ => {}
        }
    }
}

fn resolve_sites(
    elements: &mut [ParsedElement],
    shapes: &HashMap<u32, ShapeKind>,
    targets: &mut std::collections::HashSet<u32>,
) {
    for element in elements {
        match &mut element.payload {
            ElementPayload::Connector(connector) => {
                for end in &mut connector.ends {
                    end.anchor = end.reference.and_then(|id| {
                        let shape = shapes.get(&id)?;
                        let index = end.site?;
                        match shape {
                            ShapeKind::Ellipse | ShapeKind::Circle => {
                                [(0, "top"), (2, "left"), (4, "bottom"), (6, "right")]
                                    .into_iter()
                                    .find(|(site, _)| *site == index)
                                    .map(|(_, anchor)| anchor)
                            }
                            ShapeKind::Rect | ShapeKind::Rounded | ShapeKind::Diamond => {
                                ["top", "left", "bottom", "right"]
                                    .get(index as usize)
                                    .copied()
                            }
                            _ => None,
                        }
                    });
                    if let Some(id) = end.reference.filter(|_| end.anchor.is_some()) {
                        targets.insert(id);
                    } else {
                        end.reference = None;
                    }
                }
            }
            ElementPayload::Group { children } => resolve_sites(children, shapes, targets),
            _ => {}
        }
    }
}

fn mark_targets(elements: &mut [ParsedElement], targets: &std::collections::HashSet<u32>) {
    for element in elements {
        element.style.connector_target = element.spid.is_some_and(|id| targets.contains(&id));
        if let ElementPayload::Group { children } = &mut element.payload {
            mark_targets(children, targets);
        }
    }
}
