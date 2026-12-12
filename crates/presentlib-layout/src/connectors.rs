//! Connector endpoint resolution against laid-out node rectangles.

use std::collections::HashMap;

use presentlib_ir::{Diagnostic, DiagnosticLevel, NodeKind};

use crate::{LayoutNode, Rect};

/// Gap (pt) between the source box and the implied target when a connector has no `to`.
const DANGLING_TARGET_OFFSET_PT: f32 = 20.0;
/// Length (pt) of a connector with no resolvable end.
const DANGLING_LENGTH_PT: f32 = 40.0;

pub(crate) fn collect_id_rects(ln: &LayoutNode, map: &mut HashMap<String, Rect>) {
    if let Some(id) = &ln.node.id {
        map.insert(id.clone(), ln.rect);
    }
    for c in &ln.children {
        collect_id_rects(c, map);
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

pub(crate) fn resolve_connectors(
    ln: &mut LayoutNode,
    id_map: &HashMap<String, Rect>,
    slide_idx: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if ln.connector_points.is_some() {
        for c in &mut ln.children {
            resolve_connectors(c, id_map, slide_idx, diagnostics);
        }
        return;
    }

    if let NodeKind::Connector {
        from,
        to,
        from_anchor,
        to_anchor,
        x1,
        y1,
        x2,
        y2,
        ..
    } = &ln.node.kind
    {
        for (which, anchor) in [
            ("from", from_anchor.as_deref()),
            ("to", to_anchor.as_deref()),
        ] {
            if let Some(anchor) = anchor
                && !matches!(
                    anchor.to_ascii_lowercase().as_str(),
                    "top" | "bottom" | "left" | "right" | "center"
                )
            {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide_idx + 1),
                    node_id: ln.node.id.clone(),
                    span: ln.node.span,
                    message: format!("<connector> has unsupported {which} anchor '{anchor}'; using automatic side selection"),
                });
            }
        }
        if ln
            .connector_route
            .as_ref()
            .is_some_and(|r| r.points.len() > 2)
            && (from.is_some() || to.is_some())
        {
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide_idx + 1),
                node_id: ln.node.id.clone(),
                span: ln.node.span,
                message: "<connector> uses a custom multi-point route; native shape attachments are unavailable".into(),
            });
        }
        let mut from_r = None;
        let mut to_r = None;
        if let Some(fid) = from {
            if let Some(r) = id_map.get(fid) {
                from_r = Some(*r);
            } else {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide_idx + 1),
                    node_id: ln.node.id.clone(),
                    span: ln.node.span,
                    message: format!("<connector> references missing from='#{fid}'"),
                });
            }
        }
        if let Some(tid) = to {
            if let Some(r) = id_map.get(tid) {
                to_r = Some(*r);
            } else {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide_idx + 1),
                    node_id: ln.node.id.clone(),
                    span: ln.node.span,
                    message: format!("<connector> references missing to='#{tid}'"),
                });
            }
        }
        let (rx1, ry1) = match (x1, y1, from_r) {
            (Some(px), Some(py), _) => (*px, *py),
            (_, _, Some(fr)) => {
                let target = to_r.unwrap_or(Rect {
                    x: x2.unwrap_or(fr.x + fr.width + DANGLING_TARGET_OFFSET_PT),
                    y: y2.unwrap_or(fr.y + fr.height * 0.5),
                    width: 0.0,
                    height: 0.0,
                });
                anchor_point(fr, from_anchor.as_deref(), target)
            }
            _ => (x1.unwrap_or(ln.rect.x), y1.unwrap_or(ln.rect.y)),
        };
        let (rx2, ry2) = match (x2, y2, to_r) {
            (Some(px), Some(py), _) => (*px, *py),
            (_, _, Some(tr)) => {
                let source = from_r.unwrap_or(Rect {
                    x: rx1,
                    y: ry1,
                    width: 0.0,
                    height: 0.0,
                });
                anchor_point(tr, to_anchor.as_deref(), source)
            }
            _ => (x2.unwrap_or(rx1 + DANGLING_LENGTH_PT), y2.unwrap_or(ry1)),
        };
        ln.connector_points = Some((rx1, ry1, rx2, ry2));
        ln.rect = Rect {
            x: rx1.min(rx2),
            y: ry1.min(ry2),
            width: (rx2 - rx1).abs().max(1.0),
            height: (ry2 - ry1).abs().max(1.0),
        };
    }
    for c in &mut ln.children {
        resolve_connectors(c, id_map, slide_idx, diagnostics);
    }
}
