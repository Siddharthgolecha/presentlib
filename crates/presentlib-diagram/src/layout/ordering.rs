//! Node ordering within layers to reduce edge crossings (dummy nodes included).

use std::cmp::Ordering;

/// Rounds of alternating sweeps before giving up on further improvement.
const MAX_ROUNDS: usize = 24;
/// Rounds without a better crossing count before stopping early.
const PATIENCE: usize = 4;
/// Passes of adjacent swaps after each sweep.
const MAX_TRANSPOSE_PASSES: usize = 8;

/// Reorder every layer to reduce crossings.
///
/// Alternates downward and upward barycenter sweeps, each followed by adjacent swaps, and keeps
/// the best ordering seen. `up[u]` and `down[u]` list `u`'s neighbours in the previous and the
/// next layer.
pub(super) fn minimize_crossings(
    layers: &mut [Vec<usize>],
    up: &[Vec<usize>],
    down: &[Vec<usize>],
) {
    let mut pos = positions(layers, up.len());
    let mut best = layers.to_vec();
    let mut best_crossings = count_crossings(layers, down, &pos);
    let mut stale = 0;
    for round in 0..MAX_ROUNDS {
        if best_crossings == 0 || stale >= PATIENCE {
            break;
        }
        let adj = Adjacency { up, down };
        if round % 2 == 0 {
            for layer in layers.iter_mut().skip(1) {
                reorder_by_barycenter(layer, up, &mut pos);
            }
        } else {
            let last = layers.len().saturating_sub(1);
            for layer in layers.iter_mut().take(last).rev() {
                reorder_by_barycenter(layer, down, &mut pos);
            }
        }
        transpose(layers, &adj, &mut pos);
        let crossings = count_crossings(layers, down, &pos);
        if crossings < best_crossings {
            best_crossings = crossings;
            best.clone_from_slice(layers);
            stale = 0;
        } else {
            stale += 1;
        }
    }
    layers.clone_from_slice(&best);
}

/// Crossings between every pair of adjacent layers for the current ordering.
#[cfg(test)]
pub(super) fn crossings(layers: &[Vec<usize>], down: &[Vec<usize>]) -> usize {
    count_crossings(layers, down, &positions(layers, down.len()))
}

fn positions(layers: &[Vec<usize>], node_count: usize) -> Vec<usize> {
    let mut pos = vec![0usize; node_count];
    for layer in layers {
        for (p, &u) in layer.iter().enumerate() {
            pos[u] = p;
        }
    }
    pos
}

fn count_crossings(layers: &[Vec<usize>], down: &[Vec<usize>], pos: &[usize]) -> usize {
    layers
        .iter()
        .map(|layer| {
            let links: Vec<(usize, usize)> = layer
                .iter()
                .flat_map(|&u| down[u].iter().map(move |&v| (pos[u], pos[v])))
                .collect();
            let mut count = 0;
            for (i, a) in links.iter().enumerate() {
                for b in &links[i + 1..] {
                    if (a.0 < b.0 && a.1 > b.1) || (a.0 > b.0 && a.1 < b.1) {
                        count += 1;
                    }
                }
            }
            count
        })
        .sum()
}

/// Sort the nodes that have neighbours by the mean position of those neighbours. Nodes without
/// neighbours keep their slot, so they do not drift to an end of the layer.
fn reorder_by_barycenter(layer: &mut [usize], neighbours: &[Vec<usize>], pos: &mut [usize]) {
    let slots: Vec<usize> = (0..layer.len())
        .filter(|&i| !neighbours[layer[i]].is_empty())
        .collect();
    let mut keyed: Vec<(usize, f32)> = slots
        .iter()
        .map(|&i| {
            let u = layer[i];
            let sum: usize = neighbours[u].iter().map(|&n| pos[n]).sum();
            (u, sum as f32 / neighbours[u].len() as f32)
        })
        .collect();
    keyed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal));
    for (&slot, &(u, _)) in slots.iter().zip(&keyed) {
        layer[slot] = u;
    }
    for (p, &u) in layer.iter().enumerate() {
        pos[u] = p;
    }
}

