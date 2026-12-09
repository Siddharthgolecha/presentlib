use std::collections::{HashMap, HashSet};

use presentlib_ir::{Color, ConnectorRouting, ShapeKind, Theme};

use crate::flowchart::{FlowDir, FlowGraph};
use crate::{DiagramElement, DiagramElementKind};

const NODE_MIN_W: f32 = 88.0;
const NODE_H: f32 = 40.0;
const DIAMOND_H: f32 = 52.0;
const CIRCLE_D: f32 = 54.0;
const H_GAP: f32 = 34.0;
const V_GAP: f32 = 42.0;
const SUBGRAPH_PAD: f32 = 16.0;
const SUBGRAPH_HEADER: f32 = 22.0;
const OUTER_MARGIN: f32 = 10.0;

pub(crate) fn layout_flowchart(
    graph: &FlowGraph,
    target_w: f32,
    target_h: f32,
    theme: &Theme,
) -> Vec<DiagramElement> {
    let n = graph.nodes.len();
    if n == 0 {
        return Vec::new();
    }

    // 1. Break cycles via DFS to assign acyclic layer ranks
    let back_edges = find_back_edges(n, &graph.edges);
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for (ei, e) in graph.edges.iter().enumerate() {
        let (u, v) = if back_edges.contains(&ei) {
            (e.to, e.from)
        } else {
            (e.from, e.to)
        };
        if u != v {
            adj[u].push(v);
            in_deg[v] += 1;
        }
    }

    // 2. Longest-path topological layering
    let mut layer = vec![0usize; n];
    let mut queue: Vec<usize> = (0..n).filter(|&i| in_deg[i] == 0).collect();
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

    let max_layer = layer.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
    for (idx, &l) in layer.iter().enumerate() {
        layers[l].push(idx);
    }

    // 3. 2-pass barycenter crossing minimization
    let mut pos_in_layer = vec![0usize; n];
    for l in &layers {
        for (p, &u) in l.iter().enumerate() {
            pos_in_layer[u] = p;
        }
    }
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (u, vs) in adj.iter().enumerate() {
        for &v in vs {
            preds[v].push(u);
        }
    }
    for _ in 0..2 {
        for layer in layers.iter_mut().skip(1) {
            layer.sort_by(|&a, &b| {
                let ba = barycenter(&preds[a], &pos_in_layer);
                let bb = barycenter(&preds[b], &pos_in_layer);
                ba.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal)
            });
            for (p, &u) in layer.iter().enumerate() {
                pos_in_layer[u] = p;
            }
        }
    }

    // 4. Node sizes & unscaled coordinate assignment
    let horizontal = matches!(graph.dir, FlowDir::LeftRight | FlowDir::RightLeft);
    let reversed = matches!(graph.dir, FlowDir::BottomTop | FlowDir::RightLeft);

    let node_sizes: Vec<(f32, f32)> = graph
        .nodes
        .iter()
        .map(|nd| {
            let text_w = (nd.label.chars().count() as f32 * 6.8 + 24.0).max(NODE_MIN_W);
            match nd.shape {
                ShapeKind::Circle => {
                    let d = text_w.clamp(CIRCLE_D, 88.0);
                    (d, d)
                }
                ShapeKind::Diamond => (text_w + 22.0, DIAMOND_H),
                _ => (text_w, NODE_H),
            }
        })
        .collect();

    let mut raw_rects = vec![(0.0f32, 0.0f32, 0.0f32, 0.0f32); n];
    let layer_order: Vec<usize> = if reversed {
        (0..layers.len()).rev().collect()
    } else {
        (0..layers.len()).collect()
    };

    if horizontal {
        let layer_widths: Vec<f32> = layers
            .iter()
            .map(|l| {
                l.iter()
                    .map(|&u| node_sizes[u].0)
                    .fold(NODE_MIN_W, f32::max)
            })
            .collect();
        let max_col_h = layers
            .iter()
            .map(|l| {
                let sum: f32 = l.iter().map(|&u| node_sizes[u].1).sum();
                sum + V_GAP * (l.len().saturating_sub(1) as f32)
            })
            .fold(0.0f32, f32::max);

        let mut x = 0.0f32;
        for &li in &layer_order {
            let l = &layers[li];
            let lw = layer_widths[li];
            let col_h: f32 = l.iter().map(|&u| node_sizes[u].1).sum::<f32>()
                + V_GAP * (l.len().saturating_sub(1) as f32);
            let mut y = (max_col_h - col_h) * 0.5;
            for &u in l {
                let (w, h) = node_sizes[u];
                raw_rects[u] = (x + (lw - w) * 0.5, y, w, h);
                y += h + V_GAP;
            }
            x += lw + H_GAP;
        }
    } else {
        let layer_heights: Vec<f32> = layers
            .iter()
            .map(|l| l.iter().map(|&u| node_sizes[u].1).fold(NODE_H, f32::max))
            .collect();
        let max_row_w = layers
            .iter()
            .map(|l| {
                let sum: f32 = l.iter().map(|&u| node_sizes[u].0).sum();
                sum + H_GAP * (l.len().saturating_sub(1) as f32)
            })
            .fold(0.0f32, f32::max);

        let mut y = 0.0f32;
        for &li in &layer_order {
            let l = &layers[li];
            let lh = layer_heights[li];
            let row_w: f32 = l.iter().map(|&u| node_sizes[u].0).sum::<f32>()
                + H_GAP * (l.len().saturating_sub(1) as f32);
            let mut x = (max_row_w - row_w) * 0.5;
            for &u in l {
                let (w, h) = node_sizes[u];
                raw_rects[u] = (x, y + (lh - h) * 0.5, w, h);
                x += w + H_GAP;
            }
            y += lh + V_GAP;
        }
    }

    // 5. Compute subgraph bounding boxes around member nodes
    let mut sg_rects: Vec<Option<(f32, f32, f32, f32)>> = vec![None; graph.subgraphs.len()];
    for (idx, nd) in graph.nodes.iter().enumerate() {
        if let Some(sg) = nd.subgraph {
            let (nx, ny, nw, nh) = raw_rects[idx];
            let x0 = nx - SUBGRAPH_PAD;
            let y0 = ny - SUBGRAPH_PAD - SUBGRAPH_HEADER;
            let x1 = nx + nw + SUBGRAPH_PAD;
            let y1 = ny + nh + SUBGRAPH_PAD;
            sg_rects[sg] = Some(match sg_rects[sg] {
                None => (x0, y0, x1, y1),
                Some((ax0, ay0, ax1, ay1)) => (ax0.min(x0), ay0.min(y0), ax1.max(x1), ay1.max(y1)),
            });
        }
    }

    // 6. Scale and center all coordinates inside `(target_w, target_h)`
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(x, y, w, h) in &raw_rects {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x + w);
        max_y = max_y.max(y + h);
    }
    for (x0, y0, x1, y1) in sg_rects.iter().flatten() {
        min_x = min_x.min(*x0);
        min_y = min_y.min(*y0);
        max_x = max_x.max(*x1);
        max_y = max_y.max(*y1);
    }

    let raw_w = (max_x - min_x).max(1.0);
    let raw_h = (max_y - min_y).max(1.0);
    let avail_w = (target_w - 2.0 * OUTER_MARGIN).max(20.0);
    let avail_h = (target_h - 2.0 * OUTER_MARGIN).max(20.0);
    let scale = (avail_w / raw_w).min(avail_h / raw_h).min(1.15);
    let ox = (target_w - raw_w * scale) * 0.5 - min_x * scale;
    let oy = (target_h - raw_h * scale) * 0.5 - min_y * scale;
    let map_rect = |x: f32, y: f32, w: f32, h: f32| -> (f32, f32, f32, f32) {
        (ox + x * scale, oy + y * scale, w * scale, h * scale)
    };

    let primary = theme
        .resolve_color("primary")
        .unwrap_or(Color::DEFAULT_PRIMARY);
    let surface = theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(244, 244, 244));
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    let font_size = (11.0 * scale).clamp(8.5, 13.0);

    let mut elements = Vec::new();

    // Emit subgraphs behind nodes
    for (sg_idx, sg) in graph.subgraphs.iter().enumerate() {
        if let Some((x0, y0, x1, y1)) = sg_rects[sg_idx] {
            let (x, y, w, h) = map_rect(x0, y0, x1 - x0, y1 - y0);
            elements.push(DiagramElement {
                x,
                y,
                width: w,
                height: h,
                kind: DiagramElementKind::Shape {
                    shape: ShapeKind::Rounded,
                    label: Some(sg.title.clone()),
                    bold: true,
                },
                bg: Some(Color::rgba(surface.r, surface.g, surface.b, 0.85)),
                border: Some(border),
                border_width: 1.0,
                dashed: true,
                text_color: muted,
                font_size: (font_size - 1.0).max(8.0),
                connector_points: None,
            });
        }
    }

    // Emit nodes
    let mut scaled_rects = Vec::with_capacity(n);
    for (idx, nd) in graph.nodes.iter().enumerate() {
        let (rx, ry, rw, rh) = raw_rects[idx];
        let (x, y, w, h) = map_rect(rx, ry, rw, rh);
        scaled_rects.push((x, y, w, h));
        let default_bg = if nd.shape == ShapeKind::Diamond {
            theme.resolve_color("primary_light").unwrap_or(surface)
        } else {
            surface
        };
        elements.push(DiagramElement {
            x,
            y,
            width: w,
            height: h,
            kind: DiagramElementKind::Shape {
                shape: nd.shape,
                label: Some(nd.label.clone()),
                bold: false,
            },
            bg: Some(nd.style.fill.unwrap_or(default_bg)),
            border: Some(nd.style.stroke.unwrap_or(primary)),
            border_width: 1.25,
            dashed: false,
            text_color: nd.style.color.unwrap_or(text),
            font_size,
            connector_points: None,
        });
    }

    // Emit connectors between anchor points on node bounding boxes
    for e in &graph.edges {
        let a = scaled_rects[e.from];
        let b = scaled_rects[e.to];
        let ((x1, y1), (x2, y2)) = anchor_endpoints(a, b, horizontal);
        let routing = if (x1 - x2).abs() < 2.0 || (y1 - y2).abs() < 2.0 {
            ConnectorRouting::Straight
        } else {
            ConnectorRouting::Elbow
        };
        let min_x = x1.min(x2);
        let min_y = y1.min(y2);
        elements.push(DiagramElement {
            x: min_x,
            y: min_y,
            width: (x2 - x1).abs().max(1.0),
            height: (y2 - y1).abs().max(1.0),
            kind: DiagramElementKind::Connector {
                routing,
                arrow: e.arrow,
                label: e.label.clone(),
            },
            bg: None,
            border: Some(muted),
            border_width: if e.thick { 2.2 } else { 1.3 },
            dashed: e.dashed,
            text_color: text,
            font_size: (font_size - 1.5).max(8.0),
            connector_points: Some((x1, y1, x2, y2)),
        });
    }

    elements
}

