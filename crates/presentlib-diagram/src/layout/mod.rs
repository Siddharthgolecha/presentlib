//! Layered (Sugiyama-style) flowchart layout: layering, dummy nodes, ordering, coordinates,
//! centre-side ports and shared orthogonal channels, then emission.

mod coords;
mod emit;
mod layered;
mod layering;
mod ordering;
mod placement;
mod ports;
mod routing;

use presentlib_ir::Theme;

use crate::flowchart::{FlowDir, FlowGraph};
use crate::{DiagramElement, DiagramError};
use emit::{EmitContext, Palette, emit_connectors, emit_nodes, emit_subgraphs};
use layered::LayeredGraph;
use ordering::minimize_crossings;
use placement::{FitTransform, node_sizes, subgraph_bounds};
use routing::{Orientation, build_geometry};

type Rect = (f32, f32, f32, f32);

/// Layered Sugiyama-style layout of a flowchart, scaled to fit `(target_w, target_h)`.
pub(crate) fn layout_flowchart(
    graph: &FlowGraph,
    target_w: f32,
    target_h: f32,
    theme: &Theme,
) -> Result<Vec<DiagramElement>, DiagramError> {
    if graph.nodes.is_empty() {
        return Ok(Vec::new());
    }

    let mut layered = LayeredGraph::build(graph)?;
    let (up, down) = layered.adjacency();
    minimize_crossings(&mut layered.layers, &up, &down);

    let horizontal = matches!(graph.dir, FlowDir::LeftRight | FlowDir::RightLeft);
    let reversed = matches!(graph.dir, FlowDir::BottomTop | FlowDir::RightLeft);
    let geometry = build_geometry(
        graph,
        &layered,
        &node_sizes(graph),
        Orientation {
            horizontal,
            reversed,
        },
    );
    let sg_rects = subgraph_bounds(graph, &geometry.rects);
    let fit = FitTransform::new(&geometry.extents(), &sg_rects, target_w, target_h);

    let palette = Palette::from_theme(theme);
    let font_size = (11.0 * fit.scale).clamp(8.5, 13.0);
    let emit_ctx = EmitContext {
        fit: &fit,
        palette: &palette,
        font_size,
        theme,
    };

    let mut elements = Vec::new();
    emit_subgraphs(graph, &sg_rects, &geometry, &emit_ctx, &mut elements);
    emit_nodes(graph, &geometry.rects, &emit_ctx, &mut elements);
    emit_connectors(graph, &geometry, &emit_ctx, &mut elements);
    Ok(elements)
}
