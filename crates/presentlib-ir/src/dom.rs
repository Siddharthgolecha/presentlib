use std::collections::HashMap;
use std::path::PathBuf;

use crate::SourceSpan;
use serde::{Deserialize, Serialize};

/// Raw HTML DOM node operated on before lowering into typed `Deck`.
#[derive(Debug, Clone)]
pub enum RawNode {
    Element(RawElement),
    Text(String),
    /// Text with source provenance retained for source-aware project scans.
    LocatedText {
        text: String,
        line: usize,
        col: usize,
        file: Option<PathBuf>,
    },
}

#[derive(Debug, Clone)]
pub struct RawElement {
    pub tag: String,
    pub attrs: HashMap<String, String>,
    pub children: Vec<RawNode>,
    pub span: SourceSpan,
    pub source_file: Option<PathBuf>,
}

pub fn is_json_script_type(value: &str) -> bool {
    value
        .split(';')
        .next()
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
}

impl RawElement {
    pub fn is_json_data_block(&self) -> bool {
        self.tag == "script"
            && self
                .attrs
                .get("type")
                .is_some_and(|value| is_json_script_type(value))
    }
}

/// Postorder transport from the script worker, keeping JSON depth independent
/// of markup nesting. Each element consumes its immediately preceding children.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub enum ExpandedNode {
    Text(String),
    Element {
        tag: String,
        attrs: HashMap<String, String>,
        child_count: usize,
        span: SourceSpan,
        source_file: Option<PathBuf>,
    },
}

/// Prepare expanded markup for transfer between workers.
pub fn pack_expanded_markup(roots: Vec<RawNode>) -> Vec<ExpandedNode> {
    fn pack(node: RawNode, out: &mut Vec<ExpandedNode>) {
        match node {
            RawNode::Text(text) | RawNode::LocatedText { text, .. } => {
                out.push(ExpandedNode::Text(text));
            }
            RawNode::Element(element) => {
                let child_count = element.children.len();
                for child in element.children {
                    pack(child, out);
                }
                out.push(ExpandedNode::Element {
                    tag: element.tag,
                    attrs: element.attrs,
                    child_count,
                    span: element.span,
                    source_file: element.source_file,
                });
            }
        }
    }

    let mut out = Vec::new();
    for root in roots {
        pack(root, &mut out);
    }
    out
}

/// Validate and rebuild markup received from a separate worker.
pub fn unpack_expanded_markup(
    nodes: Vec<ExpandedNode>,
    limit_nodes: usize,
    limit_depth: usize,
) -> Result<Vec<RawNode>, &'static str> {
    if nodes.len() > limit_nodes {
        return Err("expanded deck has too many nodes");
    }
    let mut pending: Vec<(RawNode, usize)> = Vec::new();
    for node in nodes {
        let (raw, depth) = match node {
            ExpandedNode::Text(text) => (RawNode::Text(text), 0),
            ExpandedNode::Element {
                tag,
                attrs,
                child_count,
                span,
                source_file,
            } => {
                let start = pending
                    .len()
                    .checked_sub(child_count)
                    .ok_or("expanded markup contains an invalid child count")?;
                let children = pending.drain(start..);
                let mut depth = 1;
                let children = children
                    .map(|(child, child_depth)| {
                        depth = depth.max(child_depth + 1);
                        child
                    })
                    .collect();
                (
                    RawNode::Element(RawElement {
                        tag,
                        attrs,
                        children,
                        span,
                        source_file,
                    }),
                    depth,
                )
            }
        };
        if depth > limit_depth {
            return Err("expanded deck is too deep");
        }
        pending.push((raw, depth));
    }
    Ok(pending.into_iter().map(|(node, _)| node).collect())
}