fn anchor_endpoints(
    a: (f32, f32, f32, f32),
    b: (f32, f32, f32, f32),
    horizontal: bool,
) -> ((f32, f32), (f32, f32)) {
    let acx = a.0 + a.2 * 0.5;
    let acy = a.1 + a.3 * 0.5;
    let bcx = b.0 + b.2 * 0.5;
    let bcy = b.1 + b.3 * 0.5;

    if horizontal {
        if acx <= bcx {
            ((a.0 + a.2, acy), (b.0, bcy))
        } else {
            ((a.0, acy), (b.0 + b.2, bcy))
        }
    } else if acy <= bcy {
        ((acx, a.1 + a.3), (bcx, b.1))
    } else {
        ((acx, a.1), (bcx, b.1 + b.3))
    }
}

fn barycenter(preds: &[usize], pos: &[usize]) -> f32 {
    if preds.is_empty() {
        return f32::MAX;
    }
    let sum: usize = preds.iter().map(|&p| pos[p]).sum();
    sum as f32 / preds.len() as f32
}

fn find_back_edges(n: usize, edges: &[crate::flowchart::FlowEdge]) -> HashSet<usize> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, e) in edges.iter().enumerate() {
        adj[e.from].push((e.to, ei));
    }
    let mut state = vec![0u8; n]; // 0 = unvisited, 1 = visiting, 2 = done
    let mut back = HashSet::new();
    let mut stack_map: HashMap<usize, usize> = HashMap::new();
    let _ = &mut stack_map;

    fn dfs(u: usize, adj: &[Vec<(usize, usize)>], state: &mut [u8], back: &mut HashSet<usize>) {
        state[u] = 1;
        for &(v, ei) in &adj[u] {
            if state[v] == 1 {
                back.insert(ei);
            } else if state[v] == 0 {
                dfs(v, adj, state, back);
            }
        }
        state[u] = 2;
    }

    for i in 0..n {
        if state[i] == 0 {
            dfs(i, &adj, &mut state, &mut back);
        }
    }
    back
}
