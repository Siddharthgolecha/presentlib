//! Positions, ports, jog channels and orthogonal routes for a layered graph.
//!
//! Everything is computed on an abstract grid: `flow` grows with the layer index and `cross`
//! runs along the layers. [`Axes`] maps the grid to x/y for the five directions, so one code
//! path serves all of them.
//!
//! Real nodes sit on even layers and every edge has a dummy on each odd layer it crosses, so
//! the odd layers are the gaps between node rows. An edge starts at a side centre, shifts
//! across in the gaps, and runs through node rows on clear dummy tracks. Compatible shifts at
//! a shared port use one channel.

use std::collections::BTreeMap;

use super::Rect;
use super::coords::{align_tracks, assign_cross};
use super::layered::{Chain, LayeredGraph};
use super::placement::{H_GAP, V_GAP, min_layer_flow};
use super::ports::outline_depth;
use crate::flowchart::FlowGraph;

/// Least distance between an edge track and a neighbouring node or track.
const TRACK_SEP: f32 = 14.0;
/// Distance between neighbouring shift channels in one gap.
const CHANNEL_SEP: f32 = 9.0;
/// Least distance from a gap's border to a shift, so the arrow head has a straight run.
const JOG_MARGIN: f32 = 10.0;
/// Estimated label metrics (unscaled).
const LABEL_CHAR_W: f32 = 5.6;
const LABEL_PAD_W: f32 = 10.0;
const LABEL_H: f32 = 14.0;
/// Clearance between two labels sharing a gap.
const LABEL_SEP: f32 = 4.0;
/// Extra room around a bundle of shifts, so neighbouring bundles keep a channel apart.
const BUNDLE_PAD: f32 = 3.0;

/// Where an edge label is drawn, and the room it needs.
pub(super) struct LabelSpot {
    pub at: (f32, f32),
    pub size: (f32, f32),
}

/// One edge as an orthogonal polyline running from the edge's source to its target.
pub(super) struct RoutedEdge {
    /// Index into `FlowGraph::edges`.
    pub edge: usize,
    pub points: Vec<(f32, f32)>,
    pub label: Option<LabelSpot>,
}

/// Unscaled geometry of a whole flowchart.
pub(super) struct Geometry {
    /// One rectangle per real node.
    pub rects: Vec<Rect>,
    pub edges: Vec<RoutedEdge>,
}

impl Geometry {
    /// Rectangles that must all fit on the canvas: nodes, routes and label boxes.
    pub(super) fn extents(&self) -> Vec<Rect> {
        let mut out = self.rects.clone();
        for edge in &self.edges {
            out.push(bounds(&edge.points));
            if let Some(label) = &edge.label {
                let ((x, y), (w, h)) = (label.at, label.size);
                out.push((x - w * 0.5, y - h * 0.5, w, h));
            }
        }
        out
    }
}

pub(super) fn bounds(points: &[(f32, f32)]) -> Rect {
    let min = |f: fn(&(f32, f32)) -> f32| points.iter().map(f).fold(f32::INFINITY, f32::min);
    let max = |f: fn(&(f32, f32)) -> f32| points.iter().map(f).fold(f32::NEG_INFINITY, f32::max);
    let (x0, y0) = (min(|p| p.0), min(|p| p.1));
    (x0, y0, max(|p| p.0) - x0, max(|p| p.1) - y0)
}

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

/// `(flow, cross)` extents of an `(w, h)` box.
fn flow_cross((w, h): (f32, f32), horizontal: bool) -> (f32, f32) {
    if horizontal { (w, h) } else { (h, w) }
}

/// The space between two rows of nodes: how many shift channels it holds and how thick it is.
#[derive(Clone, Copy, Default)]
struct Gap {
    thickness: f32,
    channels: usize,
    margin: f32,
    label_space: f32,
}

