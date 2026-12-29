//! Connector endpoint resolution against laid-out node rectangles.

use std::collections::HashMap;

use presentlib_ir::{ConnectorRoute, ConnectorRouting, Node, NodeKind, ShapeKind};
use presentlib_style::Display;

use crate::diagnostics::SlideDiagnostics;
use crate::{LayoutNode, Rect};

/// Gap (pt) between the source box and the implied target when a connector has no `to`.
const DANGLING_TARGET_OFFSET_PT: f32 = 20.0;
/// Length (pt) of a connector with no resolvable end.
const DANGLING_LENGTH_PT: f32 = 40.0;

#[derive(Clone, Copy)]
pub(crate) struct AttachmentTarget {
    rect: Rect,
    rotate: f32,
    flip_v: bool,
}

impl AttachmentTarget {
    fn from_node(node: &LayoutNode) -> Self {
        Self {
            rect: node.picture_frame(),
            rotate: node.style.rotate_deg,
            flip_v: node.style.flip_v,
        }
    }

    fn anchor(self, anchor: Option<&str>, other: Rect) -> (f32, f32) {
        if self.rotate.abs() <= 0.01 && !self.flip_v {
            return anchor_point(self.rect, anchor, other);
        }
        let cx = self.rect.x + self.rect.width / 2.0;
        let cy = self.rect.y + self.rect.height / 2.0;
        let dx = other.x + other.width / 2.0 - cx;
        let dy = other.y + other.height / 2.0 - cy;
        let (sin, cos) = self.rotate.to_radians().sin_cos();
        let flip = if self.flip_v { -1.0 } else { 1.0 };
        let local_other = Rect {
            x: cx + dx * cos + dy * sin,
            y: cy + (-dx * sin + dy * cos) * flip,
            width: 0.0,
            height: 0.0,
        };
        self.paint_point(anchor_point(self.rect, anchor, local_other))
    }

    fn paint_point(self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.rotate.abs() <= 0.01 && !self.flip_v {
            return (x, y);
        }
        let cx = self.rect.x + self.rect.width / 2.0;
        let cy = self.rect.y + self.rect.height / 2.0;
        let dx = x - cx;
        let dy = (y - cy) * if self.flip_v { -1.0 } else { 1.0 };
        let (sin, cos) = self.rotate.to_radians().sin_cos();
        (cx + dx * cos - dy * sin, cy + dx * sin + dy * cos)
    }
}

pub(crate) fn collect_id_rects(ln: &LayoutNode, map: &mut HashMap<String, AttachmentTarget>) {
    if let Some(id) = &ln.node.id {
        map.insert(id.clone(), AttachmentTarget::from_node(ln));
    }
    for c in &ln.children {
        collect_id_rects(c, map);
    }
}

/// The DrawingML connection site at a cardinal point, for supported shape presets.
pub fn native_connection_site(node: &LayoutNode, point: (f32, f32)) -> Option<u8> {
    let target = AttachmentTarget::from_node(node);
    let sites = match node.node.kind {
        NodeKind::Shape {
            shape: ShapeKind::Ellipse | ShapeKind::Circle,
            ..
        } => [0, 2, 4, 6],
        NodeKind::Shape {
            shape: ShapeKind::Rect | ShapeKind::Rounded | ShapeKind::Diamond,
            ..
        }
        | NodeKind::Text { .. }
        | NodeKind::Bullets { .. }
        | NodeKind::Box { .. }
        | NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. } => [0, 1, 2, 3],
        _ => return None,
    };
    let r = target.rect;
    let cx = r.x + r.width / 2.0;
    let cy = r.y + r.height / 2.0;
    let edges = [
        (cx, r.y),
        (r.x, cy),
        (cx, r.y + r.height),
        (r.x + r.width, cy),
    ];
    edges
        .into_iter()
        .map(|p| target.paint_point(p))
        .zip(sites)
        .find(|((x, y), _)| (x - point.0).abs() <= 0.06 && (y - point.1).abs() <= 0.06)
        .map(|(_, site)| site)
}

