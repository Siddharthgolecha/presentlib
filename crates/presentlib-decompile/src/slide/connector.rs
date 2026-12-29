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

    let connector = parse_attachment(cxn, sp_pr, transform, rect, name.as_deref());
    Some(ParsedElement {
        spid,
        name,
        rect,
        style,
        animate,
        payload: connector.map_or(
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
    name: Option<&str>,
) -> Option<ParsedConnector> {
    let nv = cxn.child("nvCxnSpPr")?.child("cNvCxnSpPr")?;
    let tail = nv.child("stCxn");
    let head = nv.child("endCxn");
    if tail.is_none() && head.is_none() && name == Some("divider") {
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
    let cx = rect.x + rect.width / 2.0;
    let cy = rect.y + rect.height / 2.0;
    let angle = (transform.attr_f32("rot").unwrap_or(0.0) / 60000.0).to_radians();
    let (sin, cos) = angle.sin_cos();
    let rotate = |(x, y): (f32, f32)| {
        (
            cx + (x - cx) * cos - (y - cy) * sin,
            cy + (x - cx) * sin + (y - cy) * cos,
        )
    };
    let bend = properties
        .child("prstGeom")
        .filter(|geom| geom.attr("prst") == Some("bentConnector3"))
        .and_then(|geom| geom.child("avLst"))
        .and_then(|guides| {
            guides
                .children_named("gd")
                .find(|guide| guide.attr("name") == Some("adj1"))
        })
        .and_then(|guide| {
            guide
                .attr("fmla")?
                .strip_prefix("val ")?
                .parse::<f32>()
                .ok()
        })
        .map(|value| value / presentlib_ir::units::OOXML_PCT_UNITS)
        .filter(|value| (0.0..=1.0).contains(value) && (*value - 0.5).abs() > 0.00001);
    let (arrow, arrow_attrs, dashed) = line_style(properties);
    Some(ParsedConnector {
        ends: [
            endpoint(tail, rotate((left, top))),
            endpoint(head, rotate((right, bottom))),
        ],
        routing,
        arrow,
        arrow_attrs,
        dashed,
        points: Vec::new(),
        bend,
    })
}

fn line_style(properties: &XmlNode) -> (ArrowHead, Vec<(&'static str, String)>, bool) {
    let line = properties.child("ln");
    let mut sides = [false; 2];
    let mut attrs = Vec::new();
    for (side, (tag, html)) in [
        (
            "headEnd",
            ["arrow-start", "arrow-start-width", "arrow-start-length"],
        ),
        (
            "tailEnd",
            ["arrow-end", "arrow-end-width", "arrow-end-length"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if let Some(end) = line.and_then(|line| line.child(tag))
            && let Some(kind) = end.attr("type").filter(|kind| *kind != "none")
        {
            sides[side] = true;
            let kind = if kind == "arrow" { "open" } else { kind };
            attrs.push((html[0], kind.to_owned()));
            for (xml, html) in ["w", "len"].into_iter().zip(&html[1..]) {
                if let Some(value) = end.attr(xml) {
                    let size = match value {
                        "sm" => "small",
                        "med" => "medium",
                        "lg" => "large",
                        _ => continue,
                    };
                    attrs.push((*html, size.to_owned()));
                }
            }
        }
    }
    let arrow = match sides {
        [true, true] => ArrowHead::Both,
        [true, false] => ArrowHead::Start,
        [false, true] => ArrowHead::End,
        [false, false] => ArrowHead::None,
    };
    let dashed = line
        .and_then(|line| line.child("prstDash"))
        .and_then(|dash| dash.attr("val"))
        .is_some_and(|value| value != "solid");
    (arrow, attrs, dashed)
}

pub(super) fn parse_custom_route(
    properties: &XmlNode,
    rect: presentlib_layout::Rect,
) -> Option<ParsedConnector> {
    let mut paths = properties
        .child("custGeom")?
        .child("pathLst")?
        .children_named("path");
    let path = paths.next()?;
    if paths.next().is_some() || path.attr("fill") != Some("none") {
        return None;
    }
    let w = path.attr_f32("w")?.max(1.0);
    let h = path.attr_f32("h")?.max(1.0);
    let mut points = Vec::new();
    for (index, command) in path.children_elements().enumerate() {
        let expected = if index == 0 { "moveTo" } else { "lnTo" };
        if command.local_name != expected || index >= 512 {
            return None;
        }
        let pt = command.child("pt")?;
        points.push((
            rect.x + pt.attr_f32("x")? / w * rect.width,
            rect.y + pt.attr_f32("y")? / h * rect.height,
        ));
    }
    if points.len() < 2 {
        return None;
    }
    let endpoint = |position| ConnectorEnd {
        position,
        reference: None,
        site: None,
        anchor: None,
    };
    let (arrow, arrow_attrs, dashed) = line_style(properties);
    Some(ParsedConnector {
        ends: [endpoint(points[0]), endpoint(*points.last()?)],
        routing: ConnectorRouting::Elbow,
        arrow,
        arrow_attrs,
        points,
        bend: None,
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

#[derive(Clone, Copy)]
struct ConnectorShape {
    kind: ShapeKind,
    custom_geometry: bool,
}

fn collect_shapes(elements: &[ParsedElement], map: &mut HashMap<u32, ConnectorShape>) {
    for element in elements {
        match &element.payload {
            ElementPayload::Shape { kind, .. } => {
                if let Some(id) = element.spid {
                    map.insert(
                        id,
                        ConnectorShape {
                            kind: *kind,
                            custom_geometry: element.style.freeform.is_some(),
                        },
                    );
                }
            }
            ElementPayload::Text(_) => {
                if let Some(id) = element.spid {
                    map.insert(
                        id,
                        ConnectorShape {
                            kind: ShapeKind::Rect,
                            custom_geometry: false,
                        },
                    );
                }
            }
            ElementPayload::Group { children } => collect_shapes(children, map),
            _ => {}
        }
    }
}

fn resolve_sites(
    elements: &mut [ParsedElement],
    shapes: &HashMap<u32, ConnectorShape>,
    targets: &mut std::collections::HashSet<u32>,
) {
    for element in elements {
        match &mut element.payload {
            ElementPayload::Connector(connector) => {
                for end in &mut connector.ends {
                    end.anchor = end.reference.and_then(|id| {
                        let shape = shapes.get(&id)?;
                        if shape.custom_geometry {
                            return None;
                        }
                        let index = end.site?;
                        match shape.kind {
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
                    let indexed_custom_site = end.reference.is_some_and(|id| {
                        shapes
                            .get(&id)
                            .is_some_and(|shape| shape.custom_geometry && end.site.is_some())
                    });
                    if let Some(id) = end
                        .reference
                        .filter(|_| end.anchor.is_some() || indexed_custom_site)
                    {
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
