//! Shift channels, label room and layer bands of the gaps between node rows.

use std::collections::BTreeMap;

use super::super::layered::{Chain, LayeredGraph};
use super::super::placement::{H_GAP, V_GAP, min_layer_flow};
use super::sizing::flow_cross;

/// Distance between neighbouring shift channels in one gap.
const CHANNEL_SEP: f32 = 9.0;
/// Least distance from a gap's border to a shift, so the arrow head has a straight run.
const JOG_MARGIN: f32 = 10.0;
/// Clearance between two labels sharing a gap.
const LABEL_SEP: f32 = 4.0;
/// Extra room around a bundle of shifts, so neighbouring bundles keep a channel apart.
const BUNDLE_PAD: f32 = 3.0;

/// The space between two rows of nodes: how many shift channels it holds and how thick it is.
#[derive(Clone, Copy, Default)]
pub(super) struct Gap {
    pub(super) thickness: f32,
    pub(super) channels: usize,
    pub(super) margin: f32,
    pub(super) label_space: f32,
}

/// A shift of one edge across a gap, from cross position `from` to `to`.
#[derive(Default)]
pub(super) struct Piece {
    pub(super) chain: usize,
    pub(super) slot: usize,
    pub(super) from: f32,
    pub(super) to: f32,
    pub(super) source: Option<usize>,
    pub(super) target: Option<usize>,
    pub(super) reversed: bool,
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

pub(super) struct GapPlan {
    pub(super) gaps: Vec<Gap>,
    pub(super) channels: Vec<Vec<Option<usize>>>,
    pub(super) label_offsets: Vec<Option<f32>>,
}

/// Number of odd-layer slots (shifts) of a chain.
pub(super) fn slots(chain: &Chain) -> usize {
    (chain.nodes.len() - 1) / 2
}

/// The shifts of every chain, grouped by the odd layer they cross.
fn collect_pieces(layered: &LayeredGraph, xs: &[Vec<f32>], layer_of: &[usize]) -> Vec<Vec<Piece>> {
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
    pieces
}

/// Prefer labels on jogs, where they distinguish the branches. If two labels compete for the
/// same space, put the later one on its run after the jogs. Records the offset of every label
/// pushed past the routes and returns the extra gap thickness they need.
fn place_gap_labels(
    mut labels_in_gap: Vec<GapLabel>,
    route_space: f32,
    label_offsets: &mut [Option<f32>],
) -> f32 {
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
    label_space
}

pub(super) struct GapPlanInputs<'a> {
    pub(super) layered: &'a LayeredGraph,
    pub(super) xs: &'a [Vec<f32>],
    pub(super) labels: &'a [Option<(f32, f32)>],
    pub(super) layer_of: &'a [usize],
    pub(super) horizontal: bool,
    pub(super) pos: &'a [f32],
}

/// Reserve channels and label room in every odd layer.
pub(super) fn plan_gaps(inputs: &GapPlanInputs<'_>) -> GapPlan {
    let pieces = collect_pieces(inputs.layered, inputs.xs, inputs.layer_of);
    let base = if inputs.horizontal { H_GAP } else { V_GAP };
    let mut channel_of: Vec<Vec<Option<usize>>> = inputs
        .layered
        .chains
        .iter()
        .map(|chain| vec![None; slots(chain)])
        .collect();
    let mut gaps = vec![Gap::default(); inputs.layered.layers.len()];
    let mut label_offsets = vec![None; inputs.layered.chains.len()];
    for (li, layer_pieces) in pieces.iter().enumerate() {
        if li % 2 == 0 {
            continue;
        }
        let (assigned, channels) = assign_channels(layer_pieces);
        for (piece, channel) in layer_pieces.iter().zip(assigned) {
            channel_of[piece.chain][piece.slot] = channel;
        }
        let labels_in_gap = gap_labels(
            inputs.layered,
            layer_pieces,
            inputs.labels,
            (inputs.horizontal, inputs.pos),
        );
        let label_flow = labels_in_gap
            .iter()
            .map(|label| label.flow)
            .fold(0.0, f32::max);
        let margin = (label_flow * 0.5 + 2.0).max(JOG_MARGIN);
        let span = 2.0 * margin + channels.saturating_sub(1) as f32 * CHANNEL_SEP;
        let route_space = base.max(span);
        let label_space = place_gap_labels(labels_in_gap, route_space, &mut label_offsets);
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
    (horizontal, pos): (bool, &[f32]),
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
pub(super) fn assign_channels(pieces: &[Piece]) -> (Vec<Option<usize>>, usize) {
    let mut parent: Vec<_> = (0..pieces.len()).collect();
    let mut ports = BTreeMap::new();
    for (i, p) in pieces.iter().enumerate().filter(|(_, p)| p.from != p.to) {
        for (outgoing, node) in [(true, p.source), (false, p.target)] {
            if let Some(node) = node {
                let key = (node, outgoing, p.reversed);
                if let Some(other) = ports.insert(key, i) {
                    let group = bundle_root(&mut parent, other);
                    let root = bundle_root(&mut parent, i);
                    parent[group] = root;
                }
            }
        }
    }
    let mut by_group = BTreeMap::<_, Vec<_>>::new();
    for (i, _) in pieces.iter().enumerate().filter(|(_, p)| p.from != p.to) {
        by_group
            .entry(bundle_root(&mut parent, i))
            .or_default()
            .push(i);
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

fn bundle_root(parent: &mut [usize], mut i: usize) -> usize {
    let mut root = i;
    while parent[root] != root {
        root = parent[root];
    }
    while parent[i] != root {
        let next = parent[i];
        parent[i] = root;
        i = next;
    }
    root
}

/// Flow start and thickness of every layer. Even layers hold nodes, odd ones are gaps.
pub(super) fn bands(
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
