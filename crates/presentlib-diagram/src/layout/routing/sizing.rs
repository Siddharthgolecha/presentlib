//! Sizes, distances and index tables derived from the layered graph.

use super::super::layered::LayeredGraph;
use super::super::placement::{H_GAP, V_GAP};
use crate::flowchart::FlowGraph;

/// Least distance between an edge track and a neighbouring node or track.
const TRACK_SEP: f32 = 14.0;
/// Estimated label metrics (unscaled).
const LABEL_CHAR_W: f32 = 5.6;
const LABEL_PAD_W: f32 = 10.0;
const LABEL_H: f32 = 14.0;

/// `(flow, cross)` extents of an `(w, h)` box.
pub(super) fn flow_cross((w, h): (f32, f32), horizontal: bool) -> (f32, f32) {
    if horizontal { (w, h) } else { (h, w) }
}

/// Estimated `(width, height)` of each chain's label, if it has one.
pub(super) fn label_sizes(graph: &FlowGraph, layered: &LayeredGraph) -> Vec<Option<(f32, f32)>> {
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

pub(super) fn node_flow_sizes(
    layered: &LayeredGraph,
    node_sizes: &[(f32, f32)],
    horizontal: bool,
) -> Vec<f32> {
    (0..layered.n_real)
        .map(|u| flow_cross(node_sizes[u], horizontal).0)
        .collect()
}

/// Cross size of every node. A dummy that carries a label is as wide as the label.
pub(super) fn node_cross_sizes(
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

pub(super) fn track_distance(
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

pub(super) fn layer_index(layered: &LayeredGraph) -> Vec<usize> {
    let mut layer_of = vec![0; layered.node_count()];
    for (li, layer) in layered.layers.iter().enumerate() {
        for &node in layer {
            layer_of[node] = li;
        }
    }
    layer_of
}

/// Cross positions of each chain's side centres and intervening clear tracks.
pub(super) fn chain_crosses(layered: &LayeredGraph, pos: &[f32]) -> Vec<Vec<f32>> {
    layered
        .chains
        .iter()
        .map(|chain| chain.nodes.iter().step_by(2).map(|&n| pos[n]).collect())
        .collect()
}