pub(crate) fn diagnose_attachments(root: &LayoutNode, diag: &mut SlideDiagnostics<'_>) {
    let mut targets = HashMap::new();
    let mut connectors = Vec::new();
    collect_attachments(root, &mut targets, &mut connectors);
    for connector in connectors {
        diagnose_connector_attachments(connector, &targets, diag);
    }
}

/// Warn for each referenced (non-overridden) end of `connector` that cannot attach to a unique
/// native shape connection site.
fn diagnose_connector_attachments(
    connector: &LayoutNode,
    targets: &HashMap<&str, Option<&LayoutNode>>,
    diag: &mut SlideDiagnostics<'_>,
) {
    let NodeKind::Connector {
        from,
        to,
        from_site,
        to_site,
        x1,
        y1,
        x2,
        y2,
        ..
    } = &connector.node.kind
    else {
        return;
    };
    let Some((sx, sy, tx, ty)) = connector.connector_points else {
        return;
    };
    for (side, name, point, overridden, explicit_site) in [
        (
            "from",
            from.as_deref(),
            (sx, sy),
            x1.is_some() && y1.is_some(),
            *from_site,
        ),
        (
            "to",
            to.as_deref(),
            (tx, ty),
            x2.is_some() && y2.is_some(),
            *to_site,
        ),
    ] {
        if let Some(name) = name
            && !overridden
            && explicit_site.is_none()
            && let Some(target) = targets.get(name)
            && target
                .and_then(|node| native_connection_site(node, point))
                .is_none()
        {
            diag.warn(
                &connector.node,
                format!("<connector> {side}='#{name}' cannot attach to a unique native shape site"),
            );
        }
    }
}

fn collect_attachments<'a>(
    node: &'a LayoutNode,
    targets: &mut HashMap<&'a str, Option<&'a LayoutNode>>,
    connectors: &mut Vec<&'a LayoutNode>,
) {
    if let Some(id) = node.node.id.as_deref() {
        let target = (node.style.display != Display::None).then_some(node);
        targets
            .entry(id)
            .and_modify(|entry| *entry = None)
            .or_insert(target);
    }
    if node.style.display == Display::None {
        return;
    }
    if matches!(node.node.kind, NodeKind::Connector { .. }) {
        connectors.push(node);
    }
    for child in &node.children {
        collect_attachments(child, targets, connectors);
    }
}

fn anchor_point(r: Rect, anchor: Option<&str>, other: Rect) -> (f32, f32) {
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    match anchor.map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("top") => (cx, r.y),
        Some("bottom") => (cx, r.y + r.height),
        Some("left") => (r.x, cy),
        Some("right") => (r.x + r.width, cy),
        Some("center") => (cx, cy),
        _ => {
            let ocx = other.x + other.width * 0.5;
            let ocy = other.y + other.height * 0.5;
            let dx = ocx - cx;
            let dy = ocy - cy;
            if dx.abs() >= dy.abs() {
                if dx >= 0.0 {
                    (r.x + r.width, cy)
                } else {
                    (r.x, cy)
                }
            } else if dy >= 0.0 {
                (cx, r.y + r.height)
            } else {
                (cx, r.y)
            }
        }
    }
}

/// Rect of the node a connector's `attr` (`from` or `to`) references; a dangling reference is
/// reported as a warning.
fn lookup_endpoint(
    reference: Option<&str>,
    attr: &str,
    connector: &Node,
    id_map: &HashMap<String, AttachmentTarget>,
    diag: &mut SlideDiagnostics<'_>,
) -> Option<AttachmentTarget> {
    let id = reference?;
    let rect = id_map.get(id).copied();
    if rect.is_none() {
        diag.warn(
            connector,
            format!("<connector> references missing {attr}='#{id}'"),
        );
    }
    rect
}

/// One end of a connector as authored: explicit coordinates, referenced rect and anchor side.
#[derive(Clone, Copy)]
struct ConnectorEnd<'a> {
    x: Option<f32>,
    y: Option<f32>,
    target: Option<AttachmentTarget>,
    anchor: Option<&'a str>,
}

