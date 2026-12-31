//! Recursive template expansion: `p-for`, `p-if`, `<component>`/`<slot>` and `{{ expr }}`.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;

use presentlib_ir::component::{apply_template_attrs, select_slot_nodes};
use presentlib_ir::{RawElement, RawNode};
use serde_json::Value;

use crate::ScriptError;
use crate::runtime::{
    Scope, ScopeValue, eval_bool, eval_json, eval_value, format_js_err, has_global_binding,
    is_valid_js_ident, scope_value,
};

/// Upper bound for numeric `p-for` ranges (`p-for="i in 1000"`).
const MAX_EXPANSION_DEPTH: usize = 128;

/// Shared state for the recursive template expansion.
pub(crate) struct Expander<'a, 'js> {
    pub(crate) ctx: &'a rquickjs::Ctx<'js>,
    pub(crate) timed_out: &'a AtomicBool,
    pub(crate) components: &'a HashMap<String, RawElement>,
    pub(crate) depth: Cell<usize>,
    pub(crate) inside_slide: Cell<bool>,
    pub(crate) remaining: Cell<usize>,
    pub(crate) remaining_bytes: Cell<u64>,
}

/// Execution frame carrying current scope and slot children for template expansion.
#[derive(Clone, Copy)]
struct ExpansionFrame<'a, 'js> {
    scope: &'a Scope<'js>,
    slot_children: Option<&'a [RawNode]>,
}

struct InterpolatedAttrs<'js> {
    attrs: HashMap<String, String>,
    bindings: HashMap<String, rquickjs::Value<'js>>,
    style_vars: HashSet<String>,
}

