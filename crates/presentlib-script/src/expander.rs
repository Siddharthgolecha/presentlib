//! Recursive template expansion: `p-for`, `p-if`, `<component>`/`<slot>` and `{{ expr }}`.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;

use presentlib_ir::{RawElement, RawNode};
use serde_json::{Map, Value};

use crate::ScriptError;
use crate::runtime::{eval_bool, eval_json, is_valid_js_ident};

/// Upper bound for numeric `p-for` ranges (`p-for="i in 1000"`).
const MAX_EXPANSION_DEPTH: usize = 128;

/// Shared state for the recursive template expansion.
pub(crate) struct Expander<'a, 'js> {
    pub(crate) ctx: &'a rquickjs::Ctx<'js>,
    pub(crate) timed_out: &'a AtomicBool,
    pub(crate) components: &'a HashMap<String, RawElement>,
    pub(crate) depth: Cell<usize>,
    pub(crate) remaining: Cell<usize>,
    pub(crate) remaining_bytes: Cell<u64>,
}

/// Execution frame carrying current scope and slot children for template expansion.
#[derive(Clone, Copy)]
struct ExpansionFrame<'a> {
    scope: &'a HashMap<String, Value>,
    slot_children: Option<&'a [RawNode]>,
}

impl Expander<'_, '_> {
    pub(crate) fn expand_nodes(
        &self,
        nodes: &[RawNode],
        scope: &HashMap<String, Value>,
        slot_children: Option<&[RawNode]>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        if self.depth.get()
            >= presentlib_ir::security::limits()
                .template_depth
                .min(MAX_EXPANSION_DEPTH)
        {
            return Err(ScriptError::ExpansionLimit("nesting depth"));
        }
        let frame = ExpansionFrame {
            scope,
            slot_children,
        };
        self.depth.set(self.depth.get() + 1);
        let result = self.expand_nodes_inner(nodes, frame);
        self.depth.set(self.depth.get() - 1);
        result
    }

    fn charge(&self, count: usize) -> Result<(), ScriptError> {
        let remaining = self
            .remaining
            .get()
            .checked_sub(count)
            .ok_or(ScriptError::ExpansionLimit("node budget"))?;
        self.remaining.set(remaining);
        Ok(())
    }

    fn charge_bytes(&self, bytes: usize) -> Result<(), ScriptError> {
        let remaining = self
            .remaining_bytes
            .get()
            .checked_sub(bytes as u64)
            .ok_or(ScriptError::ExpansionLimit("byte budget"))?;
        self.remaining_bytes.set(remaining);
        Ok(())
    }

    fn charge_tree(&self, nodes: &[RawNode], depth: usize) -> Result<(), ScriptError> {
        let max_depth = presentlib_ir::security::limits()
            .template_depth
            .min(MAX_EXPANSION_DEPTH);
        for node in nodes {
            self.charge(1)?;
            match node {
                RawNode::Text(t) => self.charge_bytes(t.len())?,
                RawNode::Element(el) => {
                    if depth >= max_depth {
                        return Err(ScriptError::ExpansionLimit("nesting depth"));
                    }
                    let attr_bytes: usize = el.attrs.iter().map(|(k, v)| k.len() + v.len()).sum();
                    self.charge_bytes(el.tag.len() + attr_bytes)?;
                    self.charge_tree(&el.children, depth + 1)?;
                }
            }
        }
        Ok(())
    }

    fn expand_nodes_inner(
        &self,
        nodes: &[RawNode],
        frame: ExpansionFrame<'_>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut out = Vec::new();
        for node in nodes {
            self.charge(1)?;
            match node {
                RawNode::Text(t) => {
                    let expanded = self.interpolate(t, frame.scope)?;
                    out.push(RawNode::Text(expanded));
                }
                RawNode::Element(el) => {
                    self.expand_element(el, frame, &mut out)
                        .map_err(|error| error.at_element(el))?;
                }
            }
        }
        Ok(out)
    }

    fn interpolate(
        &self,
        text: &str,
        scope: &HashMap<String, Value>,
    ) -> Result<String, ScriptError> {
        let ctx = InterpolationContext {
            ctx: self.ctx,
            timed_out: self.timed_out,
            scope,
            remaining_bytes: &self.remaining_bytes,
        };
        interpolate_str(text, &ctx)
    }