/// A shift of one edge across a gap, from cross position `from` to `to`.
#[derive(Default)]
struct Piece {
    chain: usize,
    slot: usize,
    from: f32,
    to: f32,
    source: Option<usize>,
    target: Option<usize>,
    reversed: bool,
}

/// A label that sits in one gap, with the room it needs there.
struct GapLabel {
    /// The label's shift is a straight run rather than a jog.
    straight: bool,
    /// The label would sit beyond a fork whose other branches jog.
    past_fork: bool,
    chain: usize,
    flow: f32,
    /// Cross interval covered by the label.
    span: (f32, f32),
}

struct GapPlan {
    gaps: Vec<Gap>,
    channels: Vec<Vec<Option<usize>>>,
    label_offsets: Vec<Option<f32>>,
}

/// Compute node rectangles and edge routes for the ordered layered graph.
pub(super) fn build_geometry(
    graph: &FlowGraph,
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    horizontal: bool,
    reversed: bool,
) -> Geometry {
    let labels = label_sizes(graph, layered);
    let cross_size = node_cross_sizes(layered, node_sizes, &labels, horizontal);
    let min_dist = |a, b| track_distance(layered, &cross_size, horizontal, a, b);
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
    [preferred, longest, shortest]
        .iter()
        .map(|pos| {
            geometry_for_positions(
                graph, layered, node_sizes, pos, &labels, horizontal, reversed,
            )
        })
        .min_by(|a, b| {
            let (a_bends, a_detours, a_area) = geometry_cost(a);
            let (b_bends, b_detours, b_area) = geometry_cost(b);
            (a_bends, a_detours)
                .cmp(&(b_bends, b_detours))
                .then(a_area.total_cmp(&b_area))
        })
        .expect("there is at least one placement")
}

fn geometry_cost(geometry: &Geometry) -> (usize, usize, f32) {
    let bends = geometry
        .edges
        .iter()
        .map(|e| e.points.len().saturating_sub(2))
        .sum();
    let corners: Vec<_> = geometry
        .extents()
        .into_iter()
        .flat_map(|(x, y, w, h)| [(x, y), (x + w, y + h)])
        .collect();
    let (_, _, width, height) = bounds(&corners);
    let detours = geometry.edges.iter().filter(|e| e.points.len() > 4).count();
    (bends, detours, width * height)
}

