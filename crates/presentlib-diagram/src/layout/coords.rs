//! Cross-axis coordinates for the nodes and dummies of a layered graph.
//!
//! Each layer is placed by repeatedly pulling every node toward the mean position of its
//! neighbours in the adjacent layers, then pushing nodes apart just enough to respect the
//! minimum distance between neighbours in the layer. This gives preferred coordinates for
//! block alignment, which gives compatible chains a common coordinate for straight routes.

use std::collections::VecDeque;

/// Alternating down/up sweeps over all layers.
const SWEEPS: usize = 12;

/// Centre positions along the cross axis, one per node.
///
/// `min_dist(a, b)` is the least distance between the centres of `a` and `b` when `a` sits
/// directly before `b` in a layer. `up` and `down` are the neighbour lists of
/// [`LayeredGraph::adjacency`](super::layered::LayeredGraph::adjacency).
pub(super) fn assign_cross(
    layers: &[Vec<usize>],
    up: &[Vec<usize>],
    down: &[Vec<usize>],
    min_dist: impl Fn(usize, usize) -> f32,
) -> Vec<f32> {
    let mut pos = vec![0.0f32; up.len()];
    for layer in layers {
        let packed = resolve(layer, &vec![0.0; layer.len()], &min_dist);
        let shift = packed.last().map_or(0.0, |last| (last + packed[0]) * 0.5);
        for (&u, p) in layer.iter().zip(packed) {
            pos[u] = p - shift;
        }
    }
    for sweep in 0..SWEEPS {
        let order: Vec<&Vec<usize>> = if sweep % 2 == 0 {
            layers.iter().collect()
        } else {
            layers.iter().rev().collect()
        };
        for layer in order {
            let desired: Vec<f32> = layer
                .iter()
                .map(|&u| pull(u, up, down, &pos).unwrap_or(pos[u]))
                .collect();
            for (&u, p) in layer.iter().zip(resolve(layer, &desired, &min_dist)) {
                pos[u] = p;
            }
        }
    }
    pos
}

/// Mean position of `u`'s neighbours in both adjacent layers.
fn pull(u: usize, up: &[Vec<usize>], down: &[Vec<usize>], pos: &[f32]) -> Option<f32> {
    let neighbours = up[u].iter().chain(&down[u]);
    let count = up[u].len() + down[u].len();
    (count > 0).then(|| neighbours.map(|&n| pos[n]).sum::<f32>() / count as f32)
}

/// Align nodes and through-tracks in blocks, as in Brandes–Köpf placement. Only even layers
/// carry tracks through node rows. Odd layers retain the preferred positions for edge labels.
pub(super) fn align_tracks<'a>(
    layers: &[Vec<usize>],
    tracks: impl IntoIterator<Item = &'a [usize]>,
    preferred: &[f32],
    min_dist: &impl Fn(usize, usize) -> f32,
) -> Vec<f32> {
    let constraints: Vec<_> = layers
        .iter()
        .step_by(2)
        .flat_map(|layer| {
            layer
                .windows(2)
                .map(|pair| (pair[0], pair[1], min_dist(pair[0], pair[1])))
        })
        .collect();
    let mut block: Vec<usize> = (0..preferred.len()).collect();
    for track in tracks {
        if try_align(track, &mut block, &constraints) {
            continue;
        }
        if track.len() == 2 {
            continue;
        }
        // Try a single jog before accepting a route with shifts in several gaps.
        let mut splits: Vec<_> = (1..track.len()).collect();
        splits.sort_by_key(|&i| i.abs_diff(track.len() - i));
        if splits.into_iter().any(|i| {
            let mut candidate = block.clone();
            if try_align(&track[..i], &mut candidate, &constraints)
                && try_align(&track[i..], &mut candidate, &constraints)
            {
                block = candidate;
                true
            } else {
                false
            }
        }) {
            continue;
        }
        for pair in track.windows(2) {
            try_align(pair, &mut block, &constraints);
        }
    }

    let (order, next) = block_order(&block, &constraints).unwrap_or_else(|| {
        let identity: Vec<usize> = (0..preferred.len()).collect();
        block_order(&identity, &constraints)
            .unwrap_or_else(|| (identity, vec![Vec::new(); preferred.len()]))
    });
    let mut desired = vec![0.0; preferred.len()];
    let mut count = vec![0; preferred.len()];
    for (&group, &p) in block.iter().zip(preferred) {
        desired[group] += p;
        count[group] += 1;
    }
    for &group in &order {
        desired[group] /= count[group].max(1) as f32;
    }
    let mut pos = desired.clone();
    for &group in &order {
        for &(after, distance) in &next[group] {
            pos[after] = pos[after].max(pos[group] + distance);
        }
    }
    // Move back toward the preferred positions while keeping all successor constraints.
    for &group in order.iter().rev() {
        let upper = next[group]
            .iter()
            .map(|&(after, distance)| pos[after] - distance)
            .fold(f32::INFINITY, f32::min);
        pos[group] = desired[group].max(pos[group].min(upper));
    }
    block.iter().map(|&group| pos[group]).collect()
}

