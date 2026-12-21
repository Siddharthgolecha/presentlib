//! Proper layered graph: real nodes plus one dummy node for every layer an edge crosses.
//!
//! Layer indices are doubled: real nodes sit on even layers, so every edge, even one between
//! neighbouring real layers, gets at least one dummy on an odd layer. That dummy is the edge's
//! slot for its label, which makes label space a normal part of ordering and placement.

use super::layering::{DagEdge, acyclic_edges, assign_layers};
use crate::DiagramError;
use crate::flowchart::FlowGraph;

const MAX_LAYERED_NODES: usize = 8_192;

/// The layered path of one flowchart edge, from its lower layer to its higher layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Chain {
    /// Index into `FlowGraph::edges`.
    pub edge: usize,
    /// The flowchart edge points from the last node of `nodes` to the first.
    pub reversed: bool,
    /// Real source, then one dummy per crossed layer, then real target, in layer order.
    pub nodes: Vec<usize>,
    /// The dummy that carries the edge label, when the edge has one.
    pub label_slot: Option<usize>,
}

/// Layers hold real nodes (ids `0..n_real`) and dummies (ids `n_real..`).
pub(super) struct LayeredGraph {
    pub n_real: usize,
    pub layers: Vec<Vec<usize>>,
    pub chains: Vec<Chain>,
    /// For dummy id `n_real + i`, the index in `chains` of the edge it belongs to.
    pub dummy_chain: Vec<usize>,
}

impl LayeredGraph {
    pub(super) fn build(graph: &FlowGraph) -> Result<Self, DiagramError> {
        let n_real = graph.nodes.len();
        let dag = acyclic_edges(graph);
        let layer_of: Vec<usize> = assign_layers(n_real, &dag)
            .into_iter()
            .map(|l| l * 2)
            .collect();

        let layer_count = layer_of.iter().copied().max().map_or(0, |m| m + 1);
        let mut layers: Vec<Vec<usize>> = vec![Vec::new(); layer_count];
        for (node, &l) in layer_of.iter().enumerate() {
            layers[l].push(node);
        }

        let mut chains = Vec::with_capacity(dag.len());
        let mut dummy_chain = Vec::new();
        for e in &dag {
            let dummies = (layer_of[e.to] - layer_of[e.from]).saturating_sub(1);
            if n_real + dummy_chain.len() + dummies > MAX_LAYERED_NODES {
                return Err(DiagramError::LimitExceeded("layered node"));
            }
            let labeled = graph.edges[e.edge]
                .label
                .as_deref()
                .is_some_and(|l| !l.trim().is_empty());
            let chain = chain_for(
                e,
                labeled,
                &mut ChainContext {
                    layer_of: &layer_of,
                    n_real,
                    chain_index: chains.len(),
                    layers: &mut layers,
                    dummy_chain: &mut dummy_chain,
                },
            );
            chains.push(chain);
        }
        Ok(Self {
            n_real,
            layers,
            chains,
            dummy_chain,
        })
    }

    pub(super) fn node_count(&self) -> usize {
        self.n_real + self.dummy_chain.len()
    }

    pub(super) fn is_dummy(&self, node: usize) -> bool {
        node >= self.n_real
    }

    /// Per node: neighbours in the previous layer (`up`) and in the next layer (`down`).
    pub(super) fn adjacency(&self) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
        let mut up = vec![Vec::new(); self.node_count()];
        let mut down = vec![Vec::new(); self.node_count()];
        for chain in &self.chains {
            for pair in chain.nodes.windows(2) {
                down[pair[0]].push(pair[1]);
                up[pair[1]].push(pair[0]);
            }
        }
        (up, down)
    }
}

struct ChainContext<'a> {
    layer_of: &'a [usize],
    n_real: usize,
    chain_index: usize,
    layers: &'a mut [Vec<usize>],
    dummy_chain: &'a mut Vec<usize>,
}

