//! Snapshot test for `compile_diagram`: flowcharts in every direction and size (cycles,
//! subgraphs, self-loops, styles) and sequence diagrams.
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-diagram`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::{collections::BTreeMap, fmt::Write as _};

use presentlib_diagram::{DiagramElement, DiagramElementKind, compile_diagram};
use presentlib_ir::{ShapeKind, Theme};

const FLOWCHARTS: &[&str] = &[
    "A[Start] --> B{Choice}\nB -->|yes| C(Done)\nB -->|no| D[(Store)]\nD --> A",
    "A --> B --> C\nA --> C\nC --> A",
    "A --> A\nA --> B\nB -.-> C\nC ==> D",
    "subgraph one [Group One]\n  A --> B\nend\nsubgraph two\n  C --> D\nend\nB --> C",
    "A([Rounded]) --> B[[Sub]]\nB --> C((Circle))\nC --> D>Flag]\nstyle A fill:#f9f,stroke:#333\nclassDef hot fill:#f00\nclass B hot",
    "A[Only]",
    "A --> B\nA --> C\nA --> D\nB --> E\nC --> E\nD --> E\nE --> F\nF --> G\nF --> H",
    // An edge that skips a layer, with labels on both branches.
    "A[Start] --> B{Choice}\nB -->|short| D[End]\nB -->|long| C[Middle] --> D",
    // Two edges skip layers.
    "A --> B --> C --> D\nA -->|skip one| C\nA -->|skip two| D",
    // A back edge across several layers.
    "A --> B --> C --> D\nD -->|retry| A",
    // A labelled diamond with three outputs.
    "A[Start] --> B{Route?}\nB -->|fast| C[Express]\nB -->|slow| D[Standard]\nB -->|hold| E[Review]\nC --> F[Done]\nD --> F\nE --> F",
    // A decision with a merge after both branches (from the former pitch-deck example).
    "A[Problem] --> B[Solution]\nB --> C{Conflict?}\nC -->|yes| D[Resolve]\nC -->|no| E[Timeline]\nD --> E",
];
const DIRECTIONS: &[&str] = &["TD", "TB", "BT", "LR", "RL"];
const SEQUENCES: &[&str] = &[
    "participant A as Alice\nparticipant B as Bob\nA->>B: Hello\nB-->>A: Hi\nA-)B: async\nNote over A,B: shared\nNote right of B: aside",
    "A->>A: self\nloop Every minute\n  A->>B: ping\nend\nalt ok\n  B->>A: pong\nelse fail\n  B-xA: err\nend",
    "actor U\nU->>S: request\nactivate S\nS->>D: query\nD-->>S: rows\ndeactivate S\nS-->>U: response",
];
const SIZES: &[(f32, f32)] = &[(400.0, 300.0), (800.0, 400.0), (120.0, 90.0)];

fn dump(log: &mut String, label: &str, source: &str, w: f32, h: f32) {
    let theme = Theme::default_theme();
    writeln!(log, "=== {label} {w}x{h}\n{source}").unwrap();
    match compile_diagram(source, w, h, &theme) {
        Ok(elements) => {
            for e in elements {
                writeln!(log, "{e:?}").unwrap();
            }
        }
        Err(e) => writeln!(log, "ERR {e:?}").unwrap(),
    }
}

/// Axis-aligned box `(x0, y0, x1, y1)`.
type Bounds = (f32, f32, f32, f32);

fn overlaps(a: Bounds, b: Bounds) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

fn shrink(b: Bounds, by: f32) -> Bounds {
    (b.0 + by, b.1 + by, b.2 - by, b.3 - by)
}

/// Node boxes: every shape except the dashed subgraph frames.
fn node_boxes(elements: &[DiagramElement]) -> Vec<Bounds> {
    elements
        .iter()
        .filter(|e| matches!(e.kind, DiagramElementKind::Shape { bold: false, .. }))
        .map(|e| (e.x, e.y, e.x + e.width, e.y + e.height))
        .collect()
}

/// Estimated label box, centred on the label anchor.
fn label_box(e: &DiagramElement, text: &str, (x, y): (f32, f32)) -> Bounds {
    let w = text.chars().count() as f32 * e.font_size * 0.5 + 4.0;
    let h = e.font_size * 1.1;
    (x - w * 0.5, y - h * 0.5, x + w * 0.5, y + h * 0.5)
}

/// Every route segment stays out of the nodes (apart from its own end nodes, which it meets
/// at the ports), and, when `check_labels` is set, no label box touches a node or another label.
///
/// Labels are not checked on a tiny canvas: the layout shrinks with the canvas but the label
/// font stops at its minimum size, so labels cannot shrink with it.
fn check_geometry(
    source: &str,
    elements: &[DiagramElement],
    check_labels: bool,
    problems: &mut Vec<String>,
) {
    let nodes = node_boxes(elements);
    let mut labels: Vec<(String, Bounds)> = Vec::new();
    for e in elements {
        let DiagramElementKind::Connector { label, .. } = &e.kind else {
            continue;
        };
        let route = e
            .connector_route
            .as_ref()
            .unwrap_or_else(|| panic!("flowchart connector without a route:\n{source}"));
        let touches = |p: (f32, f32), n: &Bounds| {
            p.0 >= n.0 - 0.5 && p.0 <= n.2 + 0.5 && p.1 >= n.1 - 0.5 && p.1 <= n.3 + 0.5
        };
        let (first, last) = (route.points[0], *route.points.last().unwrap());
        let segments = route.points.len() - 1;
        for (i, w) in route.points.windows(2).enumerate() {
            if (w[0].0 - w[1].0).abs() >= 0.01 && (w[0].1 - w[1].1).abs() >= 0.01 {
                problems.push(format!("diagonal segment {w:?}:\n{source}"));
            }
            let seg = (
                w[0].0.min(w[1].0),
                w[0].1.min(w[1].1),
                w[0].0.max(w[1].0),
                w[0].1.max(w[1].1),
            );
            for n in &nodes {
                let own_end =
                    (i == 0 && touches(first, n)) || (i + 1 == segments && touches(last, n));
                if own_end {
                    continue;
                }
                if overlaps(seg, shrink(*n, 0.5)) {
                    problems.push(format!("segment {w:?} crosses node {n:?}:\n{source}"));
                }
            }
        }
        if let (Some(text), Some(at)) = (label.as_deref(), route.label_at) {
            let on_route = route.points.windows(2).any(|w| {
                at.0 >= w[0].0.min(w[1].0) - 0.01
                    && at.0 <= w[0].0.max(w[1].0) + 0.01
                    && at.1 >= w[0].1.min(w[1].1) - 0.01
                    && at.1 <= w[0].1.max(w[1].1) + 0.01
            });
            if !on_route {
                problems.push(format!("label {text:?} is off its route:\n{source}"));
            }
            labels.push((text.to_string(), label_box(e, text, at)));
        }
    }
    if !check_labels {
        return;
    }
    for (i, (name, lb)) in labels.iter().enumerate() {
        for n in &nodes {
            if overlaps(*lb, *n) {
                problems.push(format!("label {name:?} overlaps node {n:?}:\n{source}"));
            }
        }
        for (other, ob) in &labels[i + 1..] {
            if overlaps(*lb, *ob) {
                problems.push(format!("labels {name:?} and {other:?} overlap:\n{source}"));
            }
        }
    }
}

#[test]
fn flowchart_edges_avoid_nodes_and_labels_stay_clear() {
    let theme = Theme::default_theme();
    let mut problems = Vec::new();
    for body in FLOWCHARTS {
        for dir in DIRECTIONS {
            for &(w, h) in SIZES {
                let source = format!("flowchart {dir}\n{body}");
                let elements = compile_diagram(&source, w, h, &theme).unwrap();
                let source = format!("{source}\n({w}x{h})");
                check_geometry(&source, &elements, w >= 400.0, &mut problems);
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{}:\n{}",
        problems.len(),
        problems.join("\n---\n")
    );
}

#[test]
fn flowchart_routes_end_at_side_centres_and_reduce_bends() {
    let theme = Theme::default_theme();
    let mut histogram = BTreeMap::new();
    for body in FLOWCHARTS {
        for dir in DIRECTIONS {
            for &(w, h) in SIZES {
                let source = format!("flowchart {dir}\n{body}");
                let elements = compile_diagram(&source, w, h, &theme).unwrap();
                let nodes = node_boxes(&elements);
                for route in elements.iter().filter_map(|e| e.connector_route.as_ref()) {
                    let points = &route.points;
                    for (port, next) in [
                        (points[0], points[1]),
                        (points[points.len() - 1], points[points.len() - 2]),
                    ] {
                        let horizontal = matches!(*dir, "LR" | "RL");
                        let on_side = nodes.iter().any(|&(x0, y0, x1, y1)| {
                            let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
                            let expected = if horizontal {
                                (if next.0 > port.0 { x1 } else { x0 }, cy)
                            } else {
                                (cx, if next.1 > port.1 { y1 } else { y0 })
                            };
                            (expected.0 - port.0).abs() <= 0.5 && (expected.1 - port.1).abs() <= 0.5
                        });
                        assert!(on_side, "{port:?} is off the side centre:\n{source}");
                    }
                    *histogram.entry(points.len() - 2).or_insert(0) += 1;
                }
            }
        }
    }
    let count: usize = histogram.values().sum();
    let bends: usize = histogram.iter().map(|(n, routes)| n * routes).sum();
    assert_eq!(count, 765);
    assert!(bends <= 750, "bend regression: {bends}, {histogram:?}");
    println!("{bends} bends: {histogram:?}");
}

#[test]
fn same_direction_forks_and_joins_share_their_first_or_last_segment() {
    let source = "flowchart LR\nA --> B\nA --> C\nA --> D\nA --> E\nA --> F\nB --> G\nC --> G\nD --> G\nE --> G\nF --> G";
    let elements = compile_diagram(source, 800.0, 400.0, &Theme::default_theme()).unwrap();
    let routes: Vec<_> = elements
        .iter()
        .filter_map(|e| e.connector_route.as_ref())
        .collect();
    assert_eq!(routes.len(), 10);
    for (group, outgoing) in [(&routes[..5], true), (&routes[5..], false)] {
        let mut shared_pairs = 0;
        for (i, a) in group.iter().enumerate() {
            for b in &group[i + 1..] {
                if a.points.len() != 4 || b.points.len() != 4 {
                    continue;
                }
                let segment = |p: &[(f32, f32)]| {
                    if outgoing {
                        [p[0], p[1], p[2]]
                    } else {
                        [p[3], p[2], p[1]]
                    }
                };
                let (a, b) = (segment(&a.points), segment(&b.points));
                if (a[2].1 - a[1].1) * (b[2].1 - b[1].1) > 0.0 {
                    assert_eq!(&a[..2], &b[..2]);
                    shared_pairs += 1;
                }
            }
        }
        assert!(shared_pairs > 0);
    }
}

#[test]
fn three_way_branch_has_one_crossbar_at_each_end() {
    let source = format!("flowchart LR\n{}", FLOWCHARTS[10]);
    let elements = compile_diagram(&source, 800.0, 400.0, &Theme::default_theme()).unwrap();
    let routes: Vec<_> = elements
        .iter()
        .filter_map(|e| e.connector_route.as_ref())
        .collect();
    let (fast, slow, hold) = (routes[1], routes[2], routes[3]);
    assert_eq!(fast.points.len(), 4);
    assert_eq!(slow.points.len(), 2);
    assert_eq!(hold.points.len(), 4);
    assert_eq!(fast.points[..2], hold.points[..2]);
    assert!(slow.label_at.unwrap().0 > fast.points[1].0);
    let (express, review) = (routes[4], routes[6]);
    assert_eq!(express.points.len(), 4);
    assert_eq!(review.points.len(), 4);
    assert_eq!(express.points[2..], review.points[2..]);
}

#[test]
fn labels_on_a_shared_straight_route_have_separate_space() {
    let theme = Theme::default_theme();
    for dir in DIRECTIONS {
        let source = format!("flowchart {dir}\nA -->|First branch| B\nA -->|Second branch| B");
        let elements = compile_diagram(&source, 400.0, 300.0, &theme).unwrap();
        let mut problems = Vec::new();
        check_geometry(&source, &elements, true, &mut problems);
        let routes: Vec<_> = elements
            .iter()
            .filter_map(|e| e.connector_route.as_ref())
            .collect();
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].points, routes[1].points);
        assert_ne!(routes[0].label_at.unwrap(), routes[1].label_at.unwrap());
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

#[test]
fn flowchart_diamonds_keep_their_edges_on_the_outline() {
    let theme = Theme::default_theme();
    let src = "flowchart TD\nA --> B{Pick}\nB -->|x| C\nB -->|y| D";
    let elements = compile_diagram(src, 400.0, 300.0, &theme).unwrap();
    let diamond = elements
        .iter()
        .find(|e| {
            matches!(
                e.kind,
                DiagramElementKind::Shape {
                    shape: ShapeKind::Diamond,
                    ..
                }
            )
        })
        .unwrap();
    let (cx, cy) = (
        diamond.x + diamond.width * 0.5,
        diamond.y + diamond.height * 0.5,
    );
    for e in &elements {
        let (DiagramElementKind::Connector { .. }, Some(route)) = (&e.kind, &e.connector_route)
        else {
            continue;
        };
        for p in [route.points[0], *route.points.last().unwrap()] {
            let inside_box = p.0 >= diamond.x - 0.5
                && p.0 <= diamond.x + diamond.width + 0.5
                && p.1 >= diamond.y - 0.5
                && p.1 <= diamond.y + diamond.height + 0.5;
            if inside_box {
                let reach = (p.0 - cx).abs() / (diamond.width * 0.5)
                    + (p.1 - cy).abs() / (diamond.height * 0.5);
                assert!((reach - 1.0).abs() < 0.02, "port {p:?} is off the outline");
            }
        }
    }
}

#[test]
fn diagrams_lay_out_the_same_elements() {
    let mut log = String::new();
    for (i, body) in FLOWCHARTS.iter().enumerate() {
        for dir in DIRECTIONS {
            for &(w, h) in SIZES {
                let source = format!("flowchart {dir}\n{body}");
                dump(&mut log, &format!("flowchart#{i}/{dir}"), &source, w, h);
            }
        }
    }
    for (i, body) in SEQUENCES.iter().enumerate() {
        for &(w, h) in SIZES {
            let source = format!("sequenceDiagram\n{body}");
            dump(&mut log, &format!("sequence#{i}"), &source, w, h);
        }
    }
    for bad in [
        "",
        "%% only comment",
        "pie\n\"a\": 1",
        "flowchart TD\nA -->",
    ] {
        dump(&mut log, "edge", bad, 200.0, 100.0);
    }
    snapshot::assert_snapshot("diagram_layout", &log);
}
