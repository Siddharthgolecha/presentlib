//! Turns the planned grid into node rectangles and edge routes.

use super::super::Rect;
use super::super::coords::{align_tracks, assign_cross};
use super::super::layered::LayeredGraph;
use super::super::ports::outline_depth;
use super::gaps::{GapPlan, GapPlanInputs, bands, plan_gaps, slots};
use super::geometry::{Geometry, LabelSpot, RoutedEdge, geometry_cost, simplify};
use super::sizing::{
    chain_crosses, flow_cross, label_sizes, layer_index, node_cross_sizes, node_flow_sizes,
    track_distance,
};
use crate::flowchart::FlowGraph;

/// Maps the `(flow, cross)` grid to `(x, y)`.
#[derive(Clone, Copy)]
struct Axes {
    horizontal: bool,
    reversed: bool,
    total_flow: f32,
}

impl Axes {
    fn point(self, flow: f32, cross: f32) -> (f32, f32) {
        let f = if self.reversed {
            self.total_flow - flow
        } else {
            flow
        };
        if self.horizontal {
            (f, cross)
        } else {
            (cross, f)
        }
    }
}

/// Direction of the flow on the page.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Orientation {
    pub(in crate::layout) horizontal: bool,
    pub(in crate::layout) reversed: bool,
}

/// The inputs shared by every candidate placement of one graph.
#[derive(Clone, Copy)]
struct Inputs<'a> {
    graph: &'a FlowGraph,
    layered: &'a LayeredGraph,
    node_sizes: &'a [(f32, f32)],
    labels: &'a [Option<(f32, f32)>],
    orientation: Orientation,
}

/// Compute node rectangles and edge routes for the ordered layered graph.
pub(in crate::layout) fn build_geometry(
    graph: &FlowGraph,
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    orientation: Orientation,
) -> Geometry {
    let labels = label_sizes(graph, layered);
    let inputs = Inputs {
        graph,
        layered,
        node_sizes,
        labels: &labels,
        orientation,
    };
    let cross_size = node_cross_sizes(layered, node_sizes, &labels, orientation.horizontal);
    let min_dist = |a, b| track_distance(layered, &cross_size, orientation.horizontal, (a, b));
    let (up, down) = layered.adjacency();
    let preferred = assign_cross(&layered.layers, &up, &down, min_dist);
    let tracks: Vec<(bool, Vec<_>)> = layered
        .chains
        .iter()
        .map(|chain| {
            (
                chain.reversed,
                chain.nodes.iter().step_by(2).copied().collect(),
            )
        })
        .collect();
    let mut order: Vec<_> = tracks.iter().collect();
    order.sort_by_key(|(back, nodes)| (std::cmp::Reverse(nodes.len()), *back));
    let longest = align_tracks(
        &layered.layers,
        order.iter().map(|(_, nodes)| nodes.as_slice()),
        &preferred,
        &min_dist,
    );
    // A through-chain can be a better alignment than a shortcut when there are several
    // competing paths. Compare both orders without changing the established layer order.
    order.sort_by_key(|(back, nodes)| (*back, nodes.len()));
    let shortest = align_tracks(
        &layered.layers,
        order.iter().map(|(_, nodes)| nodes.as_slice()),
        &preferred,
        &min_dist,
    );
    let candidates = [preferred, longest, shortest].map(|mut positions| {
        let geometry = geometry_for_positions(inputs, &positions);
        if !super::super::placement::needs_subgraph_bands(graph, &geometry.rects) {
            return geometry;
        }
        separate_subgraphs(graph, layered, &cross_size, &mut positions);
        geometry_for_positions(inputs, &positions)
    });
    let cmp = |a: &Geometry, b: &Geometry| {
        let (a_bends, a_detours, a_area) = geometry_cost(a);
        let (b_bends, b_detours, b_area) = geometry_cost(b);
        (a_bends, a_detours)
            .cmp(&(b_bends, b_detours))
            .then(a_area.total_cmp(&b_area))
    };
    let [first, rest @ ..] = candidates;
    rest.into_iter().fold(first, |best, next| {
        if cmp(&next, &best).is_lt() {
            next
        } else {
            best
        }
    })
}

