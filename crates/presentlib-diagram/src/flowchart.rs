use std::collections::HashMap;

use presentlib_ir::{ArrowHead, ShapeKind};

use crate::{DiagramError, strip_prefix_ignore_case};

const MAX_FLOWCHART_NODES: usize = 512;
const MAX_FLOWCHART_EDGES: usize = 2_048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlowDir {
    TopDown,
    BottomTop,
    LeftRight,
    RightLeft,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct NodeStyleOverride {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub color: Option<String>,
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
    pub parent: Option<usize>,
}

pub(crate) struct FlowGraph {
    pub dir: FlowDir,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub subgraphs: Vec<Subgraph>,
}

struct NodeSpec<'a> {
    id: &'a str,
    label: Option<String>,
    shape: Option<ShapeKind>,
    class_name: Option<&'a str>,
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

    fn ensure_node(&mut self, spec: NodeSpec<'_>) -> Result<usize, DiagramError> {
        let cur_sg = self.subgraph_stack.last().copied();
        let class_ovr = self.class_override(spec.class_name);
        if let Some(&idx) = self.id_map.get(spec.id) {
            let node = &mut self.nodes[idx];
            if let Some(lbl) = spec.label {
                node.label = lbl;
            }
            if let Some(sh) = spec.shape {
                node.shape = sh;
            }
            if node.subgraph.is_none() {
                node.subgraph = cur_sg;
            }
            if let Some(ovr) = &class_ovr {
                apply_override(&mut node.style, ovr);
            }
            return Ok(idx);
        }
        if self.nodes.len() >= MAX_FLOWCHART_NODES {
            return Err(DiagramError::LimitExceeded("node"));
        }
        let idx = self.nodes.len();
        let mut style = NodeStyleOverride::default();
        if let Some(ovr) = &class_ovr {
            apply_override(&mut style, ovr);
        }
        self.nodes.push(FlowNode {
            label: spec.label.unwrap_or_else(|| spec.id.to_string()),
            shape: spec.shape.unwrap_or(ShapeKind::Rounded),
            subgraph: cur_sg,
            style,
        });
        self.id_map.insert(spec.id.to_string(), idx);
        Ok(idx)
    }

    /// Style override registered for `class_name` via `classDef`, if any.
    fn class_override(&self, class_name: Option<&str>) -> Option<NodeStyleOverride> {
        class_name.and_then(|cn| self.class_defs.get(cn)).cloned()
    }
}

fn apply_override(dst: &mut NodeStyleOverride, src: &NodeStyleOverride) {
    if src.fill.is_some() {
        dst.fill.clone_from(&src.fill);
    }
    if src.stroke.is_some() {
        dst.stroke.clone_from(&src.stroke);
    }
    if src.color.is_some() {
        dst.color.clone_from(&src.color);
    }
}

fn parse_flow_dir(header: &str) -> FlowDir {
    match header
        .split_whitespace()
        .nth(1)
        .map(|s| s.to_ascii_uppercase())
        .as_deref()
    {
        Some("LR") => FlowDir::LeftRight,
        Some("RL") => FlowDir::RightLeft,
        Some("BT") => FlowDir::BottomTop,
        _ => FlowDir::TopDown,
    }
}

/// Title of a `subgraph` line body: the bracketed label if present, else the raw text.
fn parse_subgraph_title(rest: &str) -> String {
    match rest.split_once('[') {
        Some((_, bracket)) => bracket.trim_end_matches(']').trim().to_string(),
        None => rest.to_string(),
    }
}

/// Mutable state accumulated while walking the lines of a flowchart.
struct FlowParser {
    b: GraphBuilder,
    edges: Vec<FlowEdge>,
    pending_node_styles: Vec<(String, NodeStyleOverride)>,
    pending_classes: Vec<(String, String)>,
}

impl FlowParser {
    fn new() -> Self {
        Self {
            b: GraphBuilder::new(),
            edges: Vec::new(),
            pending_node_styles: Vec::new(),
            pending_classes: Vec::new(),
        }
    }

    fn parse_line(
        &mut self,
        line: &str,
        warn: &mut impl FnMut(String),
    ) -> Result<(), DiagramError> {
        if let Some(rest) = strip_prefix_ignore_case(line, "subgraph ") {
            self.open_subgraph(rest.trim());
        } else if line.eq_ignore_ascii_case("end") {
            self.b.subgraph_stack.pop();
        } else if strip_prefix_ignore_case(line, "direction ").is_some() {
            // Per-subgraph direction is not supported; ignore.
        } else if let Some(rest) = strip_prefix_ignore_case(line, "style ") {
            self.add_node_style(rest);
        } else if let Some(rest) = strip_prefix_ignore_case(line, "classdef ") {
            self.add_class_def(rest);
        } else if let Some(rest) = strip_prefix_ignore_case(line, "class ") {
            self.add_class_assignment(rest);
        } else {
            // Split chained edges on the line: `A[x] -->|ok| B --> C`
            parse_edge_chain(line, &mut self.b, &mut self.edges, warn)?;
        }
        Ok(())
    }

    fn open_subgraph(&mut self, rest: &str) {
        let sg_idx = self.b.subgraphs.len();
        self.b.subgraphs.push(Subgraph {
            title: parse_subgraph_title(rest),
            parent: self.b.subgraph_stack.last().copied(),
        });
        self.b.subgraph_stack.push(sg_idx);
    }

