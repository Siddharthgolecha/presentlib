//! Static `<component>` and `<template>` expansion without requiring QuickJS.
//!
//! Used when the `script` feature is disabled (such as `presentlib-wasm`) or when
//! script execution is disallowed by the active security profile.

use std::collections::{HashMap, HashSet};

use presentlib_ir::{RawElement, RawNode, security};

use crate::ParseError;

/// Expand static `<component name="...">` and `<template id="...">` definitions in `roots`.
pub(super) fn expand_static_components(roots: &[RawNode]) -> Result<Vec<RawNode>, ParseError> {
    let mut components = HashMap::new();
    collect_components(roots, &mut components);
    if components.is_empty() {
        return Ok(roots.to_vec());
    }
    let mut expander = StaticExpander {
        components: &components,
        depth: 0,
        nodes_emitted: 0,
        bytes_emitted: 0,
    };
    expander.expand_nodes(roots, None)
}

fn collect_components(nodes: &[RawNode], out: &mut HashMap<String, RawElement>) {
    for node in nodes {
        let RawNode::Element(el) = node else {
            continue;
        };
        if el.tag == "component" {
            if let Some(name) = el.attrs.get("name") {
                out.insert(name.to_ascii_lowercase(), el.clone());
            }
        } else if el.tag == "template" {
            if let Some(name) = el.attrs.get("id").or_else(|| el.attrs.get("name")) {
                out.insert(name.to_ascii_lowercase(), el.clone());
            }
        } else {
            collect_components(&el.children, out);
        }
    }
}

const MAX_STATIC_EXPANSION_DEPTH: usize = 128;

struct StaticExpander<'a> {
    components: &'a HashMap<String, RawElement>,
    depth: usize,
    nodes_emitted: u64,
    bytes_emitted: u64,
}

impl StaticExpander<'_> {
    fn charge_bytes(
        &mut self,
        bytes: usize,
        span: presentlib_ir::SourceSpan,
    ) -> Result<(), ParseError> {
        self.bytes_emitted = self.bytes_emitted.saturating_add(bytes as u64);
        if self.bytes_emitted > security::limits().input_bytes {
            return Err(ParseError::Html {
                line: span.line,
                col: span.col,
                message: "static component expansion exceeded the configured byte limit".into(),
            });
        }
        Ok(())
    }

    fn charge_node(&mut self, span: presentlib_ir::SourceSpan) -> Result<(), ParseError> {
        self.nodes_emitted += 1;
        if self.nodes_emitted > security::limits().html_nodes as u64 {
            return Err(ParseError::Html {
                line: span.line,
                col: span.col,
                message: "static component expansion exceeded the configured node limit".into(),
            });
        }
        Ok(())
    }

    fn charge_tree(
        &mut self,
        nodes: &[RawNode],
        depth: usize,
        span: presentlib_ir::SourceSpan,
    ) -> Result<(), ParseError> {
        let max_depth = security::limits()
            .template_depth
            .min(MAX_STATIC_EXPANSION_DEPTH);
        for node in nodes {
            self.charge_node(span)?;
            match node {
                RawNode::Text(t) => self.charge_bytes(t.len(), span)?,
                RawNode::Element(el) => {
                    if depth > max_depth {
                        return Err(ParseError::Html {
                            line: el.span.line,
                            col: el.span.col,
                            message: "static component expansion exceeded maximum nesting depth"
                                .into(),
                        });
                    }
                    let attr_bytes: usize = el.attrs.iter().map(|(k, v)| k.len() + v.len()).sum();
                    self.charge_bytes(el.tag.len() + attr_bytes, el.span)?;
                    self.charge_tree(&el.children, depth + 1, el.span)?;
                }
            }
        }
        Ok(())
    }

    fn expand_nodes(
        &mut self,
        nodes: &[RawNode],
        slot_children: Option<&[RawNode]>,
    ) -> Result<Vec<RawNode>, ParseError> {
        self.depth += 1;
        let max_depth = security::limits()
            .template_depth
            .min(MAX_STATIC_EXPANSION_DEPTH);
        if self.depth > max_depth {
            self.depth -= 1;
            return Err(ParseError::Html {
                line: 1,
                col: 1,
                message: "static component expansion exceeded maximum nesting depth".into(),
            });
        }
        let mut out = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                RawNode::Text(t) => {
                    self.charge_node(presentlib_ir::SourceSpan::default())?;
                    self.charge_bytes(t.len(), presentlib_ir::SourceSpan::default())?;
                    out.push(RawNode::Text(t.clone()));
                }
                RawNode::Element(el) => self.expand_element(el, slot_children, &mut out)?,
            }
        }
        self.depth -= 1;
        Ok(out)
    }

    fn expand_element(
        &mut self,
        el: &RawElement,
        slot_children: Option<&[RawNode]>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ParseError> {
        self.charge_node(el.span)?;
        let attr_bytes: usize = el.attrs.iter().map(|(k, v)| k.len() + v.len()).sum();
        self.charge_bytes(el.tag.len() + attr_bytes, el.span)?;
        match el.tag.as_str() {
            "component" | "template" => return Ok(()),
            "slot" if slot_children.is_some() => {
                if let Some(slot) = slot_children {
                    let matched = select_slot_nodes(slot, el.attrs.get("name").map(String::as_str));
                    if matched.is_empty() && !el.children.is_empty() {
                        let fallback = self.expand_nodes(&el.children, None)?;
                        out.extend(fallback);
                    } else {
                        self.charge_tree(&matched, self.depth + 1, el.span)?;
                        out.extend(matched);
                    }
                }
                return Ok(());
            }
            "style" | "script" => {
                self.charge_tree(&el.children, self.depth + 1, el.span)?;
                out.push(RawNode::Element(el.clone()));
                return Ok(());
            }
            _ => {}
        }

        if let Some(comp_def) = self.components.get(&el.tag) {
            let expanded_slot = self.expand_nodes(&el.children, slot_children)?;
            let mut expanded = self.expand_nodes(&comp_def.children, Some(&expanded_slot))?;
            forward_component_attrs(&el.attrs, &mut expanded);
            out.extend(expanded);
            return Ok(());
        }

        let children = self.expand_nodes(&el.children, slot_children)?;
        out.push(RawNode::Element(RawElement {
            tag: el.tag.clone(),
            attrs: el.attrs.clone(),
            children,
            span: el.span,
            source_file: el.source_file.clone(),
        }));
        Ok(())
    }
}

