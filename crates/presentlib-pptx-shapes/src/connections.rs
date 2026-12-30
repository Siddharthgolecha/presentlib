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
        from_site,
        to_site,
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
            ConnectionEndpoint {
                name: from.as_deref(),
                point: (sx, sy),
                overridden: x1.is_some() && y1.is_some(),
                site: *from_site,
            },
            names,
            diagram,
        );
        let end = bind_connection(
            em,
            ConnectionEndpoint {
                name: to.as_deref(),
                point: (tx, ty),
                overridden: x2.is_some() && y2.is_some(),
                site: *to_site,
            },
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

struct ConnectionEndpoint<'a> {
    name: Option<&'a str>,
    point: (f32, f32),
    overridden: bool,
    site: Option<u8>,
}

fn bind_connection(
    em: &mut SlideEmitter<'_>,
    endpoint: ConnectionEndpoint<'_>,
    names: &HashMap<&str, Option<&LayoutNode>>,
    diagram: &[LayoutNode],
) -> Option<Connection> {
    if endpoint.overridden && endpoint.site.is_none() {
        return None;
    }
    let (shape, site) = if let Some(id) = endpoint.name {
        let candidate = names.get(id).copied().flatten()?;
        let site = endpoint
            .site
            .or_else(|| native_connection_site(candidate, endpoint.point))?;
        (candidate, site)
    } else {
        diagram_target(diagram, endpoint.point)?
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