impl<'js> Expander<'_, 'js> {
    pub(crate) fn expand_nodes(
        &self,
        nodes: &[RawNode],
        scope: &Scope<'js>,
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
                RawNode::Text(t) | RawNode::LocatedText { text: t, .. } => {
                    self.charge_bytes(t.len())?
                }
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
        frame: ExpansionFrame<'_, 'js>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut out = Vec::new();
        let mut index = 0;
        while index < nodes.len() {
            let RawNode::Element(element) = &nodes[index] else {
                self.charge(1)?;
                match &nodes[index] {
                    RawNode::Text(text) | RawNode::LocatedText { text, .. } => {
                        out.push(RawNode::Text(self.interpolate(text, frame.scope)?));
                    }
                    RawNode::Element(_) => unreachable!(),
                }
                index += 1;
                continue;
            };
            if element.attrs.contains_key("p-else-if") {
                return Err(ScriptError::Js(
                    "orphan p-else-if branch (expected an adjacent p-if branch)".into(),
                )
                .at_element(element));
            }
            if element.attrs.contains_key("p-else") {
                return Err(ScriptError::Js(
                    "orphan p-else branch (expected an adjacent p-if branch)".into(),
                )
                .at_element(element));
            }
            if !element.attrs.contains_key("p-if") {
                self.charge(1)?;
                self.expand_element_at(element, frame, &mut out)?;
                index += 1;
                continue;
            }

            let mut branches = vec![index];
            let mut separators = Vec::new();
            let mut cursor = index;
            loop {
                let mut candidate = cursor + 1;
                while candidate < nodes.len()
                    && matches!(&nodes[candidate], RawNode::Text(text) if text.trim().is_empty())
                {
                    candidate += 1;
                }
                let is_else_branch = matches!(nodes.get(candidate), Some(RawNode::Element(el))
                    if el.attrs.contains_key("p-else-if") || el.attrs.contains_key("p-else"));
                if !is_else_branch {
                    break;
                }
                separators.extend(cursor + 1..candidate);
                branches.push(candidate);
                cursor = candidate;
                if matches!(&nodes[cursor], RawNode::Element(el) if el.attrs.contains_key("p-else"))
                {
                    break;
                }
            }

            if branches.len() > 1 {
                self.expand_conditional_branches(nodes, index, &branches, frame, &mut out)?;
                for separator in separators {
                    self.charge(1)?;
                    if let RawNode::Text(text) = &nodes[separator] {
                        out.push(RawNode::Text(text.clone()));
                    }
                }
                index = branches.last().copied().unwrap_or(index) + 1;
                continue;
            }

            if branches.len() == 1 {
                self.charge(1)?;
                self.expand_element_at(element, frame, &mut out)?;
                index += 1;
                continue;
            }

            let mut selected = None;
            for &branch_index in &branches {
                let RawNode::Element(branch) = &nodes[branch_index] else {
                    unreachable!()
                };
                let condition = branch
                    .attrs
                    .get("p-if")
                    .or_else(|| branch.attrs.get("p-else-if"));
                let matches = match condition {
                    Some(expression) => {
                        eval_bool(expression, self.ctx, self.timed_out, frame.scope)
                            .map_err(|error| error.at_element(branch))?
                    }
                    None => true,
                };
                if matches {
                    selected = Some(branch_index);
                    break;
                }
            }

            for separator in separators {
                self.charge(1)?;
                let RawNode::Text(text) = &nodes[separator] else {
                    unreachable!()
                };
                self.charge_bytes(text.len())?;
                out.push(RawNode::Text(text.clone()));
            }
            for &branch_index in &branches {
                self.charge(1)?;
                if selected != Some(branch_index) {
                    continue;
                }
                let RawNode::Element(branch) = &nodes[branch_index] else {
                    unreachable!()
                };
                let mut selected_branch = branch.clone();
                selected_branch.attrs.remove("p-if");
                selected_branch.attrs.remove("p-else-if");
                selected_branch.attrs.remove("p-else");
                self.expand_element_at(&selected_branch, frame, &mut out)?;
            }
            index = branches.last().copied().unwrap_or(index) + 1;
        }
        Ok(out)
    }

    fn expand_conditional_branches(
        &self,
        nodes: &[RawNode],
        first: usize,
        branches: &[usize],
        frame: ExpansionFrame<'_, 'js>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        let limit = presentlib_ir::security::limits().template_iterations;
        let root = match &nodes[first] {
            RawNode::Element(root) => root,
            _ => unreachable!(),
        };
        let loop_items = if let Some(for_expr) = root.attrs.get("p-for") {
            let (_, _, list_expr) = parse_p_for(for_expr)?;
            let source = eval_value(list_expr, self.ctx, self.timed_out, frame.scope)?;
            self.loop_values(source, limit)?
        } else {
            vec![(rquickjs::Value::new_undefined(self.ctx.clone()), None)]
        };
        let loop_vars = root
            .attrs
            .get("p-for")
            .map(|for_expr| parse_p_for(for_expr))
            .transpose()?;
        let (item_var, idx_var) =
            loop_vars.map_or((None, None), |(item, index, _)| (Some(item), index));
        for (index, (item, key)) in loop_items.iter().enumerate() {
            let mut scope = frame.scope.clone();
            if let Some(item_var) = item_var {
                scope.insert(item_var.to_string(), ScopeValue::Live(item.clone()));
            }
            if let Some(name) = idx_var {
                let value = key.as_ref().map_or_else(
                    || rquickjs::Value::new_number(self.ctx.clone(), index as f64),
                    |key| {
                        rquickjs::String::from_str(self.ctx.clone(), key)
                            .unwrap()
                            .into_value()
                    },
                );
                scope.insert(name.to_string(), ScopeValue::Live(value));
            }
            let mut selected = None;
            for &branch_index in branches {
                let RawNode::Element(branch) = &nodes[branch_index] else {
                    unreachable!()
                };
                let branch_scope = scope.clone();
                let matches = if branch.attrs.contains_key("p-else") {
                    true
                } else {
                    eval_bool(
                        branch
                            .attrs
                            .get("p-if")
                            .or_else(|| branch.attrs.get("p-else-if"))
                            .map(String::as_str)
                            .unwrap_or("false"),
                        self.ctx,
                        self.timed_out,
                        &branch_scope,
                    )
                    .map_err(|error| error.at_element(branch))?
                };
                if matches {
                    selected = Some(branch_index);
                    break;
                }
            }
            if let Some(branch_index) = selected {
                let RawNode::Element(branch) = &nodes[branch_index] else {
                    unreachable!()
                };
                if branch_index != first
                    && let Some(expression) = branch.attrs.get("p-for")
                {
                    let (branch_item, branch_index_name, branch_list) =
                        parse_p_for(expression).map_err(|error| error.at_element(branch))?;
                    let source = eval_value(branch_list, self.ctx, self.timed_out, &scope)
                        .map_err(|error| error.at_element(branch))?;
                    let values = self
                        .loop_values(source, limit)
                        .map_err(|error| error.at_element(branch))?;
                    let template = {
                        let mut emitted = branch.clone();
                        emitted.attrs.remove("p-if");
                        emitted.attrs.remove("p-else-if");
                        emitted.attrs.remove("p-else");
                        emitted.attrs.remove("p-for");
                        vec![RawNode::Element(emitted)]
                    };
                    for (branch_index, (branch_value, branch_key)) in values.iter().enumerate() {
                        let mut branch_scope = scope.clone();
                        branch_scope.insert(
                            branch_item.to_string(),
                            ScopeValue::Live(branch_value.clone()),
                        );
                        if let Some(name) = branch_index_name {
                            let value = branch_key.as_ref().map_or_else(
                                || {
                                    rquickjs::Value::new_number(
                                        self.ctx.clone(),
                                        branch_index as f64,
                                    )
                                },
                                |key| {
                                    rquickjs::String::from_str(self.ctx.clone(), key)
                                        .unwrap()
                                        .into_value()
                                },
                            );
                            branch_scope.insert(name.to_string(), ScopeValue::Live(value));
                        }
                        self.charge(1)?;
                        let mut expanded =
                            self.expand_nodes(&template, &branch_scope, frame.slot_children)?;
                        out.append(&mut expanded);
                    }
                    continue;
                }
                let mut emitted = branch.clone();
                emitted.attrs.remove("p-if");
                emitted.attrs.remove("p-else-if");
                emitted.attrs.remove("p-else");
                emitted.attrs.remove("p-for");
                self.charge(1)?;
                self.expand_element_at(
                    &emitted,
                    ExpansionFrame {
                        scope,
                        ..frame
                    },
                    out,
                )?;
            }
        }
        Ok(())
    }

    fn loop_values(
        &self,
        source: rquickjs::Value<'js>,
        limit: u64,
    ) -> Result<Vec<(rquickjs::Value<'js>, Option<String>)>, ScriptError> {
        if let Some(array) = source.as_array() {
            let length = array.len();
            if length as u64 > limit {
                return Err(ScriptError::ExpansionLimit("p-for array length"));
            }
            return (0..length)
                .map(|index| {
                    array
                        .get(index)
                        .map(|item| (item, None))
                        .map_err(|error| format_js_err(self.ctx, error, self.timed_out))
                })
                .collect();
        }
        if let Some(count) = source
            .as_number()
            .filter(|count| count.is_finite() && *count >= 0.0 && count.fract() == 0.0)
        {
            if count > limit as f64 {
                return Err(ScriptError::ExpansionLimit("p-for iteration count"));
            }
            return Ok((0..count as usize)
                .map(|index| {
                    (
                        rquickjs::Value::new_number(self.ctx.clone(), index as f64),
                        None,
                    )
                })
                .collect());
        }
        if source.is_object() {
            if let Some((object, keys)) =
                self.plain_object_keys(source, Some((limit as usize, "p-for object length")))?
            {
                return keys
                    .into_iter()
                    .enumerate()
                    .map(|(_index, key)| {
                        object
                            .get::<_, rquickjs::Value<'js>>(key.as_str())
                            .map(|item| (item, Some(key)))
                            .map_err(|error| format_js_err(self.ctx, error, self.timed_out))
                    })
                    .collect();
            }
        }
        Err(ScriptError::UnsupportedForInput("unsupported".into()))
    }

    fn expand_element_at(
        &self,
        element: &RawElement,
        frame: ExpansionFrame<'_, 'js>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        let inside_slide = self.inside_slide.get();
        self.inside_slide
            .set(inside_slide || element.tag == "slide");
        let result = self.expand_element(element, frame, out);
        self.inside_slide.set(inside_slide);
        result.map_err(|error| error.at_element(element))
    }

    fn interpolate(&self, text: &str, scope: &Scope<'js>) -> Result<String, ScriptError> {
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
        frame: ExpansionFrame<'_, 'js>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        match el.tag.as_str() {
            "script" if self.inside_slide.get() => {
                // Scripts have already run. Preserve the source site for the placement advisory.
                let mut marker = el.clone();
                marker.children.clear();
                self.charge_bytes(
                    marker.tag.len()
                        + marker
                            .attrs
                            .iter()
                            .map(|(k, v)| k.len() + v.len())
                            .sum::<usize>(),
                )?;
                out.push(RawNode::Element(marker));
                return Ok(());
            }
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

        let interpolated = self.interpolate_attrs(el, frame.scope)?;
        if let Some(comp_def) = self.components.get(&el.tag) {
            let expanded = self
                .expand_component(
                    comp_def,
                    el,
                    &interpolated.attrs,
                    &interpolated.bindings,
                    &interpolated.style_vars,
                    frame,
                )
                .map_err(|error| error.at_component_use(el))?;
            out.extend(expanded);
            return Ok(());
        }
        if !interpolated.bindings.is_empty() {
            return Err(ScriptError::Js(
                "bind: attributes can only be used on a component".into(),
            ));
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
            attrs: interpolated.attrs,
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
        frame: ExpansionFrame<'_, 'js>,
        out: &mut Vec<RawNode>,
    ) -> Result<(), ScriptError> {
        let (item_var, idx_var, list_expr) = parse_p_for(for_expr)?;
        let limit = presentlib_ir::security::limits().template_iterations;
        let source = eval_value(list_expr, self.ctx, self.timed_out, frame.scope)?;
        let array = source.as_array();
        let object_data = if array.is_none() && source.is_object() {
            self.plain_object_keys(
                source.clone(),
                Some((
                    usize::try_from(limit).unwrap_or(usize::MAX),
                    "p-for object length",
                )),
            )?
        } else {
            None
        };
        let count = if let Some(array) = array {
            let length: rquickjs::Value<'js> = array
                .as_object()
                .get("length")
                .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
            let length = length
                .as_number()
                .filter(|n| n.is_finite() && *n >= 0.0 && n.fract() == 0.0)
                .ok_or_else(|| {
                    ScriptError::Js("p-for array length must be a nonnegative integer".into())
                })?;
            if length > limit as f64 {
                return Err(ScriptError::ExpansionLimit("p-for array length"));
            }
            length as usize
        } else if let Some((_, keys)) = &object_data {
            if keys.len() as u64 > limit {
                return Err(ScriptError::ExpansionLimit("p-for object length"));
            }
            keys.len()
        } else if let Some(count) = source
            .as_number()
            .filter(|n| n.is_finite() && *n >= 0.0 && n.fract() == 0.0)
        {
            if count > limit as f64 {
                return Err(ScriptError::ExpansionLimit("p-for iteration count"));
            }
            count as usize
        } else {
            return Err(ScriptError::UnsupportedForInput(js_type(&source)));
        };

        let mut template = el.clone();
        template.attrs.remove("p-for");
        let template = [RawNode::Element(template)];
        let number = |index| rquickjs::Value::new_number(self.ctx.clone(), index as f64);
        // Take a shallow snapshot so mutations cannot change which entries the loop visits.
        let items = if let Some(array) = array {
            (0..count)
                .map(|idx| {
                    array
                        .get(idx)
                        .map_err(|e| format_js_err(self.ctx, e, self.timed_out))
                })
                .collect::<Result<Vec<_>, _>>()?
        } else if let Some((object, keys)) = &object_data {
            keys.iter()
                .map(|key| {
                    object
                        .get::<_, rquickjs::Value<'js>>(key.as_str())
                        .map_err(|error| format_js_err(self.ctx, error, self.timed_out))
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            (0..count).map(number).collect()
        };
        for (idx, item) in items.into_iter().enumerate() {
            let mut child_scope = frame.scope.clone();
            child_scope.insert(item_var.to_string(), ScopeValue::Live(item));
            if let Some(iv) = idx_var {
                let index_value = if let Some((_, keys)) = &object_data {
                    rquickjs::String::from_str(self.ctx.clone(), &keys[idx])
                        .map(rquickjs::String::into_value)
                        .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?
                } else {
                    number(idx)
                };
                child_scope.insert(iv.to_string(), ScopeValue::Live(index_value));
            }
            out.extend(self.expand_nodes(&template, &child_scope, frame.slot_children)?);
        }
        Ok(())
    }

    /// Snapshot own enumerable keys of a plain JS object in `Object.keys` order.
    fn plain_object_keys(
        &self,
        value: rquickjs::Value<'js>,
        max_keys: Option<(usize, &'static str)>,
    ) -> Result<Option<(rquickjs::Object<'js>, Vec<String>)>, ScriptError> {
        let enumerate: rquickjs::Function<'js> = self
            .ctx
            .eval("value => { const proto = Object.getPrototypeOf(value); if (proto !== null && proto !== Object.prototype) return null; return Object.keys(value); }")
            .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
        let result: rquickjs::Value<'js> = enumerate
            .call((value.clone(),))
            .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
        let Some(entries) = result.as_array() else {
            return Ok(None);
        };
        if let Some((limit, reason)) = max_keys
            && entries.len() > limit
        {
            return Err(ScriptError::ExpansionLimit(reason));
        }
        let mut keys = Vec::with_capacity(entries.len());
        for index in 0..entries.len() {
            keys.push(
                entries
                    .get::<String>(index)
                    .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?,
            );
        }
        let object = rquickjs::Object::from_value(value)
            .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
        Ok(Some((object, keys)))
    }

    fn interpolate_attrs(
        &self,
        el: &RawElement,
        scope: &Scope<'js>,
    ) -> Result<InterpolatedAttrs<'js>, ScriptError> {
        let mut attrs = HashMap::with_capacity(el.attrs.len());
        let mut bindings = HashMap::new();
        let mut style_vars = HashSet::new();
        for (k, v) in &el.attrs {
            if k == "p-if"
                || k == "p-else-if"
                || k == "p-else"
                || k == "p-for"
                || k == "p-style-vars"
            {
                continue;
            }
            if let Some(name) = k.strip_prefix("bind:") {
                if name.is_empty() {
                    return Err(ScriptError::Js("bind: requires a prop name".into()));
                }
                let prop_key = name.replace('-', "_");
                let expression = binding_expression(v)?;
                let value = eval_value(expression, self.ctx, self.timed_out, scope)?;
                if bindings.insert(prop_key.clone(), value).is_some() {
                    return Err(ScriptError::DuplicateComponentProp(prop_key));
                }
                self.charge_bytes(k.len())?;
                continue;
            }
            let val = self.interpolate(v, scope)?;
            self.charge_bytes(k.len())?;
            attrs.insert(k.clone(), val);
        }
        if let Some(expression) = el.attrs.get("p-style-vars") {
            let expression = binding_expression(expression)?;
            let style_value = eval_value(expression, self.ctx, self.timed_out, scope)?;
            let remaining_style_entries = usize::try_from(self.remaining_bytes.get() / 6)
                .unwrap_or(usize::MAX)
                .min(presentlib_ir::security::limits().template_nodes);
            let Some((object, keys)) = self.plain_object_keys(
                style_value,
                Some((remaining_style_entries, "p-style-vars entry count")),
            )?
            else {
                return Err(ScriptError::Js(
                    "p-style-vars expects a plain object".into(),
                ));
            };
            let entries = keys
                .into_iter()
                .filter(|name| valid_custom_property_name(name))
                .map(|name| {
                    let value = object
                        .get::<_, rquickjs::Value<'js>>(name.as_str())
                        .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
                    Ok((name, value))
                })
                .collect::<Result<Vec<_>, ScriptError>>()?;
            let mut declarations = Vec::new();
            for (name, value) in entries {
                let value = css_scalar(&value, self.ctx, self.timed_out)?;
                if !safe_single_css_value(&value) {
                    return Err(ScriptError::Js(format!(
                        "p-style-vars value for '{name}' is not one safe CSS declaration value"
                    )));
                }
                style_vars.insert(name.clone());
                declarations.push((name, value));
            }
            if let Some(authored) = attrs.get("style") {
                let authored_names = inline_custom_property_names(authored);
                if let Some((name, _)) = declarations
                    .iter()
                    .find(|(name, _)| authored_names.contains(name))
                {
                    return Err(ScriptError::Js(format!(
                        "p-style-vars '{name}' collides with an authored inline style declaration"
                    )));
                }
            }
            if !declarations.is_empty() {
                let generated = declarations
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}"))
                    .collect::<Vec<_>>()
                    .join("; ");
                let has_authored_style = attrs
                    .get("style")
                    .is_some_and(|style| !style.trim().is_empty());
                self.charge_bytes(generated.len() + usize::from(has_authored_style) * 2)?;
                let merged = attrs
                    .get("style")
                    .filter(|style| !style.trim().is_empty())
                    .map_or(generated.clone(), |style| {
                        format!("{}; {generated}", style.trim().trim_end_matches(';'))
                    });
                attrs.insert("style".into(), merged);
            }
        }
        Ok(InterpolatedAttrs {
            attrs,
            bindings,
            style_vars,
        })
    }

    /// Instantiate a user `<component>`: attributes become props, children fill `<slot>`.
    fn expand_component(
        &self,
        comp_def: &RawElement,
        el: &RawElement,
        attrs: &HashMap<String, String>,
        bindings: &HashMap<String, rquickjs::Value<'js>>,
        style_vars: &HashSet<String>,
        frame: ExpansionFrame<'_, 'js>,
    ) -> Result<Vec<RawNode>, ScriptError> {
        let mut comp_scope = frame.scope.clone();
        let props = rquickjs::Object::new(self.ctx.clone())
            .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
        let mut matched_names = HashSet::new();
        for (k, v) in attrs {
            let value = v
                .parse::<f64>()
                .ok()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .unwrap_or_else(|| Value::String(v.clone()));
            let prop_key = k.replace('-', "_");
            if !matched_names.insert(prop_key.clone()) {
                return Err(ScriptError::DuplicateComponentProp(prop_key));
            }
            if prop_key != "props"
                && is_valid_js_ident(&prop_key)
                && !comp_scope.contains_key(&prop_key)
                && !has_global_binding(&prop_key, self.ctx, self.timed_out)?
            {
                comp_scope.insert(prop_key.clone(), scope_value(&value));
            }
            let live_value = self
                .ctx
                .json_parse(value.to_string())
                .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
            self.set_component_prop(&props, &prop_key, live_value)?;
        }
        for (prop_key, value) in bindings {
            if !matched_names.insert(prop_key.clone()) || prop_key == "props" {
                return Err(ScriptError::DuplicateComponentProp(prop_key.clone()));
            }
            self.set_component_prop(&props, prop_key, value.clone())?;
            if is_valid_js_ident(prop_key) {
                comp_scope.insert(prop_key.clone(), ScopeValue::Live(value.clone()));
            }
        }
        comp_scope.insert("props".to_string(), ScopeValue::Live(props.into_value()));
        let expanded_slot = self.expand_nodes(&el.children, frame.scope, frame.slot_children)?;
        let mut expanded =
            self.expand_nodes(&comp_def.children, &comp_scope, Some(&expanded_slot))?;
        let mut element_roots = expanded.iter().filter_map(|node| match node {
            RawNode::Element(element) => Some(element),
            RawNode::Text(_) | RawNode::LocatedText { .. } => None,
        });
        if let Some(root) = element_roots.next()
            && element_roots.next().is_none()
            && let Some(authored) = root.attrs.get("style")
        {
            let authored_names = inline_custom_property_names(authored);
            if let Some(name) = style_vars
                .iter()
                .find(|name| authored_names.contains(*name))
            {
                return Err(ScriptError::Js(format!(
                    "p-style-vars '{name}' collides with an authored inline style declaration on the component root"
                )));
            }
        }
        apply_template_attrs(el, comp_def, attrs, &mut expanded);
        Ok(expanded)
    }

    fn set_component_prop(
        &self,
        props: &rquickjs::Object<'js>,
        name: &str,
        value: rquickjs::Value<'js>,
    ) -> Result<(), ScriptError> {
        if name == "__proto__" {
            let define: rquickjs::Function<'js> = self
                .ctx
                .eval("(object, key, value) => Object.defineProperty(object, key, { value, enumerable: true, configurable: true, writable: true })")
                .map_err(|error| format_js_err(self.ctx, error, self.timed_out))?;
            define
                .call::<_, ()>((props.clone(), name, value))
                .map_err(|error| format_js_err(self.ctx, error, self.timed_out))
        } else {
            props
                .set(name, value)
                .map_err(|error| format_js_err(self.ctx, error, self.timed_out))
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

fn binding_expression(raw: &str) -> Result<&str, ScriptError> {
    let raw = raw.trim();
    let Some(expression) = raw
        .strip_prefix("{{")
        .and_then(|value| value.strip_suffix("}}"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Err(ScriptError::Js(
            "expected a binding expression written as {{ expression }}".into(),
        ));
    };
    Ok(expression)
}

fn js_type(value: &rquickjs::Value<'_>) -> String {
    if value.is_null() {
        "null".into()
    } else if value.is_array() {
        "array".into()
    } else {
        value.type_name().into()
    }
}

fn valid_custom_property_name(name: &str) -> bool {
    let Some(suffix) = name.strip_prefix("--") else {
        return false;
    };
    !suffix.is_empty()
        && suffix.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '_' | '-')
                || (!ch.is_ascii() && !ch.is_control())
        })
}

fn css_scalar(
    value: &rquickjs::Value<'_>,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
) -> Result<String, ScriptError> {
    if let Some(string) = value.as_string() {
        return string
            .to_string()
            .map_err(|error| format_js_err(ctx, error, timed_out));
    }
    if let Some(number) = value.as_number().filter(|number| number.is_finite()) {
        return Ok(number.to_string());
    }
    if let Some(boolean) = value.as_bool() {
        return Ok(boolean.to_string());
    }
    Err(ScriptError::Js(format!(
        "p-style-vars values must be strings, finite numbers, or booleans (got {})",
        js_type(value)
    )))
}

/// Keep dynamic values inside one declaration as parsed by the inline-style parser.
fn safe_single_css_value(value: &str) -> bool {
    if value.trim().is_empty() || value.trim().to_ascii_lowercase().ends_with("!important") {
        return false;
    }
    let mut quote = None;
    let mut parens = 0usize;
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' || ch.is_control() {
            // The declaration parser does not interpret CSS escapes, so accepting them here
            // could make its declaration boundaries differ from the browser's.
            return false;
        }
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            return false;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => parens = parens.saturating_add(1),
            ')' | ';' if parens == 0 => return false,
            ')' => parens -= 1,
            _ => {}
        }
    }
    quote.is_none() && parens == 0
}