/// Give each subgraph a disjoint cross-axis band while retaining its layer spacing.
fn separate_subgraphs(graph: &FlowGraph, layered: &LayeredGraph, cross: &[f32], pos: &mut [f32]) {
    if graph.subgraphs.is_empty() {
        return;
    }
    let mut bands = std::collections::BTreeMap::<Vec<usize>, Vec<usize>>::new();
    for (node, spec) in graph.nodes.iter().enumerate() {
        let mut ancestry = Vec::new();
        let mut parent = spec.subgraph;
        while let Some(index) = parent {
            ancestry.push(index);
            parent = graph.subgraphs[index].parent;
        }
        ancestry.reverse();
        bands.entry(ancestry).or_default().push(node);
    }
    if bands.len() < 2 {
        return;
    }
    let mut shifts = vec![0.0; graph.nodes.len()];
    let mut right: Option<f32> = None;
    for (ancestry, nodes) in bands {
        let min = nodes
            .iter()
            .map(|&i| pos[i] - cross[i] / 2.0)
            .fold(f32::INFINITY, f32::min);
        let max = nodes
            .iter()
            .map(|&i| pos[i] + cross[i] / 2.0)
            .fold(f32::NEG_INFINITY, f32::max);
        let padding = 30.0 * (ancestry.len().max(1) as f32);
        let shift = right.map_or(0.0, |edge| edge + padding - min);
        for node in nodes {
            pos[node] += shift;
            shifts[node] = shift;
        }
        right = Some(max + shift + padding);
    }
    for (dummy, &chain_index) in layered.dummy_chain.iter().enumerate() {
        let chain = &layered.chains[chain_index];
        let edge = &graph.edges[chain.edge];
        pos[layered.n_real + dummy] += (shifts[edge.from] + shifts[edge.to]) / 2.0;
    }
}

fn geometry_for_positions(inputs: Inputs<'_>, pos: &[f32]) -> Geometry {
    let Inputs {
        graph,
        layered,
        node_sizes,
        labels,
        orientation: Orientation {
            horizontal,
            reversed,
        },
    } = inputs;
    let flow_size = node_flow_sizes(layered, node_sizes, horizontal);
    let xs = chain_crosses(layered, pos);
    let layer_of = layer_index(layered);
    let gaps = plan_gaps(&GapPlanInputs {
        layered,
        xs: &xs,
        labels,
        layer_of: &layer_of,
        horizontal,
        pos,
    });
    let (start, thick) = bands(layered, &flow_size, &gaps.gaps, horizontal);
    let total_flow = start.last().zip(thick.last()).map_or(0.0, |(s, t)| s + t);
    let plan = Plan {
        graph,
        layered,
        pos,
        xs: &xs,
        flow_size: &flow_size,
        node_sizes,
        labels,
        layer_of: &layer_of,
        gaps: &gaps,
        start: &start,
        thick: &thick,
        axes: Axes {
            horizontal,
            reversed,
            total_flow,
        },
    };
    Geometry {
        rects: (0..layered.n_real)
            .map(|u| plan.node_rect(u, node_sizes[u]))
            .collect(),
        edges: (0..layered.chains.len()).map(|ci| plan.route(ci)).collect(),
    }
}

/// Everything needed to turn the grid into rectangles and routes.
struct Plan<'a> {
    graph: &'a FlowGraph,
    layered: &'a LayeredGraph,
    pos: &'a [f32],
    xs: &'a [Vec<f32>],
    flow_size: &'a [f32],
    node_sizes: &'a [(f32, f32)],
    labels: &'a [Option<(f32, f32)>],
    layer_of: &'a [usize],
    gaps: &'a GapPlan,
    start: &'a [f32],
    thick: &'a [f32],
    axes: Axes,
}