    fn expand_element(
        &self,
        el: &RawElement,
        frame: ExpansionFrame<'_>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        match el.tag.as_str() {
            "script" | "component" | "template" => return Ok(()),
            // Outside a component body `<slot />` is the layout slot, so it falls through and stays.
            "slot" if frame.slot_children.is_some() => {
                if let Some(slot) = frame.slot_children {
                    let matched = select_slot_nodes(slot, el.attrs.get("name").map(String::as_str));
                    if matched.is_empty() && !el.children.is_empty() {
                        let fallback = self.expand_nodes(&el.children, frame.scope, None)?;
                        out.extend(fallback);
                    } else {
                        self.charge_tree(&matched, self.depth.get())?;
                        out.extend(matched);
                    }
                }
                return Ok(());
            }
            // Preserve <style> verbatim (don't try to interpolate CSS).
            "style" => {
                let attr_bytes: usize = el.attrs.iter().map(|(k, v)| k.len() + v.len()).sum();
                self.charge_bytes(el.tag.len() + attr_bytes)?;
                self.charge_tree(&el.children, self.depth.get())?;
                out.push(RawNode::Element(el.clone()));
                return Ok(());
            }
            _ => {}
        }

        if let Some(for_expr) = el.attrs.get("p-for") {
            return self.expand_for(el, for_expr, frame, out);
        }
        if let Some(if_expr) = el.attrs.get("p-if")
            && !eval_bool(if_expr, self.ctx, self.timed_out, frame.scope)?
        {
            return Ok(());
        }

        let attrs = self.interpolate_attrs(el, frame.scope)?;
        if let Some(comp_def) = self.components.get(&el.tag) {
            out.extend(self.expand_component(comp_def, el, &attrs, frame)?);
            return Ok(());
        }

        let mut chart_children;
        let children = if el.tag == "chart" {
            chart_children = el.children.clone();
            for child in &mut chart_children {
                if let RawNode::Element(element) = child
                    && element.tag == "callout"
                {
                    element.tag = "chart-callout".into();
                }
            }
            &chart_children
        } else {
            &el.children
        };
        let children = self.expand_nodes(children, frame.scope, frame.slot_children)?;
        out.push(RawNode::Element(RawElement {
            tag: el.tag.clone(),
            attrs,
            children,
            span: el.span,
            source_file: el.source_file.clone(),
        }));
        Ok(())
    }

    /// `p-for="item in items"` or `p-for="(item, idx) in items"`.
    fn expand_for(
        &self,
        el: &RawElement,
        for_expr: &str,
        frame: ExpansionFrame<'_>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        let (item_var, idx_var, list_expr) = parse_p_for(for_expr)?;
        let limit = presentlib_ir::security::limits().template_iterations;
        let items: Vec<Value> = match eval_json(list_expr, self.ctx, self.timed_out, frame.scope)? {
            Value::Array(arr) => {
                if arr.len() as u64 > limit {
                    return Err(ScriptError::ExpansionLimit("p-for array length"));
                }
                arr
            }
            Value::Number(n) => {
                let count = n.as_u64().unwrap_or(0).min(limit);
                (0..count).map(|k| Value::Number(k.into())).collect()
            }
            _ => Vec::new(),
        };

        let mut template = el.clone();
        template.attrs.remove("p-for");
        let template = [RawNode::Element(template)];
        for (idx, item) in items.into_iter().enumerate() {
            let mut child_scope = frame.scope.clone();
            child_scope.insert(item_var.to_string(), item);
            if let Some(iv) = idx_var {
                child_scope.insert(iv.to_string(), Value::Number((idx as u64).into()));
            }
            out.extend(self.expand_nodes(&template, &child_scope, frame.slot_children)?);
        }
        Ok(())
    }

    fn interpolate_attrs(
        &self,
        el: &RawElement,
        scope: &HashMap<String, Value>,
    ) -> Result<HashMap<String, String>, ScriptError> {
        let mut attrs = HashMap::with_capacity(el.attrs.len());
        for (k, v) in &el.attrs {
            if k == "p-if" || k == "p-for" {
                continue;
            }
            let val = self.interpolate(v, scope)?;
            self.charge_bytes(k.len())?;
            attrs.insert(k.clone(), val);
        }
        Ok(attrs)
    }

    /// Instantiate a user `<component>`: attributes become props, children fill `<slot>`.
    fn expand_component(
        &self,
        comp_def: &RawElement,
        el: &RawElement,
        attrs: &HashMap<String, String>,
        frame: ExpansionFrame<'_>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut comp_scope = frame.scope.clone();
        let mut props_map = Map::new();
        for (k, v) in attrs {
            let value = v
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .unwrap_or_else(|| Value::String(v.clone()));
            let prop_key = k.replace('-', "_");
            props_map.insert(prop_key.clone(), value.clone());
            comp_scope.insert(prop_key, value);
        }
        comp_scope.insert("props".to_string(), Value::Object(props_map));
        let expanded_slot = self.expand_nodes(&el.children, frame.scope, frame.slot_children)?;
        let mut expanded =
            self.expand_nodes(&comp_def.children, &comp_scope, Some(&expanded_slot))?;
        forward_component_attrs(attrs, &mut expanded);
        Ok(expanded)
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

fn parse_p_for(raw: &str) -> Result<(&str, Option<&str>, &str), ScriptError> {
    let Some((lhs, rhs)) = raw.split_once(" in ") else {
        return Err(ScriptError::InvalidFor(raw.to_string()));
    };
    let lhs = lhs.trim();
    let rhs = rhs.trim();
    if rhs.is_empty() {
        return Err(ScriptError::InvalidFor(raw.to_string()));
    }
    if let Some(inner) = lhs.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        let mut parts = inner.split(',').map(|s| s.trim());
        let item = parts
            .next()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ScriptError::InvalidFor(raw.to_string()))?;
        let idx = parts.next().filter(|s| !s.is_empty());
        if !is_valid_js_ident(item)
            || idx.is_some_and(|name| !is_valid_js_ident(name) || name == item)
            || parts.next().is_some()
        {
            return Err(ScriptError::InvalidFor(raw.to_string()));
        }
        Ok((item, idx, rhs))
    } else if is_valid_js_ident(lhs) {
        Ok((lhs, None, rhs))
    } else {
        Err(ScriptError::InvalidFor(raw.to_string()))
    }
}