fn inline_custom_property_names(style: &str) -> HashSet<String> {
    let cleaned = strip_css_comments(style);
    split_css_declarations(&cleaned)
        .into_iter()
        .filter_map(|declaration| declaration.split_once(':').map(|(name, _)| name.trim()))
        .filter(|name| valid_custom_property_name(name))
        .map(str::to_owned)
        .collect()
}

fn strip_css_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    let mut quote = None;
    while let Some((_, ch)) = chars.next() {
        if let Some(end) = quote {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, escaped)) = chars.next() {
                    out.push(escaped);
                }
            } else if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            out.push(ch);
        } else if ch == '/' && chars.peek().is_some_and(|(_, next)| *next == '*') {
            chars.next();
            while let Some((_, comment)) = chars.next() {
                if comment == '*' && chars.peek().is_some_and(|(_, next)| *next == '/') {
                    chars.next();
                    break;
                }
            }
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

fn split_css_declarations(input: &str) -> Vec<&str> {
    let mut declarations = Vec::new();
    let mut start = 0;
    let mut parens = 0usize;
    let mut quote = None;
    for (index, ch) in input.char_indices() {
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => parens += 1,
            ')' => parens = parens.saturating_sub(1),
            ';' if parens == 0 => {
                declarations.push(&input[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    declarations.push(&input[start..]);
    declarations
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
    scope: &'a Scope<'js>,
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