/// Anchor names `anchor_point` understands; anything else falls back to automatic selection.
fn is_supported_anchor(anchor: &str) -> bool {
    matches!(
        anchor.to_ascii_lowercase().as_str(),
        "top" | "bottom" | "left" | "right" | "center"
    )
}

fn warn_unsupported_anchors(
    connector: &Node,
    from_anchor: Option<&str>,
    to_anchor: Option<&str>,
    diag: &mut SlideDiagnostics<'_>,
) {
    for (which, anchor) in [("from", from_anchor), ("to", to_anchor)] {
        if let Some(anchor) = anchor
            && !is_supported_anchor(anchor)
        {
            diag.warn(
                connector,
                format!(
                    "<connector> has unsupported {which} anchor '{anchor}'; using automatic side selection"
                ),
            );
        }
    }
}

/// Start point: explicit coordinates win, then the anchor on the `from` rect, then `fallback`.
fn resolve_start(from: ConnectorEnd<'_>, to: ConnectorEnd<'_>, fallback: (f32, f32)) -> (f32, f32) {
    match (from.x, from.y, from.target) {
        (Some(px), Some(py), _) => (px, py),
        (_, _, Some(fr)) => {
            let target = to.target.map(|t| t.rect).unwrap_or(Rect {
                x: to
                    .x
                    .unwrap_or(fr.rect.x + fr.rect.width + DANGLING_TARGET_OFFSET_PT),
                y: to.y.unwrap_or(fr.rect.y + fr.rect.height * 0.5),
                width: 0.0,
                height: 0.0,
            });
            fr.anchor(from.anchor, target)
        }
        _ => (from.x.unwrap_or(fallback.0), from.y.unwrap_or(fallback.1)),
    }
}

/// End point: explicit coordinates win, then the anchor on the `to` rect, then a short
/// horizontal stub from `start`.
fn resolve_end(to: ConnectorEnd<'_>, from: ConnectorEnd<'_>, start: (f32, f32)) -> (f32, f32) {
    match (to.x, to.y, to.target) {
        (Some(px), Some(py), _) => (px, py),
        (_, _, Some(tr)) => {
            let source = from.target.map(|t| t.rect).unwrap_or(Rect {
                x: start.0,
                y: start.1,
                width: 0.0,
                height: 0.0,
            });
            tr.anchor(to.anchor, source)
        }
        _ => (
            to.x.unwrap_or(start.0 + DANGLING_LENGTH_PT),
            to.y.unwrap_or(start.1),
        ),
    }
}

pub(crate) fn resolve_connectors(
    ln: &mut LayoutNode,
    id_map: &HashMap<String, AttachmentTarget>,
    diag: &mut SlideDiagnostics<'_>,
) {
    resolve_connector_tree(ln, id_map, diag, (0.0, 0.0));
}

fn resolve_connector_tree(
    ln: &mut LayoutNode,
    id_map: &HashMap<String, AttachmentTarget>,
    diag: &mut SlideDiagnostics<'_>,
    origin: (f32, f32),
) {
    if ln.connector_points.is_none() {
        resolve_connector(ln, id_map, diag, origin);
    }
    let origin = if ln.node.grouped {
        (ln.rect.x, ln.rect.y)
    } else {
        origin
    };
    for child in &mut ln.children {
        resolve_connector_tree(child, id_map, diag, origin);
    }
}