fn geometry_for_positions(
    graph: &FlowGraph,
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    pos: &[f32],
    labels: &[Option<(f32, f32)>],
    horizontal: bool,
    reversed: bool,
) -> Geometry {
    let flow_size = node_flow_sizes(layered, node_sizes, horizontal);
    let xs = chain_crosses(layered, pos);
    let layer_of = layer_index(layered);
    let gaps = plan_gaps(layered, &xs, labels, &layer_of, horizontal, pos);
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

/// Estimated `(width, height)` of each chain's label, if it has one.
fn label_sizes(graph: &FlowGraph, layered: &LayeredGraph) -> Vec<Option<(f32, f32)>> {
    layered
        .chains
        .iter()
        .map(|chain| {
            let text = graph.edges[chain.edge].label.as_deref()?.trim();
            (!text.is_empty()).then(|| {
                (
                    text.chars().count() as f32 * LABEL_CHAR_W + LABEL_PAD_W,
                    LABEL_H,
                )
            })
        })
        .collect()
}

fn node_flow_sizes(
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    horizontal: bool,
) -> Vec<f32> {
    (0..layered.n_real)
        .map(|u| flow_cross(node_sizes[u], horizontal).0)
        .collect()
}

/// Cross size of every node. A dummy that carries a label is as wide as the label.
fn node_cross_sizes(
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    labels: &[Option<(f32, f32)>],
    horizontal: bool,
) -> Vec<f32> {
    (0..layered.node_count())
        .map(|node| {
            if !layered.is_dummy(node) {
                return flow_cross(node_sizes[node], horizontal).1;
            }
            let chain = layered.dummy_chain[node - layered.n_real];
            match labels[chain] {
                Some(label) if layered.chains[chain].label_slot == Some(node) => {
                    flow_cross(label, horizontal).1
                }
                _ => 0.0,
            }
        })
        .collect()
}

fn track_distance(
    layered: &LayeredGraph,
    cross_size: &[f32],
    horizontal: bool,
    a: usize,
    b: usize,
) -> f32 {
    let node_gap = if horizontal { V_GAP } else { H_GAP };
    let gap = if layered.is_dummy(a) || layered.is_dummy(b) {
        TRACK_SEP
    } else {
        node_gap
    };
    (cross_size[a] + cross_size[b]) * 0.5 + gap
}

fn layer_index(layered: &LayeredGraph) -> Vec<usize> {
    let mut layer_of = vec![0; layered.node_count()];
    for (li, layer) in layered.layers.iter().enumerate() {
        for &node in layer {
            layer_of[node] = li;
        }
    }
    layer_of
}

/// Cross positions of each chain's side centres and intervening clear tracks.
fn chain_crosses(layered: &LayeredGraph, pos: &[f32]) -> Vec<Vec<f32>> {
    layered
        .chains
        .iter()
        .map(|chain| chain.nodes.iter().step_by(2).map(|&n| pos[n]).collect())
        .collect()
}

/// Number of odd-layer slots (shifts) of a chain.
fn slots(chain: &Chain) -> usize {
    (chain.nodes.len() - 1) / 2
}

/// Reserve channels and label room in every odd layer.
fn plan_gaps(
    layered: &LayeredGraph,
    xs: &[Vec<f32>],
    labels: &[Option<(f32, f32)>],
    layer_of: &[usize],
    horizontal: bool,
    pos: &[f32],
) -> GapPlan {
    let mut pieces: Vec<Vec<Piece>> = layered.layers.iter().map(|_| Vec::new()).collect();
    for (ci, chain) in layered.chains.iter().enumerate() {
        for slot in 0..slots(chain) {
            let dummy = chain.nodes[2 * slot + 1];
            pieces[layer_of[dummy]].push(Piece {
                chain: ci,
                slot,
                from: xs[ci][slot],
                to: xs[ci][slot + 1],
                source: (slot == 0).then_some(chain.nodes[0]),
                target: (slot + 1 == slots(chain)).then_some(chain.nodes[2 * slot + 2]),
                reversed: chain.reversed,
            });
        }
    }

    let base = if horizontal { H_GAP } else { V_GAP };
    let mut channel_of: Vec<Vec<Option<usize>>> = layered
        .chains
        .iter()
        .map(|chain| vec![None; slots(chain)])
        .collect();
    let mut gaps = vec![Gap::default(); layered.layers.len()];
    let mut label_offsets = vec![None; layered.chains.len()];
    for (li, layer_pieces) in pieces.iter().enumerate() {
        if li % 2 == 0 {
            continue;
        }
        let (assigned, channels) = assign_channels(layer_pieces);
        for (piece, channel) in layer_pieces.iter().zip(assigned) {
            channel_of[piece.chain][piece.slot] = channel;
        }
        let mut labels_in_gap = gap_labels(layered, layer_pieces, labels, horizontal, pos);
        let label_flow = labels_in_gap
            .iter()
            .map(|label| label.flow)
            .fold(0.0, f32::max);
        let margin = (label_flow * 0.5 + 2.0).max(JOG_MARGIN);
        let span = 2.0 * margin + channels.saturating_sub(1) as f32 * CHANNEL_SEP;
        let route_space = base.max(span);
        // Prefer labels on jogs, where they distinguish the branches. If two labels
        // compete for the same space, put the later one on its run after the jogs.
        labels_in_gap.sort_by_key(|label| label.straight);
        let mut occupied = Vec::new();
        let mut label_space = 0.0;
        for GapLabel {
            past_fork,
            chain,
            flow,
            span: (lo, hi),
            ..
        } in labels_in_gap
        {
            if past_fork
                || occupied
                    .iter()
                    .any(|&(a, b)| lo <= b + LABEL_SEP && a <= hi + LABEL_SEP)
            {
                label_offsets[chain] = Some(route_space + label_space + flow * 0.5);
                label_space += flow + LABEL_SEP;
            } else {
                occupied.push((lo, hi));
            }
        }
        if label_space > 0.0 {
            label_space += JOG_MARGIN;
        }
        gaps[li] = Gap {
            thickness: route_space + label_space,
            channels,
            margin,
            label_space,
        };
    }
    GapPlan {
        gaps,
        channels: channel_of,
        label_offsets,
    }
}

/// The labels of the chains whose label shift lies in the gap holding `layer_pieces`.
fn gap_labels(
    layered: &LayeredGraph,
    layer_pieces: &[Piece],
    labels: &[Option<(f32, f32)>],
    horizontal: bool,
    pos: &[f32],
) -> Vec<GapLabel> {
    layer_pieces
        .iter()
        .filter_map(|p| {
            let chain = &layered.chains[p.chain];
            let dummy = chain.nodes[2 * p.slot + 1];
            if chain.label_slot != Some(dummy) {
                return None;
            }
            let (flow, cross) = flow_cross(labels[p.chain]?, horizontal);
            let at = pos[dummy].clamp(p.from.min(p.to), p.from.max(p.to));
            let past_fork = p.from == p.to
                && p.source.is_some()
                && layer_pieces.iter().any(|other| {
                    other.source == p.source
                        && other.reversed == p.reversed
                        && other.from != other.to
                });
            Some(GapLabel {
                straight: p.from == p.to,
                past_fork,
                chain: p.chain,
                flow,
                span: (at - cross * 0.5, at + cross * 0.5),
            })
        })
        .collect()
}

/// Bundle shifts heading through the gap in the same flow direction at a common port,
/// so branches on both sides can meet at one crossbar. Unrelated overlapping spans stay apart.
fn assign_channels(pieces: &[Piece]) -> (Vec<Option<usize>>, usize) {
    let mut parent: Vec<_> = (0..pieces.len()).collect();
    let mut ports = BTreeMap::new();
    for (i, p) in pieces.iter().enumerate().filter(|(_, p)| p.from != p.to) {
        for (outgoing, node) in [(true, p.source), (false, p.target)] {
            if let Some(node) = node {
                let key = (node, outgoing, p.reversed);
                if let Some(other) = ports.insert(key, i) {
                    let group = bundle_root(&parent, other);
                    let root = bundle_root(&parent, i);
                    parent[group] = root;
                }
            }
        }
    }
    let mut by_group = BTreeMap::<_, Vec<_>>::new();
    for (i, _) in pieces.iter().enumerate().filter(|(_, p)| p.from != p.to) {
        by_group.entry(bundle_root(&parent, i)).or_default().push(i);
    }
    let mut bundles: Vec<_> = by_group
        .into_values()
        .map(|members| {
            let lo = members
                .iter()
                .map(|&i| pieces[i].from.min(pieces[i].to))
                .fold(f32::INFINITY, f32::min);
            let hi = members
                .iter()
                .map(|&i| pieces[i].from.max(pieces[i].to))
                .fold(f32::NEG_INFINITY, f32::max);
            let right = pieces[members[0]].to > pieces[members[0]].from;
            let first = members
                .iter()
                .map(|&i| pieces[i].from * if right { 1.0 } else { -1.0 })
                .fold(f32::NEG_INFINITY, f32::max);
            (right, first, (lo - BUNDLE_PAD, hi + BUNDLE_PAD), members)
        })
        .collect();
    bundles.sort_by(|(right_a, a, _, _), (right_b, b, _, _)| {
        right_b.cmp(right_a).then(b.total_cmp(a))
    });

    let mut channels: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut assigned = vec![None; pieces.len()];
    for (_, _, range, members) in bundles {
        let free = |taken: &Vec<(f32, f32)>| taken.iter().all(|t| t.1 < range.0 || range.1 < t.0);
        let k = channels.iter().position(free).unwrap_or(channels.len());
        if k == channels.len() {
            channels.push(Vec::new());
        }
        channels[k].push(range);
        for i in members {
            assigned[i] = Some(k);
        }
    }
    (assigned, channels.len())
}

fn bundle_root(parent: &[usize], mut i: usize) -> usize {
    while parent[i] != i {
        i = parent[i];
    }
    i
}

/// Flow start and thickness of every layer. Even layers hold nodes, odd ones are gaps.
fn bands(
    layered: &LayeredGraph,
    flow_size: &[f32],
    gaps: &[Gap],
    horizontal: bool,
) -> (Vec<f32>, Vec<f32>) {
    let mut start = Vec::with_capacity(layered.layers.len());
    let mut thick = Vec::with_capacity(layered.layers.len());
    let mut cursor = 0.0;
    for (li, layer) in layered.layers.iter().enumerate() {
        let t = if li % 2 == 1 {
            gaps[li].thickness
        } else {
            layer
                .iter()
                .filter(|&&u| !layered.is_dummy(u))
                .map(|&u| flow_size[u])
                .fold(min_layer_flow(horizontal), f32::max)
        };
        start.push(cursor);
        thick.push(t);
        cursor += t;
    }
    (start, thick)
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
        RoutedEdge {
            edge: chain.edge,
            points,
            label: self.label_spot(ci),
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

/// Drop repeated points and points in the middle of a straight run.
fn simplify(points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| *q == p) {
            continue;
        }
        while let [.., a, b] = out[..] {
            if !((a.0 == b.0 && b.0 == p.0) || (a.1 == b.1 && b.1 == p.1)) {
                break;
            }
            out.pop();
        }
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flowchart::parse_flowchart;
    use crate::layout::ordering::minimize_crossings;
    use crate::layout::placement::node_sizes;

    fn geometry(source: &str) -> (FlowGraph, Geometry) {
        let lines: Vec<&str> = source.lines().collect();
        let graph = parse_flowchart(&lines).unwrap();
        let mut layered = LayeredGraph::build(&graph);
        let (up, down) = layered.adjacency();
        minimize_crossings(&mut layered.layers, &up, &down);
        let horizontal = matches!(
            graph.dir,
            crate::flowchart::FlowDir::LeftRight | crate::flowchart::FlowDir::RightLeft
        );
        let reversed = matches!(
            graph.dir,
            crate::flowchart::FlowDir::BottomTop | crate::flowchart::FlowDir::RightLeft
        );
        let geo = build_geometry(&graph, &layered, &node_sizes(&graph), horizontal, reversed);
        (graph, geo)
    }

    fn crosses(a: (f32, f32), b: (f32, f32), r: Rect) -> bool {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
        x1 > r.0 + 0.5 && x0 < r.0 + r.2 - 0.5 && y1 > r.1 + 0.5 && y0 < r.1 + r.3 - 0.5
    }

    #[test]
    fn aligned_nodes_get_a_straight_two_point_edge() {
        let (_, geo) = geometry("flowchart TD\nA --> B");
        let points = &geo.edges[0].points;
        assert_eq!(points.len(), 2);
        assert!((points[0].0 - points[1].0).abs() < 1e-3);
        assert!(points[0].1 < points[1].1);
    }

    #[test]
    fn a_chain_in_bottom_up_flow_runs_upwards() {
        let (_, geo) = geometry("flowchart BT\nA --> B");
        let points = &geo.edges[0].points;
        assert!(points[0].1 > points[1].1);
    }

    #[test]
    fn every_edge_segment_is_horizontal_or_vertical() {
        let (_, geo) = geometry(
            "flowchart LR\nA[Start] --> B{Choice}\nB -->|short| D[End]\nB -->|long| C[Middle] --> D",
        );
        for edge in &geo.edges {
            for w in edge.points.windows(2) {
                assert!(
                    (w[0].0 - w[1].0).abs() < 1e-3 || (w[0].1 - w[1].1).abs() < 1e-3,
                    "{:?}",
                    edge.points
                );
            }
        }
    }

    #[test]
    fn the_edge_skipping_a_node_goes_around_it() {
        let (graph, geo) = geometry(
            "flowchart LR\nA[Start] --> B{Choice}\nB -->|short| D[End]\nB -->|long| C[Middle] --> D",
        );
        let skipping = geo
            .edges
            .iter()
            .find(|e| graph.edges[e.edge].label.as_deref() == Some("short"))
            .unwrap();
        let middle = graph
            .nodes
            .iter()
            .position(|n| n.label == "Middle")
            .unwrap();
        for w in skipping.points.windows(2) {
            assert!(
                !crosses(w[0], w[1], geo.rects[middle]),
                "{:?}",
                skipping.points
            );
        }
    }

    #[test]
    fn an_edge_passing_beside_a_node_runs_straight_to_its_target() {
        let (graph, geo) = geometry(
            "flowchart LR\nA[Start] --> B{Choice}\nB -->|short| D[End]\nB -->|long| C[Middle] --> D",
        );
        let skipping = geo
            .edges
            .iter()
            .find(|e| graph.edges[e.edge].label.as_deref() == Some("short"))
            .unwrap();
        assert_eq!(skipping.points.len(), 2, "{:?}", skipping.points);
    }

    #[test]
    fn a_back_edge_ends_at_its_original_target() {
        let (graph, geo) = geometry("flowchart TD\nA --> B\nB --> C\nC --> A");
        let back = geo.edges.iter().find(|e| e.edge == 2).unwrap();
        let (a, c) = (geo.rects[0], geo.rects[2]);
        let (first, last) = (back.points[0], *back.points.last().unwrap());
        assert!(first.1 >= c.1 && last.1 <= a.1 + a.3, "{:?}", back.points);
        assert_eq!(graph.edges[back.edge].to, 0);
    }

    #[test]
    fn a_label_is_placed_for_a_labelled_edge_only() {
        let (_, geo) = geometry("flowchart TD\nA -->|yes| B\nA --> C");
        assert!(geo.edges[0].label.is_some());
        assert!(geo.edges[1].label.is_none());
    }

    #[test]
    fn simplify_drops_repeats_and_collinear_points() {
        let out = simplify(vec![
            (0.0, 0.0),
            (0.0, 0.0),
            (0.0, 5.0),
            (0.0, 9.0),
            (4.0, 9.0),
        ]);
        assert_eq!(out, vec![(0.0, 0.0), (0.0, 9.0), (4.0, 9.0)]);
    }

    #[test]
    fn overlapping_shifts_in_one_gap_use_different_channels() {
        let pieces = [
            Piece {
                chain: 0,
                slot: 0,
                from: 0.0,
                to: 40.0,
                ..Piece::default()
            },
            Piece {
                chain: 1,
                slot: 0,
                from: 10.0,
                to: 60.0,
                ..Piece::default()
            },
            Piece {
                chain: 2,
                slot: 0,
                from: 200.0,
                to: 240.0,
                ..Piece::default()
            },
        ];
        let (assigned, count) = assign_channels(&pieces);
        assert_ne!(assigned[0], assigned[1]);
        assert!(assigned[0].is_some() && assigned[2].is_some());
        assert_eq!(count, 2);
        // The shift that starts farther along the direction of travel turns first.
        assert_eq!(assigned[1], Some(0));
    }

    #[test]
    fn a_straight_piece_needs_no_channel() {
        let pieces = [Piece {
            chain: 0,
            slot: 0,
            from: 5.0,
            to: 5.0,
            ..Piece::default()
        }];
        assert_eq!(assign_channels(&pieces), (vec![None], 0));
    }
}