/// The chain for `e`, appending its dummies to `layers` and recording their owner.
fn chain_for(e: &DagEdge, labeled: bool, ctx: &mut ChainContext<'_>) -> Chain {
    let mut nodes = vec![e.from];
    let skipped = ctx.layer_of[e.from] + 1..ctx.layer_of[e.to];
    for layer in &mut ctx.layers[skipped] {
        let dummy = ctx.n_real + ctx.dummy_chain.len();
        ctx.dummy_chain.push(ctx.chain_index);
        layer.push(dummy);
        nodes.push(dummy);
    }
    nodes.push(e.to);
    // Dummies alternate odd, even, odd, ...; the label goes on the odd-layer dummy nearest the
    // middle of the chain, preferring the end nearer the source.
    let odd_slots = (nodes.len() - 1) / 2;
    let label_slot = labeled.then(|| nodes[1 + 2 * ((odd_slots - 1) / 2)]);
    Chain {
        edge: e.edge,
        reversed: e.reversed,
        nodes,
        label_slot,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flowchart::parse_flowchart;

    fn build(source: &str) -> LayeredGraph {
        let lines: Vec<&str> = source.lines().collect();
        LayeredGraph::build(&parse_flowchart(&lines, &mut |_| {}).unwrap()).unwrap()
    }

    fn layer_of(g: &LayeredGraph, node: usize) -> usize {
        g.layers.iter().position(|l| l.contains(&node)).unwrap()
    }

    #[test]
    fn real_nodes_sit_on_even_layers() {
        let g = build("flowchart TD\nA --> B\nB --> C");
        let layers: Vec<usize> = (0..g.n_real).map(|n| layer_of(&g, n)).collect();
        assert_eq!(layers, vec![0, 2, 4]);
    }

    #[test]
    fn an_edge_between_neighbouring_real_layers_gets_one_dummy() {
        let g = build("flowchart TD\nA --> B\nA --> C");
        assert_eq!(g.dummy_chain, vec![0, 1]);
        for chain in &g.chains {
            assert_eq!(chain.nodes.len(), 3);
            assert_eq!(layer_of(&g, chain.nodes[1]) % 2, 1);
        }
    }

    #[test]
    fn a_skipping_edge_gets_a_dummy_on_every_layer_it_crosses() {
        // A, B, C on layers 0, 2, 4; A -> C crosses layers 1, 2 and 3.
        let g = build("flowchart TD\nA --> B\nB --> C\nA --> C");
        assert_eq!(g.n_real, 3);
        assert_eq!(g.dummy_chain, vec![0, 1, 2, 2, 2]);
        assert_eq!(g.chains[2].nodes, vec![0, 5, 6, 7, 2]);
        let dummy_layers: Vec<usize> = g.chains[2].nodes[1..4]
            .iter()
            .map(|&n| layer_of(&g, n))
            .collect();
        assert_eq!(dummy_layers, vec![1, 2, 3]);
    }

    #[test]
    fn the_edge_skipping_the_middle_node_runs_beside_it() {
        let g = build(
            "flowchart LR\nA[Start] --> B{Choice}\nB -->|short| D[End]\nB -->|long| C[Middle] --> D",
        );
        // Nodes: A=0, B=1, D=2, C=3. B -> D crosses C's layer.
        let skipping = g.chains.iter().find(|c| c.nodes.len() == 5).unwrap();
        assert_eq!((skipping.nodes[0], skipping.nodes[4]), (1, 2));
        let beside_c = skipping.nodes[2];
        assert!(g.is_dummy(beside_c));
        assert_eq!(layer_of(&g, beside_c), layer_of(&g, 3));
    }

    #[test]
    fn a_label_goes_on_the_first_odd_layer_dummy_for_short_chains() {
        let g = build("flowchart TD\nA -->|yes| B\nA --> C");
        assert_eq!(g.chains[0].label_slot, Some(g.chains[0].nodes[1]));
        assert_eq!(g.chains[1].label_slot, None);
    }

    #[test]
    fn a_label_on_a_long_chain_sits_on_an_odd_layer() {
        let g = build("flowchart TD\nA --> B\nB --> C\nC --> D\nA -->|skip| D");
        let chain = g.chains.iter().find(|c| c.label_slot.is_some()).unwrap();
        let slot = chain.label_slot.unwrap();
        assert!(chain.nodes.contains(&slot));
        assert_eq!(layer_of(&g, slot) % 2, 1);
    }

    #[test]
    fn a_blank_label_is_not_a_label() {
        let g = build("flowchart TD\nA --> B");
        assert_eq!(g.chains[0].label_slot, None);
    }

    #[test]
    fn a_back_edge_is_chained_in_layer_order_and_marked_reversed() {
        let g = build("flowchart TD\nA --> B\nB --> C\nC --> A");
        let back = g.chains.iter().find(|c| c.reversed).unwrap();
        assert_eq!(back.edge, 2);
        assert_eq!(back.nodes.first(), Some(&0));
        assert_eq!(back.nodes.last(), Some(&2));
        assert_eq!(back.nodes.len(), 5);
    }

    #[test]
    fn self_loops_are_dropped() {
        let g = build("flowchart TD\nA --> A\nA --> B");
        assert_eq!(g.chains.len(), 1);
    }

    #[test]
    fn adjacency_links_consecutive_chain_nodes() {
        let g = build("flowchart TD\nA --> B\nB --> C\nA --> C");
        let (up, down) = g.adjacency();
        assert_eq!(down[0].len(), 2);
        assert_eq!(up[2].len(), 2);
        assert_eq!(up[5], vec![0]);
        assert_eq!(down[5], vec![6]);
    }
}