type Separation = (usize, usize, f32);
type Successors = Vec<Vec<(usize, f32)>>;

fn try_align(track: &[usize], block: &mut Vec<usize>, constraints: &[Separation]) -> bool {
    let root = block[track[0]];
    if track.iter().all(|&node| block[node] == root) {
        return true;
    }
    let mut merged = vec![false; block.len()];
    for &node in track {
        merged[block[node]] = true;
    }
    let candidate: Vec<_> = block
        .iter()
        .map(|&group| if merged[group] { root } else { group })
        .collect();
    if block_order(&candidate, constraints).is_none() {
        return false;
    }
    *block = candidate;
    true
}

/// Every separation is positive, so a directed cycle makes an alignment impossible.
fn block_order(block: &[usize], constraints: &[Separation]) -> Option<(Vec<usize>, Successors)> {
    let mut next = vec![Vec::new(); block.len()];
    let mut incoming = vec![0; block.len()];
    for &(a, b, gap) in constraints {
        let (from, to) = (block[a], block[b]);
        if from == to {
            return None;
        }
        next[from].push((to, gap));
        incoming[to] += 1;
    }
    let mut queue: VecDeque<_> = (0..block.len()).filter(|&i| incoming[i] == 0).collect();
    let mut order = Vec::with_capacity(block.len());
    while let Some(i) = queue.pop_front() {
        order.push(i);
        for &(j, _) in &next[i] {
            incoming[j] -= 1;
            if incoming[j] == 0 {
                queue.push_back(j);
            }
        }
    }
    (order.len() == block.len()).then_some((order, next))
}

/// The positions closest to `desired` (in the least-squares sense) that keep the layer's order
/// and the minimum distance between neighbours.
fn resolve(layer: &[usize], desired: &[f32], min_dist: &impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let mut offset = 0.0f32;
    let mut shifted = Vec::with_capacity(layer.len());
    let mut offsets = Vec::with_capacity(layer.len());
    for (i, &u) in layer.iter().enumerate() {
        if i > 0 {
            offset += min_dist(layer[i - 1], u);
        }
        offsets.push(offset);
        shifted.push(desired[i] - offset);
    }
    non_decreasing_fit(&shifted)
        .into_iter()
        .zip(offsets)
        .map(|(fit, off)| fit + off)
        .collect()
}

