use std::collections::HashMap;

use presentlib_ir::{ArrowHead, Color, ShapeKind};

use crate::DiagramError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlowDir {
    TopDown,
    BottomTop,
    LeftRight,
    RightLeft,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct NodeStyleOverride {
    pub fill: Option<Color>,
    pub stroke: Option<Color>,
    pub color: Option<Color>,
}

#[derive(Debug, Clone)]
pub(crate) struct FlowNode {
    pub label: String,
    pub shape: ShapeKind,
    pub subgraph: Option<usize>,
    pub style: NodeStyleOverride,
}

#[derive(Debug, Clone)]
pub(crate) struct FlowEdge {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
    pub arrow: ArrowHead,
    pub dashed: bool,
    pub thick: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Subgraph {
    pub title: String,
}

pub(crate) struct FlowGraph {
    pub dir: FlowDir,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub subgraphs: Vec<Subgraph>,
}

struct GraphBuilder {
    nodes: Vec<FlowNode>,
    id_map: HashMap<String, usize>,
    class_defs: HashMap<String, NodeStyleOverride>,
    subgraphs: Vec<Subgraph>,
    subgraph_stack: Vec<usize>,
}

impl GraphBuilder {
    fn new() -> Self {
        Self {
            nodes: Vec::new(),
            id_map: HashMap::new(),
            class_defs: HashMap::new(),
            subgraphs: Vec::new(),
            subgraph_stack: Vec::new(),
        }
    }

    fn ensure_node(
        &mut self,
        id: &str,
        label: Option<String>,
        shape: Option<ShapeKind>,
        class_name: Option<&str>,
    ) -> usize {
        let cur_sg = self.subgraph_stack.last().copied();
        if let Some(&idx) = self.id_map.get(id) {
            if let Some(lbl) = label {
                self.nodes[idx].label = lbl;
            }
            if let Some(sh) = shape {
                self.nodes[idx].shape = sh;
            }
            if self.nodes[idx].subgraph.is_none() {
                self.nodes[idx].subgraph = cur_sg;
            }
            if let Some(cn) = class_name
                && let Some(ovr) = self.class_defs.get(cn)
            {
                apply_override(&mut self.nodes[idx].style, ovr);
            }
            return idx;
        }
        let idx = self.nodes.len();
        let mut style = NodeStyleOverride::default();
        if let Some(cn) = class_name
            && let Some(ovr) = self.class_defs.get(cn)
        {
            apply_override(&mut style, ovr);
        }
        self.nodes.push(FlowNode {
            label: label.unwrap_or_else(|| id.to_string()),
            shape: shape.unwrap_or(ShapeKind::Rounded),
            subgraph: cur_sg,
            style,
        });
        self.id_map.insert(id.to_string(), idx);
        idx
    }
}

fn apply_override(dst: &mut NodeStyleOverride, src: &NodeStyleOverride) {
    if src.fill.is_some() {
        dst.fill = src.fill;
    }
    if src.stroke.is_some() {
        dst.stroke = src.stroke;
    }
    if src.color.is_some() {
        dst.color = src.color;
    }
}

pub(crate) fn parse_flowchart(lines: &[&str]) -> Result<FlowGraph, DiagramError> {
    let header_tokens: Vec<&str> = lines[0].split_whitespace().collect();
    let dir = match header_tokens
        .get(1)
        .map(|s| s.to_ascii_uppercase())
        .as_deref()
    {
        Some("LR") => FlowDir::LeftRight,
        Some("RL") => FlowDir::RightLeft,
        Some("BT") => FlowDir::BottomTop,
        _ => FlowDir::TopDown,
    };

    let mut b = GraphBuilder::new();
    let mut edges = Vec::new();
    let mut pending_node_styles: Vec<(String, NodeStyleOverride)> = Vec::new();
    let mut pending_classes: Vec<(String, String)> = Vec::new();

    for &raw_line in &lines[1..] {
        let line = raw_line.trim().trim_end_matches(';');
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("subgraph ") {
            let rest = line[9..].trim();
            let title = if let Some((_, bracket)) = rest.split_once('[') {
                bracket.trim_end_matches(']').trim().to_string()
            } else {
                rest.to_string()
            };
            let sg_idx = b.subgraphs.len();
            b.subgraphs.push(Subgraph { title });
            b.subgraph_stack.push(sg_idx);
            continue;
        }
        if lower == "end" {
            b.subgraph_stack.pop();
            continue;
        }
        if lower.starts_with("direction ") {
            continue;
        }
        if lower.starts_with("style ") {
            let rest = line[6..].trim();
            if let Some((id, style_str)) = rest.split_once(char::is_whitespace) {
                pending_node_styles.push((id.trim().to_string(), parse_style_kvs(style_str)));
            }
            continue;
        }
        if lower.starts_with("classdef ") {
            let rest = line[9..].trim();
            if let Some((cname, style_str)) = rest.split_once(char::is_whitespace) {
                b.class_defs
                    .insert(cname.trim().to_string(), parse_style_kvs(style_str));
            }
            continue;
        }
        if lower.starts_with("class ") {
            let rest = line[6..].trim();
            if let Some((ids_str, cname)) = rest.split_once(char::is_whitespace) {
                for id in ids_str.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    pending_classes.push((id.to_string(), cname.trim().to_string()));
                }
            }
            continue;
        }

        // Split chained edges on the line: `A[x] -->|ok| B --> C`
        let parsed = parse_edge_chain(line, &mut b);
        edges.extend(parsed);
    }

    for (id, cname) in pending_classes {
        if let (Some(&idx), Some(ovr)) = (b.id_map.get(&id), b.class_defs.get(&cname)) {
            apply_override(&mut b.nodes[idx].style, ovr);
        }
    }
    for (id, ovr) in pending_node_styles {
        if let Some(&idx) = b.id_map.get(&id) {
            apply_override(&mut b.nodes[idx].style, &ovr);
        }
    }

    Ok(FlowGraph {
        dir,
        nodes: b.nodes,
        edges,
        subgraphs: b.subgraphs,
    })
}

fn parse_style_kvs(s: &str) -> NodeStyleOverride {
    let mut ovr = NodeStyleOverride::default();
    for part in s.split(',') {
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "fill" => ovr.fill = Color::from_hex(val),
            "stroke" => ovr.stroke = Color::from_hex(val),
            "color" => ovr.color = Color::from_hex(val),
            _ => {}
        }
    }
    ovr
}