    fn add_node_style(&mut self, rest: &str) {
        if let Some((id, style_str)) = rest.trim().split_once(char::is_whitespace) {
            self.pending_node_styles
                .push((id.trim().to_string(), parse_style_kvs(style_str)));
        }
    }

    fn add_class_def(&mut self, rest: &str) {
        if let Some((cname, style_str)) = rest.trim().split_once(char::is_whitespace) {
            self.b
                .class_defs
                .insert(cname.trim().to_string(), parse_style_kvs(style_str));
        }
    }

    fn add_class_assignment(&mut self, rest: &str) {
        if let Some((ids_str, cname)) = rest.trim().split_once(char::is_whitespace) {
            for id in ids_str.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                self.pending_classes
                    .push((id.to_string(), cname.trim().to_string()));
            }
        }
    }

    /// Apply deferred `class` assignments, then deferred `style` overrides, and build the graph.
    fn finish(self, dir: FlowDir) -> FlowGraph {
        let Self {
            mut b,
            edges,
            pending_node_styles,
            pending_classes,
        } = self;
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
        FlowGraph {
            dir,
            nodes: b.nodes,
            edges,
            subgraphs: b.subgraphs,
        }
    }
}

pub(crate) fn parse_flowchart(
    lines: &[&str],
    warn: &mut impl FnMut(String),
) -> Result<FlowGraph, DiagramError> {
    if let Some(direction) = lines[0].split_whitespace().nth(1)
        && !matches!(
            direction
                .trim_end_matches(';')
                .to_ascii_uppercase()
                .as_str(),
            "TD" | "TB" | "BT" | "LR" | "RL"
        )
    {
        warn(format!(
            "unsupported Mermaid flowchart direction {direction:?}"
        ));
    }
    let dir = parse_flow_dir(lines[0]);
    let mut parser = FlowParser::new();
    for &raw_line in &lines[1..] {
        let line = raw_line.trim().trim_end_matches(';');
        if !line.is_empty() {
            parser.parse_line(line, warn)?;
        }
    }
    Ok(parser.finish(dir))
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
            "fill" => ovr.fill = Some(val.to_owned()),
            "stroke" => ovr.stroke = Some(val.to_owned()),
            "color" => ovr.color = Some(val.to_owned()),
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

/// Longest inline label (bytes) accepted in `-- label -->` style edges.
const MAX_INLINE_EDGE_LABEL_LEN: usize = 80;

/// Edges that carry their label between an opening and a closing token:
/// `-- label -->`, `-. label .->` and `== label ==>`.
const INLINE_LABEL_EDGES: [(&str, &str, bool, bool); 3] = [
    ("-- ", "-->", false, false),
    ("-. ", ".->", true, false),
    ("== ", "==>", false, true),
];

fn try_match_edge(sub: &str) -> Option<EdgeOp> {
    for (open, close, dashed, thick) in INLINE_LABEL_EDGES {
        if let Some(rest) = sub.strip_prefix(open)
            && let Some(end) = rest.find(close)
            && end < MAX_INLINE_EDGE_LABEL_LEN
        {
            return Some(EdgeOp {
                arrow: ArrowHead::End,
                dashed,
                thick,
                label: Some(rest[..end].trim().to_string()),
                end_pos: open.len() + end + close.len(),
            });
        }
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

fn parse_edge_chain(
    line: &str,
    b: &mut GraphBuilder,
    edges: &mut Vec<FlowEdge>,
    warn: &mut impl FnMut(String),
) -> Result<(), DiagramError> {
    let mut cursor = 0usize;
    let mut prev_nodes: Vec<usize> = Vec::new();

    while let Some((op_start, op)) = find_next_edge_op(line, cursor) {
        let lhs = line[cursor..op_start].trim();
        let lhs_nodes = parse_node_group(lhs, b)?;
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
        let rhs_nodes = parse_node_group(rhs, b)?;
        if sources.is_empty() || rhs_nodes.is_empty() {
            warn(format!(
                "Mermaid flowchart edge is missing an endpoint: {line:?}"
            ));
        }

        for &u in &sources {
            for &v in &rhs_nodes {
                if edges.len() >= MAX_FLOWCHART_EDGES {
                    return Err(DiagramError::LimitExceeded("edge"));
                }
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
        let _ = parse_node_group(line, b)?;
    }
    Ok(())
}

fn parse_node_group(group: &str, b: &mut GraphBuilder) -> Result<Vec<usize>, DiagramError> {
    let mut out = Vec::new();
    for part in split_top_level_amp(group) {
        if let Some(idx) = parse_single_node(part.trim(), b)? {
            out.push(idx);
        }
    }
    Ok(out)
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

fn parse_single_node(tok: &str, b: &mut GraphBuilder) -> Result<Option<usize>, DiagramError> {
    if tok.is_empty() {
        return Ok(None);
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
        return Ok(None);
    }
    b.ensure_node(NodeSpec {
        id,
        label,
        shape,
        class_name,
    })
    .map(Some)
}

fn parse_node_shape_label(rest: &str) -> (String, ShapeKind) {
    let patterns: &[(&str, &str, ShapeKind)] = &[
        ("([", "])", ShapeKind::Stadium),
        ("[(", ")]", ShapeKind::Cylinder),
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
