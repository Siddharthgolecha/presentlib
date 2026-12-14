//! Cycle removal and layer assignment.

use std::collections::HashSet;

use crate::flowchart::{FlowEdge, FlowGraph};

/// One flowchart edge after cycle removal: always points from a lower layer to a higher one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DagEdge {
    /// Index into `FlowGraph::edges`.
    pub edge: usize,
    pub from: usize,
    pub to: usize,
    /// The original edge points the other way (`from`/`to` were swapped to break a cycle).
    pub reversed: bool,
}

/// Reverse back edges (found by DFS) so the graph is acyclic. Self-loops are dropped.
pub(super) fn acyclic_edges(graph: &FlowGraph) -> Vec<DagEdge> {
    let back_edges = find_back_edges(graph.nodes.len(), &graph.edges);
    graph
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.from != e.to)
        .map(|(edge, e)| {
            let reversed = back_edges.contains(&edge);
            let (from, to) = if reversed {
                (e.to, e.from)
            } else {
                (e.from, e.to)
            };
            DagEdge {
                edge,
                from,
                to,
                reversed,
            }
        })
        .collect()
}

/// Longest-path layering, then compaction of sources. Returns each node's layer.
///
/// Compaction: a node with no incoming edge moves down to sit directly above its nearest
/// successor. It has no incoming edges to lengthen, so this only removes edge spans, and with
/// them the dummy nodes that spans cost.
pub(super) fn assign_layers(n: usize, edges: &[DagEdge]) -> Vec<usize> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for e in edges {
        adj[e.from].push(e.to);
        in_deg[e.to] += 1;
    }
    let sources: Vec<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();

    let mut layer = vec![0usize; n];
    let mut queue = sources.clone();
    let mut head = 0usize;
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        for &v in &adj[u] {
            layer[v] = layer[v].max(layer[u] + 1);
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                queue.push(v);
            }
        }
    }

    for u in sources {
        if let Some(nearest) = adj[u].iter().map(|&v| layer[v]).min() {
            layer[u] = nearest - 1;
        }
    }
    layer
}

/// Iterative depth-first search recording edges pointing back to an active ancestor.
fn mark_back_edges(
    start: usize,
    adj: &[Vec<(usize, usize)>],
    state: &mut [u8],
    back: &mut HashSet<usize>,
) {
    state[start] = 1;
    let mut stack = vec![(start, 0usize)];
    while let Some((u, idx)) = stack.last_mut() {
        let u = *u;
        if let Some(&(v, ei)) = adj[u].get(*idx) {
            *idx += 1;
            if state[v] == 1 {
                back.insert(ei);
            } else if state[v] == 0 {
                state[v] = 1;
                stack.push((v, 0));
            }
        } else {
            state[u] = 2;
            stack.pop();
        }
    }
}

fn find_back_edges(n: usize, edges: &[FlowEdge]) -> HashSet<usize> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, e) in edges.iter().enumerate() {
        adj[e.from].push((e.to, ei));
    }
    let mut state = vec![0u8; n]; // 0 = unvisited, 1 = visiting, 2 = done
    let mut back = HashSet::new();
    for i in 0..n {
        if state[i] == 0 {
            mark_back_edges(i, &adj, &mut state, &mut back);
        }
    }
    back
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(edge: usize, from: usize, to: usize) -> DagEdge {
        DagEdge {
            edge,
            from,
            to,
            reversed: false,
        }
    }

    #[test]
    fn longest_path_layers_a_chain_with_a_shortcut() {
        let edges = [edge(0, 0, 1), edge(1, 1, 2), edge(2, 0, 2)];
        assert_eq!(assign_layers(3, &edges), vec![0, 1, 2]);
    }

    #[test]
    fn a_source_moves_down_next_to_its_nearest_successor() {
        // 0 -> 1 -> 2 -> 3 is the long path; 4 -> 3 would span three layers from layer 0.
        let edges = [edge(0, 0, 1), edge(1, 1, 2), edge(2, 2, 3), edge(3, 4, 3)];
        assert_eq!(assign_layers(5, &edges), vec![0, 1, 2, 3, 2]);
    }

    #[test]
    fn the_first_layer_keeps_a_node_after_compaction() {
        let edges = [edge(0, 0, 1), edge(1, 2, 1)];
        let layers = assign_layers(3, &edges);
        assert_eq!(layers, vec![0, 1, 0]);
    }
}