struct EdgeOp {
    arrow: ArrowHead,
    dashed: bool,
    thick: bool,
    label: Option<String>,
    end_pos: usize,
}

fn find_next_edge_op(s: &str, from: usize) -> Option<(usize, EdgeOp)> {
    let bytes = s.as_bytes();
    let mut i = from;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut quote: Option<u8> = None;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' => paren += 1,
            b')' => paren = (paren - 1).max(0),
            b'[' => bracket += 1,
            b']' => bracket = (bracket - 1).max(0),
            b'{' => brace += 1,
            b'}' => brace = (brace - 1).max(0),
            b'<' | b'-' | b'=' | b'.' if paren == 0 && bracket == 0 && brace == 0 => {
                if let Some(op) = try_match_edge(&s[i..]) {
                    return Some((
                        i,
                        EdgeOp {
                            end_pos: i + op.end_pos,
                            ..op
                        },
                    ));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn try_match_edge(sub: &str) -> Option<EdgeOp> {
    // Pattern 1: `-- label -->` / `-. label .->` / `== label ==>`
    if let Some(rest) = sub.strip_prefix("-- ")
        && let Some(end) = rest.find("-->")
        && end < 80
    {
        return Some(EdgeOp {
            arrow: ArrowHead::End,
            dashed: false,
            thick: false,
            label: Some(rest[..end].trim().to_string()),
            end_pos: 3 + end + 3,
        });
    }
    if let Some(rest) = sub.strip_prefix("-. ")
        && let Some(end) = rest.find(".->")
        && end < 80
    {
        return Some(EdgeOp {
            arrow: ArrowHead::End,
            dashed: true,
            thick: false,
            label: Some(rest[..end].trim().to_string()),
            end_pos: 3 + end + 3,
        });
    }
    if let Some(rest) = sub.strip_prefix("== ")
        && let Some(end) = rest.find("==>")
        && end < 80
    {
        return Some(EdgeOp {
            arrow: ArrowHead::End,
            dashed: false,
            thick: true,
            label: Some(rest[..end].trim().to_string()),
            end_pos: 3 + end + 3,
        });
    }

    let prefixes: &[(&str, ArrowHead, bool, bool)] = &[
        ("<-->", ArrowHead::Both, false, false),
        ("-.->", ArrowHead::End, true, false),
        ("-.-", ArrowHead::None, true, false),
        ("==>", ArrowHead::End, false, true),
        ("===", ArrowHead::None, false, true),
        ("-->", ArrowHead::End, false, false),
        ("---", ArrowHead::None, false, false),
    ];
    for &(pat, arrow, dashed, thick) in prefixes {
        if let Some(after) = sub.strip_prefix(pat) {
            let mut end_pos = pat.len();
            let trimmed_after = after.trim_start();
            let ws_len = after.len() - trimmed_after.len();
            let mut label = None;
            if let Some(pipe_rest) = trimmed_after.strip_prefix('|')
                && let Some(close) = pipe_rest.find('|')
            {
                let lbl = pipe_rest[..close].trim().to_string();
                if !lbl.is_empty() {
                    label = Some(lbl);
                }
                end_pos += ws_len + 1 + close + 1;
            }
            return Some(EdgeOp {
                arrow,
                dashed,
                thick,
                label,
                end_pos,
            });
        }
    }
    None
}

fn parse_edge_chain(line: &str, b: &mut GraphBuilder) -> Vec<FlowEdge> {
    let mut edges = Vec::new();
    let mut cursor = 0usize;
    let mut prev_nodes: Vec<usize> = Vec::new();

    while let Some((op_start, op)) = find_next_edge_op(line, cursor) {
        let lhs = line[cursor..op_start].trim();
        let lhs_nodes = parse_node_group(lhs, b);
        if !prev_nodes.is_empty() && !lhs_nodes.is_empty() {
            // Unreachable unless chained right after an operator
        }
        let sources = if lhs_nodes.is_empty() {
            prev_nodes.clone()
        } else {
            lhs_nodes
        };

        // Find the next edge operator after `op.end_pos` to isolate the RHS node group
        let rhs_end = find_next_edge_op(line, op.end_pos)
            .map(|(p, _)| p)
            .unwrap_or(line.len());
        let rhs = line[op.end_pos..rhs_end].trim();
        let rhs_nodes = parse_node_group(rhs, b);

        for &u in &sources {
            for &v in &rhs_nodes {
                edges.push(FlowEdge {
                    from: u,
                    to: v,
                    label: op.label.clone(),
                    arrow: op.arrow,
                    dashed: op.dashed,
                    thick: op.thick,
                });
            }
        }
        prev_nodes = rhs_nodes;
        cursor = rhs_end;
    }

    if cursor == 0 {
        let _ = parse_node_group(line, b);
    }
    edges
}

fn parse_node_group(group: &str, b: &mut GraphBuilder) -> Vec<usize> {
    let mut out = Vec::new();
    for part in split_top_level_amp(group) {
        if let Some(idx) = parse_single_node(part.trim(), b) {
            out.push(idx);
        }
    }
    out
}

fn split_top_level_amp(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    for (idx, ch) in s.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            '&' if depth == 0 => {
                out.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn parse_single_node(tok: &str, b: &mut GraphBuilder) -> Option<usize> {
    if tok.is_empty() {
        return None;
    }
    let (core, class_name) = match tok.split_once(":::") {
        Some((c, cls)) => (c.trim(), Some(cls.trim())),
        None => (tok, None),
    };
    let shape_start = core.find(['[', '(', '{']);
    let (id, label, shape) = match shape_start {
        None => (core.trim(), None, None),
        Some(pos) => {
            let id = core[..pos].trim();
            let rest = core[pos..].trim();
            let (lbl, sh) = parse_node_shape_label(rest);
            (id, Some(lbl), Some(sh))
        }
    };
    if id.is_empty() {
        return None;
    }
    Some(b.ensure_node(id, label, shape, class_name))
}

fn parse_node_shape_label(rest: &str) -> (String, ShapeKind) {
    let patterns: &[(&str, &str, ShapeKind)] = &[
        ("([", "])", ShapeKind::Rounded),
        ("[(", ")]", ShapeKind::Rounded),
        ("((", "))", ShapeKind::Circle),
        ("[[", "]]", ShapeKind::Rect),
        ("{{", "}}", ShapeKind::Diamond),
        ("[", "]", ShapeKind::Rect),
        ("(", ")", ShapeKind::Rounded),
        ("{", "}", ShapeKind::Diamond),
    ];
    for &(open, close, kind) in patterns {
        if let Some(inner) = rest.strip_prefix(open).and_then(|s| s.strip_suffix(close)) {
            let clean = inner
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string();
            return (clean, kind);
        }
    }
    (rest.trim_matches('"').to_string(), ShapeKind::Rect)
}