/// Pool-adjacent-violators: the non-decreasing sequence closest to `values`.
fn non_decreasing_fit(values: &[f32]) -> Vec<f32> {
    let mut blocks: Vec<(f32, usize)> = Vec::new();
    for &v in values {
        blocks.push((v, 1));
        while let [.., (s1, c1), (s2, c2)] = blocks[..] {
            if s1 / c1 as f32 <= s2 / c2 as f32 {
                break;
            }
            blocks.truncate(blocks.len() - 2);
            blocks.push((s1 + s2, c1 + c2));
        }
    }
    blocks
        .into_iter()
        .flat_map(|(sum, count)| std::iter::repeat_n(sum / count as f32, count))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adjacency(n: usize, links: &[(usize, usize)]) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
        let mut up = vec![Vec::new(); n];
        let mut down = vec![Vec::new(); n];
        for &(a, b) in links {
            down[a].push(b);
            up[b].push(a);
        }
        (up, down)
    }

    fn gap_10(_: usize, _: usize) -> f32 {
        10.0
    }

    #[test]
    fn a_straight_chain_shares_one_coordinate() {
        let (up, down) = adjacency(3, &[(0, 1), (1, 2)]);
        let layers = vec![vec![0], vec![1], vec![2]];
        let pos = assign_cross(&layers, &up, &down, gap_10);
        assert!((pos[0] - pos[1]).abs() < 1e-3 && (pos[1] - pos[2]).abs() < 1e-3);
    }

    #[test]
    fn a_single_child_aligns_with_its_parent() {
        let layers = vec![vec![0], vec![], vec![1, 2]];
        let pos = align_tracks(&layers, [&[0, 1][..]], &[0.0, -20.0, 20.0], &gap_10);
        assert_eq!(pos[0], pos[1]);
        assert!(pos[2] >= pos[1] + 10.0);
    }

    #[test]
    fn an_unblocked_long_track_aligns_with_both_endpoints() {
        let layers = vec![vec![0], vec![], vec![1, 2], vec![], vec![3]];
        let pos = align_tracks(&layers, [&[0, 1, 3][..]], &[3.0, -15.0, 5.0, 9.0], &gap_10);
        assert_eq!(pos[0], pos[1]);
        assert_eq!(pos[1], pos[3]);
        assert!(pos[2] >= pos[1] + 10.0);
    }

    #[test]
    fn alignment_cannot_collapse_neighbours_in_the_same_layer() {
        let layers = vec![vec![0, 1], vec![], vec![2]];
        let pos = align_tracks(
            &layers,
            [&[0, 2][..], &[1, 2][..]],
            &[-10.0, 10.0, 0.0],
            &gap_10,
        );
        assert_eq!(pos[0], pos[2]);
        assert!(pos[1] >= pos[0] + 10.0);
    }

    #[test]
    fn nodes_in_a_layer_keep_their_order_and_distance() {
        let (up, down) = adjacency(5, &[(0, 2), (0, 3), (0, 4), (1, 3)]);
        let layers = vec![vec![0, 1], vec![2, 3, 4]];
        let pos = assign_cross(&layers, &up, &down, gap_10);
        for layer in &layers {
            for pair in layer.windows(2) {
                assert!(pos[pair[1]] - pos[pair[0]] >= 10.0 - 1e-3, "{pos:?}");
            }
        }
    }

    #[test]
    fn a_parent_sits_at_the_middle_of_two_children() {
        let (up, down) = adjacency(3, &[(0, 1), (0, 2)]);
        let layers = vec![vec![0], vec![1, 2]];
        let pos = assign_cross(&layers, &up, &down, gap_10);
        assert!((pos[0] - (pos[1] + pos[2]) * 0.5).abs() < 1e-3, "{pos:?}");
    }

    #[test]
    fn the_fit_is_non_decreasing_and_keeps_sorted_input() {
        assert_eq!(non_decreasing_fit(&[1.0, 2.0, 3.0]), vec![1.0, 2.0, 3.0]);
        assert_eq!(non_decreasing_fit(&[3.0, 1.0]), vec![2.0, 2.0]);
    }

    #[test]
    fn a_node_without_neighbours_still_gets_a_position() {
        let (up, down) = adjacency(2, &[]);
        let pos = assign_cross(&[vec![0, 1]], &up, &down, gap_10);
        assert!((pos[1] - pos[0] - 10.0).abs() < 1e-3);
    }

    #[test]
    fn cyclic_constraints_fall_back_without_panic() {
        // Direct cycle in constraints: 0 -> 1 and 1 -> 0
        let constraints = vec![(0, 1, 10.0), (1, 0, 10.0)];
        let block = vec![0, 1];
        assert!(block_order(&block, &constraints).is_none());
    }
}
