//! Shared component-slot and attribute-forwarding behavior for compiler stages.

use std::collections::{HashMap, HashSet};

use crate::{RawElement, RawNode};

#[doc(hidden)]
pub fn select_slot_nodes(slot_children: &[RawNode], slot_name: Option<&str>) -> Vec<RawNode> {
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
            RawNode::Text(_) | RawNode::LocatedText { .. } if slot_name.is_none() => {
                out.push(node.clone());
            }
            RawNode::Text(_) | RawNode::LocatedText { .. } => {}
        }
    }
    out
}

fn is_forwarded_attr(key: &str) -> bool {
    matches!(
        key,
        "id" | "class"
            | "style"
            | "title"
            | "lang"
            | "dir"
            | "hidden"
            | "role"
            | "x"
            | "y"
            | "width"
            | "height"
            | "morph-id"
            | "slot"
            | "allow-offslide"
    ) || key.starts_with("data-")
        || key.starts_with("aria-")
}

#[doc(hidden)]
pub fn forward_component_attrs(caller_attrs: &HashMap<String, String>, expanded: &mut [RawNode]) {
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

/// A multi-root template is a fragment. When the use site supplies root attributes,
/// give them a group to act on, including placement and the editable Morph identity.
#[doc(hidden)]
pub fn apply_template_attrs(
    caller: &RawElement,
    definition: &RawElement,
    attrs: &HashMap<String, String>,
    expanded: &mut Vec<RawNode>,
) {
    if definition.tag == "template"
        && attrs.keys().any(|name| is_forwarded_attr(name))
        && expanded
            .iter()
            .filter(|node| matches!(node, RawNode::Element(_)))
            .count()
            > 1
    {
        let children = std::mem::take(expanded);
        expanded.push(RawNode::Element(RawElement {
            tag: "group".into(),
            attrs: HashMap::new(),
            children,
            span: caller.span,
            source_file: caller.source_file.clone(),
        }));
    }
    forward_component_attrs(attrs, expanded);
}

#[cfg(test)]
mod tests {
    use super::{forward_component_attrs, select_slot_nodes};
    use crate::{RawElement, RawNode, SourceSpan};
    use std::collections::HashMap;

    fn element(attrs: &[(&str, &str)]) -> RawNode {
        RawNode::Element(RawElement {
            tag: "div".into(),
            attrs: attrs
                .iter()
                .map(|(key, value)| ((*key).into(), (*value).into()))
                .collect(),
            children: Vec::new(),
            span: SourceSpan::default(),
            source_file: None,
        })
    }

    #[test]
    fn selects_named_and_default_slots_without_retaining_slot_attribute() {
        let children = vec![
            RawNode::Text("text".into()),
            element(&[]),
            element(&[("slot", "title")]),
        ];
        let default = select_slot_nodes(&children, None);
        assert_eq!(default.len(), 2);
        assert!(matches!(&default[0], RawNode::Text(text) if text == "text"));
        let named = select_slot_nodes(&children, Some("title"));
        assert!(matches!(&named[..], [RawNode::Element(node)] if !node.attrs.contains_key("slot")));
        assert!(matches!(&children[2], RawNode::Element(node) if node.attrs.contains_key("slot")));
    }

    #[test]
    fn forwards_attributes_only_to_one_root_and_merges_class_and_style() {
        let caller = HashMap::from([
            ("class".into(), "shared caller".into()),
            ("style".into(), "color: red".into()),
            ("data-id".into(), "42".into()),
            ("aria-label".into(), "label".into()),
            ("private".into(), "ignored".into()),
        ]);
        let mut roots = vec![
            RawNode::Text(" ".into()),
            element(&[("class", "base shared"), ("style", "display: block;")]),
        ];
        forward_component_attrs(&caller, &mut roots);
        let RawNode::Element(root) = &roots[1] else {
            panic!("expected element")
        };
        assert_eq!(root.attrs["class"], "base shared caller");
        assert_eq!(root.attrs["style"], "display: block; color: red");
        assert_eq!(root.attrs["data-id"], "42");
        assert_eq!(root.attrs["aria-label"], "label");
        assert!(!root.attrs.contains_key("private"));

        let mut multiple = vec![element(&[]), element(&[])];
        forward_component_attrs(&caller, &mut multiple);
        assert!(
            multiple
                .iter()
                .all(|node| matches!(node, RawNode::Element(root) if root.attrs.is_empty()))
        );
    }
}