struct Adjacency<'a> {
    up: &'a [Vec<usize>],
    down: &'a [Vec<usize>],
}

/// Swap adjacent nodes while that lowers the crossings around them.
fn transpose(layers: &mut [Vec<usize>], adj: &Adjacency<'_>, pos: &mut [usize]) {
    for _ in 0..MAX_TRANSPOSE_PASSES {
        let mut improved = false;
        for layer in layers.iter_mut() {
            for i in 0..layer.len().saturating_sub(1) {
                let (u, v) = (layer[i], layer[i + 1]);
                let kept = pair_crossings(u, v, adj, pos);
                let swapped = pair_crossings(v, u, adj, pos);
                if swapped < kept {
                    layer.swap(i, i + 1);
                    pos[u] = i + 1;
                    pos[v] = i;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
}

/// Crossings between the links of `left` and `right` when `left` sits directly before `right`.
fn pair_crossings(left: usize, right: usize, adj: &Adjacency<'_>, pos: &[usize]) -> usize {
    let inversions = |a: &[usize], b: &[usize]| {
        a.iter()
            .map(|&x| b.iter().filter(|&&y| pos[x] > pos[y]).count())
            .sum::<usize>()
    };
    inversions(&adj.up[left], &adj.up[right]) + inversions(&adj.down[left], &adj.down[right])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Adjacency from `(upper, lower)` links between nodes `0..n`.
    fn adjacency(n: usize, links: &[(usize, usize)]) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
        let mut up = vec![Vec::new(); n];
        let mut down = vec![Vec::new(); n];
        for &(a, b) in links {
            down[a].push(b);
            up[b].push(a);
        }
        (up, down)
    }

    #[test]
    fn counts_a_single_crossing() {
        let (_, down) = adjacency(4, &[(0, 3), (1, 2)]);
        assert_eq!(crossings(&[vec![0, 1], vec![2, 3]], &down), 1);
    }

    #[test]
    fn removes_a_crossing_that_a_reorder_can_fix() {
        let (up, down) = adjacency(4, &[(0, 3), (1, 2)]);
        let mut layers = vec![vec![0, 1], vec![2, 3]];
        minimize_crossings(&mut layers, &up, &down);
        assert_eq!(crossings(&layers, &down), 0);
    }

    #[test]
    fn reaches_the_optimum_on_a_small_known_graph() {
        // Three layers where the best order has no crossings: two parallel chains, listed crossed.
        let links = [(0, 3), (1, 2), (2, 5), (3, 4)];
        let (up, down) = adjacency(6, &links);
        let mut layers = vec![vec![0, 1], vec![2, 3], vec![4, 5]];
        assert!(crossings(&layers, &down) > 0);
        minimize_crossings(&mut layers, &up, &down);
        assert_eq!(crossings(&layers, &down), 0);
    }

    #[test]
    fn never_returns_more_crossings_than_it_started_with() {
        let links = [(0, 2), (0, 3), (1, 2), (1, 3), (2, 4), (3, 4), (2, 5)];
        let (up, down) = adjacency(6, &links);
        let mut layers = vec![vec![0, 1], vec![2, 3], vec![4, 5]];
        let before = crossings(&layers, &down);
        minimize_crossings(&mut layers, &up, &down);
        assert!(crossings(&layers, &down) <= before);
    }

    #[test]
    fn keeps_every_node_exactly_once() {
        let (up, down) = adjacency(5, &[(0, 3), (1, 2), (2, 4)]);
        let mut layers = vec![vec![0, 1], vec![2, 3], vec![4]];
        minimize_crossings(&mut layers, &up, &down);
        let mut all: Vec<usize> = layers.concat();
        all.sort_unstable();
        assert_eq!(all, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_node_without_neighbours_keeps_its_slot() {
        // Node 2 has no links in either direction; it stays between 1 and 3.
        let (up, down) = adjacency(5, &[(0, 1), (0, 3)]);
        let mut layers = vec![vec![0], vec![1, 2, 3], vec![4]];
        minimize_crossings(&mut layers, &up, &down);
        assert_eq!(layers[1][1], 2);
    }
}
