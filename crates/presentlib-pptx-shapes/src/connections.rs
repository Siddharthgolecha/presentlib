//! Reserve IDs only for shape targets of native connectors.

use std::collections::HashMap;

use presentlib_ir::NodeKind;
use presentlib_layout::{LayoutNode, native_connection_site};
use presentlib_pptx_core::{Connection, SlideEmitter};
use presentlib_style::Display;

use crate::shapes::connector_can_attach;

/// Visit in document order so reservation is stable across renders.
fn visible(node: &LayoutNode) -> bool {
    node.style.display != Display::None
}

pub fn reserve_shape_ids(em: &mut SlideEmitter<'_>, nodes: &[LayoutNode]) {
    let mut authored = HashMap::new();
    collect_names(nodes, &mut authored);
    for node in nodes.iter().filter(|node| visible(node)) {
        reserve_connections(em, node, &authored, &[]);
    }
}

fn collect_names<'a>(
    nodes: &'a [LayoutNode],
    names: &mut HashMap<&'a str, Option<&'a LayoutNode>>,
) {
    for node in nodes.iter().filter(|node| visible(node)) {
        if let Some(id) = node.node.id.as_deref() {
            names
                .entry(id)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(node));
        }
        collect_names(&node.children, names);
    }
}

fn reserve_connections(
    em: &mut SlideEmitter<'_>,
    node: &LayoutNode,
    names: &HashMap<&str, Option<&LayoutNode>>,
    diagram: &[LayoutNode],
) {
    if let NodeKind::Connector {
        from,
        to,
        x1,
        y1,
        x2,
        y2,
        routing,
        ..
    } = &node.node.kind
        && let Some((sx, sy, tx, ty)) = node.connector_points
        && connector_can_attach(node.connector_route.as_ref(), *routing)
    {
        let start = bind_connection(
            em,
            from.as_deref(),
            (sx, sy),
            x1.is_some() && y1.is_some(),
            names,
            diagram,
        );
        let end = bind_connection(
            em,
            to.as_deref(),
            (tx, ty),
            x2.is_some() && y2.is_some(),
            names,
            diagram,
        );
        em.set_connections(node, [start, end]);
    }
    let diagram = if matches!(node.node.kind, NodeKind::Diagram { .. }) {
        if node
            .node
            .attrs
            .get("engine")
            .is_none_or(|engine| engine == "presentlib")
        {
            node.children.as_slice()
        } else {
            &[]
        }
    } else {
        diagram
    };
    for child in node.children.iter().filter(|node| visible(node)) {
        reserve_connections(em, child, names, diagram);
    }
}

fn bind_connection(
    em: &mut SlideEmitter<'_>,
    name: Option<&str>,
    point: (f32, f32),
    overridden: bool,
    names: &HashMap<&str, Option<&LayoutNode>>,
    diagram: &[LayoutNode],
) -> Option<Connection> {
    if overridden {
        return None;
    }
    let (shape, site) = if let Some(id) = name {
        let candidate = names.get(id).copied().flatten()?;
        let site = native_connection_site(candidate, point)?;
        (candidate, site)
    } else {
        diagram_target(diagram, point)?
    };
    let id = em.reserve_shape(shape);
    Some(Connection { id, site })
}

fn diagram_target(diagram: &[LayoutNode], point: (f32, f32)) -> Option<(&LayoutNode, u8)> {
    let mut matches = diagram
        .iter()
        .filter(|shape| visible(shape))
        .filter_map(|shape| {
            if !matches!(shape.node.kind, NodeKind::Shape { .. }) {
                return None;
            }
            native_connection_site(shape, point).map(|site| (shape, site))
        });
    let matched = matches.next()?;
    matches.next().is_none().then_some(matched)
}