fn charge_remaining_bytes(remaining_bytes: &Cell<u64>, bytes: usize) -> Result<(), ScriptError> {
    let next = remaining_bytes
        .get()
        .checked_sub(bytes as u64)
        .ok_or(ScriptError::ExpansionLimit("byte budget"))?;
    remaining_bytes.set(next);
    Ok(())
}

struct InterpolationContext<'a, 'js> {
    ctx: &'a rquickjs::Ctx<'js>,
    timed_out: &'a AtomicBool,
    scope: &'a HashMap<String, Value>,
    remaining_bytes: &'a Cell<u64>,
}

fn interpolate_str(input: &str, ctx: &InterpolationContext<'_, '_>) -> Result<String, ScriptError> {
    if !input.contains("{{") {
        charge_remaining_bytes(ctx.remaining_bytes, input.len())?;
        return Ok(input.to_string());
    }
    let mut out = String::with_capacity(input.len().min(4096));
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        let lit = &rest[..start];
        charge_remaining_bytes(ctx.remaining_bytes, lit.len())?;
        out.push_str(lit);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            let tail = &rest[start..];
            charge_remaining_bytes(ctx.remaining_bytes, tail.len())?;
            out.push_str(tail);
            return Ok(out);
        };
        let expr = after[..end].trim();
        let val = eval_json(expr, ctx.ctx, ctx.timed_out, ctx.scope)?;
        let display = json_to_display(&val);
        charge_remaining_bytes(ctx.remaining_bytes, display.len())?;
        out.push_str(&display);
        rest = &after[end + 2..];
    }
    charge_remaining_bytes(ctx.remaining_bytes, rest.len())?;
    out.push_str(rest);
    Ok(out)
}

fn json_to_display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_or_reserved_loop_bindings() {
        for raw in [
            "class in items",
            "x-y in items",
            "(x, x) in items",
            "(x, i, j) in items",
        ] {
            assert!(parse_p_for(raw).is_err(), "{raw}");
        }
        assert!(parse_p_for("(item, i) in items").is_ok());
    }
}