impl Plan<'_> {
    fn node_rect(&self, node: usize, (w, h): (f32, f32)) -> Rect {
        let li = self.layer_of[node];
        let (cx, cy) = self
            .axes
            .point(self.start[li] + self.thick[li] * 0.5, self.pos[node]);
        (cx - w * 0.5, cy - h * 0.5, w, h)
    }

    /// Flow position of a port: on the real outline of the node.
    fn port_flow(&self, node: usize, leaves: bool) -> f32 {
        let li = self.layer_of[node];
        let centre = self.start[li] + self.thick[li] * 0.5;
        let depth = outline_depth(
            self.graph.nodes[node].shape,
            self.flow_size[node],
            flow_cross(self.node_sizes[node], self.axes.horizontal).1,
            0.0,
        );
        if leaves {
            centre + depth
        } else {
            centre - depth
        }
    }

    /// Flow position of the shift in slot `slot` of chain `ci`.
    fn shift_flow(&self, ci: usize, slot: usize) -> f32 {
        let dummy = self.layered.chains[ci].nodes[2 * slot + 1];
        let li = self.layer_of[dummy];
        let gap = self.gaps.gaps[li];
        let available = gap.thickness - gap.label_space;
        let offset = match self.gaps.channels[ci][slot] {
            Some(k) if gap.channels > 1 => {
                gap.margin + (available - 2.0 * gap.margin) * k as f32 / (gap.channels - 1) as f32
            }
            _ => available * 0.5,
        };
        self.start[li] + offset
    }

    fn route(&self, ci: usize) -> RoutedEdge {
        let chain = &self.layered.chains[ci];
        let xs = &self.xs[ci];
        let (first, last) = (chain.nodes[0], chain.nodes[chain.nodes.len() - 1]);
        let (start_port, end_port) = (self.pos[first], self.pos[last]);

        let mut grid = vec![(self.port_flow(first, true), start_port)];
        for slot in 0..slots(chain) {
            let flow = self.shift_flow(ci, slot);
            grid.push((flow, xs[slot]));
            grid.push((flow, xs[slot + 1]));
        }
        grid.push((self.port_flow(last, false), end_port));

        let mut points: Vec<(f32, f32)> = simplify(grid)
            .into_iter()
            .map(|(flow, cross)| self.axes.point(flow, cross))
            .collect();
        if chain.reversed {
            points.reverse();
        }
        let label = self.label_spot(ci).map(|mut label| {
            let (x, y) = label.at;
            if let Some(nearest) = points
                .windows(2)
                .map(|segment| {
                    let [(ax, ay), (bx, by)] = [segment[0], segment[1]];
                    let px = x.clamp(ax.min(bx), ax.max(bx));
                    let py = y.clamp(ay.min(by), ay.max(by));
                    ((px - x).hypot(py - y), (px, py))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            {
                label.at = nearest.1;
            }
            label
        });
        RoutedEdge {
            edge: chain.edge,
            points,
            label,
        }
    }

    /// A label sits on the shift or on the straight run after it.
    fn label_spot(&self, ci: usize) -> Option<LabelSpot> {
        let chain = &self.layered.chains[ci];
        let dummy = chain.label_slot?;
        let slot = chain.nodes.iter().position(|&n| n == dummy)? / 2;
        let size = self.labels[ci]?;
        let (a, b) = (self.xs[ci][slot], self.xs[ci][slot + 1]);
        let (flow, cross) = self.gaps.label_offsets[ci].map_or_else(
            || {
                (
                    self.shift_flow(ci, slot),
                    self.pos[dummy].clamp(a.min(b), a.max(b)),
                )
            },
            |offset| (self.start[self.layer_of[dummy]] + offset, b),
        );
        Some(LabelSpot {
            at: self.axes.point(flow, cross),
            size,
        })
    }
}
