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
//!
//! Module map:
//! - [`geometry`]: the routed result ([`Geometry`], [`RoutedEdge`]) and polyline helpers
//! - [`sizing`]: label and node sizes, track distances and layer/chain lookup tables
//! - [`gaps`]: shift channels, label room and flow bands of the gaps between node rows
//! - [`plan`]: [`build_geometry`], which compares candidate placements and routes the edges

mod gaps;
mod geometry;
mod plan;
mod sizing;

pub(super) use geometry::{Geometry, RoutedEdge, bounds};
pub(super) use plan::{Orientation, build_geometry};

#[cfg(test)]
use {
    super::Rect,
    super::layered::LayeredGraph,
    crate::flowchart::FlowGraph,
    gaps::{Piece, assign_channels},
    geometry::simplify,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flowchart::parse_flowchart;
    use crate::layout::ordering::minimize_crossings;
    use crate::layout::placement::node_sizes;

    fn geometry(source: &str) -> (FlowGraph, Geometry) {
        let lines: Vec<&str> = source.lines().collect();
        let graph = parse_flowchart(&lines, &mut |_| {}).unwrap();
        let mut layered = LayeredGraph::build(&graph).unwrap();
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
        let geo = build_geometry(
            &graph,
            &layered,
            &node_sizes(&graph),
            Orientation {
                horizontal,
                reversed,
            },
        );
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