fn select_slot_nodes(slot_children: &[RawNode], slot_name: Option<&str>) -> Vec<RawNode> {
    let mut out = Vec::new();
    for node in slot_children {
        match node {
            RawNode::Element(child) => {
                let target = child.attrs.get("slot").map(String::as_str);
                if target == slot_name {
                    let mut cloned = child.clone();
                    cloned.attrs.remove("slot");
                    out.push(RawNode::Element(cloned));
                }
            }
            RawNode::Text(_) if slot_name.is_none() => out.push(node.clone()),
            RawNode::Text(_) => {}
        }
    }
    out
}

fn is_forwarded_attr(key: &str) -> bool {
    matches!(
        key,
        "id" | "class" | "style" | "title" | "lang" | "dir" | "hidden" | "role"
    ) || key.starts_with("data-")
        || key.starts_with("aria-")
}

fn forward_component_attrs(caller_attrs: &HashMap<String, String>, expanded: &mut [RawNode]) {
    let mut element_indices = expanded
        .iter()
        .enumerate()
        .filter_map(|(i, n)| matches!(n, RawNode::Element(_)).then_some(i));
    let Some(root_idx) = element_indices.next() else {
        return;
    };
    if element_indices.next().is_some() {
        return;
    }
    let RawNode::Element(root) = &mut expanded[root_idx] else {
        return;
    };
    for (key, value) in caller_attrs {
        if !is_forwarded_attr(key) {
            continue;
        }
        match key.as_str() {
            "class" => {
                let existing = root.attrs.get("class").cloned().unwrap_or_default();
                let mut merged: Vec<&str> = Vec::new();
                let mut seen = HashSet::new();
                for cls in existing.split_whitespace().chain(value.split_whitespace()) {
                    if seen.insert(cls) {
                        merged.push(cls);
                    }
                }
                if !merged.is_empty() {
                    root.attrs.insert("class".to_string(), merged.join(" "));
                }
            }
            "style" => {
                let existing = root.attrs.get("style").cloned().unwrap_or_default();
                let merged = if existing.trim().is_empty() {
                    value.clone()
                } else {
                    format!("{}; {value}", existing.trim().trim_end_matches(';'))
                };
                root.attrs.insert("style".to_string(), merged);
            }
            _ => {
                root.attrs.insert(key.clone(), value.clone());
            }
        }
    }
}
