//! Recursive template expansion: `p-for`, `p-if`, `<component>`/`<slot>` and `{{ expr }}`.

use std::cell::Cell;
use std::collections::HashMap;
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
        self.depth.set(self.depth.get() + 1);
        let result = self.expand_nodes_inner(nodes, scope, slot_children);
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

    fn charge_tree(&self, nodes: &[RawNode]) -> Result<(), ScriptError> {
        for node in nodes {
            self.charge(1)?;
            if let RawNode::Element(el) = node {
                self.charge_tree(&el.children)?;
            }
        }
        Ok(())
    }

    fn expand_nodes_inner(
        &self,
        nodes: &[RawNode],
        scope: &HashMap<String, Value>,
        slot_children: Option<&[RawNode]>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut out = Vec::new();
        for node in nodes {
            self.charge(1)?;
            match node {
                RawNode::Text(t) => out.push(RawNode::Text(self.interpolate(t, scope)?)),
                RawNode::Element(el) => self.expand_element(el, scope, slot_children, &mut out)?,
            }
        }
        Ok(out)
    }

    fn interpolate(
        &self,
        text: &str,
        scope: &HashMap<String, Value>,
    ) -> Result<String, ScriptError> {
        interpolate_str(text, self.ctx, self.timed_out, scope)
    }

    fn expand_element(
        &self,
        el: &RawElement,
        scope: &HashMap<String, Value>,
        slot_children: Option<&[RawNode]>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        match el.tag.as_str() {
            "script" | "component" => return Ok(()),
            // Outside a component body `<slot />` is the layout slot, so it falls through and stays.
            "slot" if slot_children.is_some() => {
                if let Some(slot) = slot_children {
                    self.charge_tree(slot)?;
                    out.extend(slot.iter().cloned());
                }
                return Ok(());
            }
            // Preserve <style> verbatim (don't try to interpolate CSS).
            "style" => {
                out.push(RawNode::Element(el.clone()));
                return Ok(());
            }
            _ => {}
        }

        if let Some(for_expr) = el.attrs.get("p-for") {
            return self.expand_for(el, for_expr, scope, slot_children, out);
        }
        if let Some(if_expr) = el.attrs.get("p-if")
            && !eval_bool(if_expr, self.ctx, self.timed_out, scope)?
        {
            return Ok(());
        }

        let attrs = self.interpolate_attrs(el, scope)?;
        if let Some(comp_def) = self.components.get(&el.tag) {
            out.extend(self.expand_component(comp_def, el, &attrs, scope, slot_children)?);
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
        let children = self.expand_nodes(children, scope, slot_children)?;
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
        scope: &HashMap<String, Value>,
        slot_children: Option<&[RawNode]>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        let (item_var, idx_var, list_expr) = parse_p_for(for_expr)?;
        let limit = presentlib_ir::security::limits().template_iterations;
        let items: Vec<Value> = match eval_json(list_expr, self.ctx, self.timed_out, scope)? {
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
            let mut child_scope = scope.clone();
            child_scope.insert(item_var.to_string(), item);
            if let Some(iv) = idx_var {
                child_scope.insert(iv.to_string(), Value::Number((idx as u64).into()));
            }
            out.extend(self.expand_nodes(&template, &child_scope, slot_children)?);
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
            attrs.insert(k.clone(), self.interpolate(v, scope)?);
        }
        Ok(attrs)
    }

    /// Instantiate a user `<component>`: attributes become props, children fill `<slot>`.
    fn expand_component(
        &self,
        comp_def: &RawElement,
        el: &RawElement,
        attrs: &HashMap<String, String>,
        scope: &HashMap<String, Value>,
        slot_children: Option<&[RawNode]>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut comp_scope = scope.clone();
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
        let expanded_slot = self.expand_nodes(&el.children, scope, slot_children)?;
        self.expand_nodes(&comp_def.children, &comp_scope, Some(&expanded_slot))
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

fn interpolate_str(
    input: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    scope: &HashMap<String, Value>,
) -> Result<String, ScriptError> {
    if !input.contains("{{") {
        return Ok(input.to_string());
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let expr = after[..end].trim();
        let val = eval_json(expr, ctx, timed_out, scope)?;
        out.push_str(&json_to_display(&val));
        rest = &after[end + 2..];
    }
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