/// Resolve this node's endpoints and bounding rect if it is a connector; other nodes are left
/// untouched.
fn resolve_connector(
    ln: &mut LayoutNode,
    id_map: &HashMap<String, AttachmentTarget>,
    diag: &mut SlideDiagnostics<'_>,
    (ox, oy): (f32, f32),
) {
    let NodeKind::Connector {
        from,
        to,
        from_anchor,
        to_anchor,
        x1,
        y1,
        x2,
        y2,
        routing,
        ..
    } = &ln.node.kind
    else {
        return;
    };
    warn_unsupported_anchors(&ln.node, from_anchor.as_deref(), to_anchor.as_deref(), diag);
    if ln
        .connector_route
        .as_ref()
        .is_some_and(|r| r.points.len() > 2)
        && (from.is_some() || to.is_some())
    {
        diag.warn(
            &ln.node,
            "<connector> uses a custom multi-point route; native shape attachments are unavailable",
        );
    }
    let from_end = ConnectorEnd {
        x: x1.map(|v| v + ox),
        y: y1.map(|v| v + oy),
        target: lookup_endpoint(from.as_deref(), "from", &ln.node, id_map, diag),
        anchor: from_anchor.as_deref(),
    };
    let to_end = ConnectorEnd {
        x: x2.map(|v| v + ox),
        y: y2.map(|v| v + oy),
        target: lookup_endpoint(to.as_deref(), "to", &ln.node, id_map, diag),
        anchor: to_anchor.as_deref(),
    };
    let explicit_route = ln.node.attrs.get("points").and_then(|value| {
        let points = value
            .split_ascii_whitespace()
            .map(|pair| {
                let (x, y) = pair.split_once(',')?;
                let x: f32 = x.parse().ok()?;
                let y: f32 = y.parse().ok()?;
                (x.is_finite() && y.is_finite()).then_some((x + ox, y + oy))
            })
            .take(513)
            .collect::<Option<Vec<_>>>()?;
        (2..=512).contains(&points.len()).then_some(points)
    });
    let ((rx1, ry1), (rx2, ry2)) = if let Some(points) = explicit_route {
        let ends = (points[0], points[points.len() - 1]);
        ln.connector_route = Some(ConnectorRoute {
            points,
            label_at: None,
        });
        ends
    } else {
        if ln.node.attrs.contains_key("points") {
            diag.warn(
                &ln.node,
                "<connector> points must contain between 2 and 512 finite x,y pairs",
            );
        }
        let start = resolve_start(from_end, to_end, (ln.rect.x, ln.rect.y));
        (start, resolve_end(to_end, from_end, start))
    };
    if *routing == ConnectorRouting::Elbow && ln.connector_route.is_none() {
        let start = (rx1, ry1);
        let end = (rx2, ry2);
        let vertical = |endpoint: ConnectorEnd<'_>, point| {
            let target = endpoint.target?;
            if endpoint.x.is_some() && endpoint.y.is_some() {
                return None;
            }
            for side in ["top", "bottom", "left", "right"] {
                if target.anchor(Some(side), target.rect) == point {
                    return Some(matches!(side, "top" | "bottom"));
                }
            }
            None
        };
        let vertical_start = vertical(from_end, start);
        let vertical_end = vertical(to_end, end);
        let first = vertical_start.or(vertical_end).unwrap_or(false);
        let last = vertical_end.unwrap_or(first);
        let authored_bend = ln
            .node
            .attrs
            .get("elbow-bend")
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (0.0..=1.0).contains(value));
        let bend = authored_bend.unwrap_or(0.5);
        let mx = rx1 + (rx2 - rx1) * bend;
        let my = ry1 + (ry2 - ry1) * bend;
        let points = match (first, last) {
            (true, true) => vec![start, (rx1, my), (rx2, my), end],
            (false, false) => vec![start, (mx, ry1), (mx, ry2), end],
            (true, false) => vec![start, (rx1, ry2), end],
            (false, true) => vec![start, (rx2, ry1), end],
        };
        if vertical_start.is_some() || vertical_end.is_some() || authored_bend.is_some() {
            ln.connector_route = Some(ConnectorRoute {
                points,
                label_at: None,
            });
        }
    }
    ln.connector_points = Some((rx1, ry1, rx2, ry2));
    ln.rect = Rect {
        x: rx1.min(rx2),
        y: ry1.min(ry2),
        width: (rx2 - rx1).abs().max(1.0),
        height: (ry2 - ry1).abs().max(1.0),
    };
}
