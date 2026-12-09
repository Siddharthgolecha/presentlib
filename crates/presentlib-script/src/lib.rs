//! Sandboxed embedded QuickJS (`rquickjs`) runtime and declarative template expander
//! (`<script>`, `<component>` with `<slot />`, `p-for`, `p-if`, `{{ expr }}`, `loadJSON`, `loadCSV`).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub use presentlib_ir::{RawElement, RawNode};
use rquickjs::{Context, Function, Runtime};
use serde_json::{Map, Value};
use thiserror::Error;

/// Built-in HTML/CSS/JS standard library of composable `<component>` definitions.
pub const STDLIB_HTML: &str = include_str!("stdlib.html");

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("JavaScript error: {0}")]
    Js(String),
    #[error("Script execution timed out (>500ms)")]
    Timeout,
    #[error("I/O error loading '{path}': {message}")]
    Io { path: String, message: String },
    #[error("Invalid p-for syntax '{0}' (expected 'item in expr' or '(item, i) in expr')")]
    InvalidFor(String),
}

const JS_PRELUDE: &str = r#"
function loadJSON(relPath) {
  return JSON.parse(__presentlib_read_file(String(relPath)));
}

function loadCSV(relPath) {
  const raw = __presentlib_read_file(String(relPath));
  const lines = raw.replace(/\r\n/g, "\n").split("\n").filter(l => l.trim().length > 0);
  if (lines.length === 0) return [];
  const parseLine = (line) => {
    const out = [];
    let cur = "";
    let inQ = false;
    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      if (ch === '"') {
        if (inQ && line[i + 1] === '"') { cur += '"'; i++; }
        else { inQ = !inQ; }
      } else if (ch === ',' && !inQ) {
        out.push(cur.trim());
        cur = "";
      } else {
        cur += ch;
      }
    }
    out.push(cur.trim());
    return out;
  };
  const headers = parseLine(lines[0]);
  return lines.slice(1).map(line => {
    const cols = parseLine(line);
    const obj = {};
    for (let i = 0; i < headers.length; i++) {
      const v = cols[i] ?? "";
      const num = Number(v);
      obj[headers[i]] = (v !== "" && !Number.isNaN(num)) ? num : v;
    }
    return obj;
  });
}
"#;

/// Quick check to avoid spinning up QuickJS when a deck is purely static primitives.
pub fn needs_expansion(nodes: &[RawNode], known_components: &[&str]) -> bool {
    for n in nodes {
        match n {
            RawNode::Text(t) => {
                if t.contains("{{") && t.contains("}}") {
                    return true;
                }
            }
            RawNode::Element(el) => {
                if el.tag == "script"
                    || el.tag == "component"
                    || known_components.iter().any(|c| *c == el.tag)
                {
                    return true;
                }
                if el.attrs.contains_key("p-for") || el.attrs.contains_key("p-if") {
                    return true;
                }
                if el
                    .attrs
                    .values()
                    .any(|v| v.contains("{{") && v.contains("}}"))
                {
                    return true;
                }
                if needs_expansion(&el.children, known_components) {
                    return true;
                }
            }
        }
    }
    false
}

/// Expand `<script>`, `<component>`, `p-for`, `p-if`, and `{{ expr }}` in a raw DOM tree.
pub fn expand_dom(nodes: &[RawNode], base_dir: Option<&Path>) -> Result<Vec<RawNode>, ScriptError> {
    expand_dom_with_stdlib(nodes, &[], base_dir)
}

/// Like [`expand_dom`], pre-registering built-in stdlib and external `<link rel="component">` definitions
/// (deck-local `<component>` definitions override pre-registered ones).
pub fn expand_dom_with_stdlib(
    nodes: &[RawNode],
    preloaded_components: &[RawNode],
    base_dir: Option<&Path>,
) -> Result<Vec<RawNode>, ScriptError> {
    let mut components: HashMap<String, RawElement> = HashMap::new();
    let mut preloaded_scripts: Vec<String> = Vec::new();
    collect_scripts_and_components(
        preloaded_components,
        base_dir,
        &mut preloaded_scripts,
        &mut components,
    )?;

    let known_names: Vec<&str> = components.keys().map(|s| s.as_str()).collect();
    if !needs_expansion(nodes, &known_names) {
        return Ok(nodes.to_vec());
    }

    let runtime = Runtime::new().map_err(|e| ScriptError::Js(e.to_string()))?;
    runtime.set_memory_limit(32 * 1024 * 1024);
    runtime.set_max_stack_size(1024 * 1024);

    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_cb = Arc::clone(&timed_out);
    let deadline = Instant::now() + Duration::from_millis(500);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        if Instant::now() > deadline {
            timed_out_cb.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    })));

    let context = Context::full(&runtime).map_err(|e| ScriptError::Js(e.to_string()))?;
    let base_owned: Option<PathBuf> = base_dir.map(|p| p.to_path_buf());

    // Register prelude + deck-scoped read-only file helper
    context.with(|ctx| -> Result<(), ScriptError> {
        let base_for_fn = base_owned.clone();
        let read_fn = Function::new(
            ctx.clone(),
            move |rel: String| -> rquickjs::Result<String> {
                let path = resolve_safe_path(&rel, base_for_fn.as_deref()).map_err(|_| {
                    rquickjs::Error::new_from_js_message("string", "path", "disallowed path")
                })?;
                std::fs::read_to_string(&path).map_err(|_| {
                    rquickjs::Error::new_from_js_message("string", "file", "failed to read file")
                })
            },
        )
        .map_err(|e| ScriptError::Js(e.to_string()))?;

        ctx.globals()
            .set("__presentlib_read_file", read_fn)
            .map_err(|e| ScriptError::Js(e.to_string()))?;
        ctx.eval::<(), _>(JS_PRELUDE)
            .map_err(|e| format_js_err(&ctx, e, &timed_out))?;
        Ok(())
    })?;

    // Pass 1: collect deck-local <script> blocks and <component> definitions (overriding stdlib)
    let mut scripts: Vec<String> = preloaded_scripts;
    collect_scripts_and_components(nodes, base_dir, &mut scripts, &mut components)?;

    // Execute collected scripts in order
    context.with(|ctx| -> Result<(), ScriptError> {
        for src in &scripts {
            let normalized = normalize_exports(src);
            ctx.eval::<(), _>(normalized)
                .map_err(|e| format_js_err(&ctx, e, &timed_out))?;
        }
        Ok(())
    })?;

    // Pass 2: recursively expand p-for, p-if, <component>, and {{ expr }}
    let empty_scope = HashMap::new();
    let expanded = context
        .with(|ctx| expand_nodes(nodes, &ctx, &timed_out, &components, &empty_scope, None))?;

    Ok(expanded)
}

fn resolve_safe_path(rel: &str, base_dir: Option<&Path>) -> Result<PathBuf, ScriptError> {
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(ScriptError::Io {
            path: rel.to_string(),
            message: "absolute paths are not allowed in sandboxed scripts".to_string(),
        });
    }
    for comp in p.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(ScriptError::Io {
                path: rel.to_string(),
                message: "parent directory traversal ('..') is not allowed in sandboxed scripts"
                    .to_string(),
            });
        }
    }
    Ok(match base_dir {
        Some(dir) => dir.join(p),
        None => p.to_path_buf(),
    })
}

fn collect_scripts_and_components(
    nodes: &[RawNode],
    base_dir: Option<&Path>,
    scripts: &mut Vec<String>,
    components: &mut HashMap<String, RawElement>,
) -> Result<(), ScriptError> {
    for node in nodes {
        let RawNode::Element(el) = node else {
            continue;
        };
        if el.tag == "script" {
            if let Some(src_attr) = el.attrs.get("src") {
                let path = resolve_safe_path(src_attr, base_dir)?;
                let code = std::fs::read_to_string(&path).map_err(|e| ScriptError::Io {
                    path: path.display().to_string(),
                    message: e.to_string(),
                })?;
                scripts.push(code);
            } else {
                let mut inline = String::new();
                for c in &el.children {
                    if let RawNode::Text(t) = c {
                        inline.push_str(t);
                    }
                }
                if !inline.trim().is_empty() {
                    scripts.push(inline);
                }
            }
        } else if el.tag == "component" {
            if let Some(name) = el.attrs.get("name") {
                components.insert(name.to_ascii_lowercase(), el.clone());
            }
        } else {
            collect_scripts_and_components(&el.children, base_dir, scripts, components)?;
        }
    }
    Ok(())
}

/// Convert `export const/let/var/function` at line starts into plain top-level declarations
/// so scripts work smoothly inside QuickJS `eval`.
fn normalize_exports(src: &str) -> String {
    src.lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("export ") {
                let indent = &line[..line.len() - trimmed.len()];
                format!("{indent}{rest}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn expand_nodes(
    nodes: &[RawNode],
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    components: &HashMap<String, RawElement>,
    scope: &HashMap<String, Value>,
    slot_children: Option<&[RawNode]>,
) -> Result<Vec<RawNode>, ScriptError> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            RawNode::Text(t) => {
                let interpolated = interpolate_str(t, ctx, timed_out, scope)?;
                out.push(RawNode::Text(interpolated));
            }
            RawNode::Element(el) => {
                if el.tag == "script" || el.tag == "component" {
                    continue;
                }
                if el.tag == "slot" {
                    if let Some(slot) = slot_children {
                        out.extend(slot.iter().cloned());
                    } else {
                        out.extend(expand_nodes(
                            &el.children,
                            ctx,
                            timed_out,
                            components,
                            scope,
                            None,
                        )?);
                    }
                    continue;
                }
                // Preserve <style> verbatim (don't try to interpolate CSS)
                if el.tag == "style" {
                    out.push(RawNode::Element(el.clone()));
                    continue;
                }

                // 1. p-for="item in items" or "(item, idx) in items"
                if let Some(for_expr) = el.attrs.get("p-for") {
                    let (item_var, idx_var, list_expr) = parse_p_for(for_expr)?;
                    let list_val = eval_json(list_expr, ctx, timed_out, scope)?;
                    let items: Vec<Value> = match list_val {
                        Value::Array(arr) => arr,
                        Value::Number(n) => {
                            let count = n.as_u64().unwrap_or(0).min(500);
                            (0..count).map(|k| Value::Number(k.into())).collect()
                        }
                        _ => Vec::new(),
                    };

                    let mut cloned = el.clone();
                    cloned.attrs.remove("p-for");
                    for (idx, item) in items.into_iter().enumerate() {
                        let mut child_scope = scope.clone();
                        child_scope.insert(item_var.to_string(), item);
                        if let Some(iv) = idx_var {
                            child_scope.insert(iv.to_string(), Value::Number((idx as u64).into()));
                        }
                        let expanded_one = expand_nodes(
                            &[RawNode::Element(cloned.clone())],
                            ctx,
                            timed_out,
                            components,
                            &child_scope,
                            slot_children,
                        )?;
                        out.extend(expanded_one);
                    }
                    continue;
                }

                // 2. p-if="cond"
                if let Some(if_expr) = el.attrs.get("p-if") {
                    let cond = eval_bool(if_expr, ctx, timed_out, scope)?;
                    if !cond {
                        continue;
                    }
                }

                // 3. Interpolate attributes
                let mut attrs = HashMap::with_capacity(el.attrs.len());
                for (k, v) in &el.attrs {
                    if k == "p-if" || k == "p-for" {
                        continue;
                    }
                    attrs.insert(k.clone(), interpolate_str(v, ctx, timed_out, scope)?);
                }

                // 4. Custom <component> expansion
                if let Some(comp_def) = components.get(&el.tag) {
                    let mut comp_scope = scope.clone();
                    let mut props_map = Map::new();
                    for (k, v) in &attrs {
                        let jval = if let Ok(n) = v.parse::<f64>() {
                            serde_json::Number::from_f64(n)
                                .map(Value::Number)
                                .unwrap_or_else(|| Value::String(v.clone()))
                        } else {
                            Value::String(v.clone())
                        };
                        let prop_key = k.replace('-', "_");
                        props_map.insert(prop_key.clone(), jval.clone());
                        comp_scope.insert(prop_key, jval);
                    }
                    comp_scope.insert("props".to_string(), Value::Object(props_map));
                    let expanded_slot = expand_nodes(
                        &el.children,
                        ctx,
                        timed_out,
                        components,
                        scope,
                        slot_children,
                    )?;
                    let expanded_comp = expand_nodes(
                        &comp_def.children,
                        ctx,
                        timed_out,
                        components,
                        &comp_scope,
                        Some(&expanded_slot),
                    )?;
                    out.extend(expanded_comp);
                    continue;
                }

                // 5. Standard element: recursively expand children
                let children = expand_nodes(
                    &el.children,
                    ctx,
                    timed_out,
                    components,
                    scope,
                    slot_children,
                )?;
                out.push(RawNode::Element(RawElement {
                    tag: el.tag.clone(),
                    attrs,
                    children,
                    span: el.span,
                }));
            }
        }
    }
    Ok(out)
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
        Ok((item, idx, rhs))
    } else if !lhs.is_empty() {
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

fn build_scoped_js(expr: &str, scope: &HashMap<String, Value>) -> String {
    if scope.is_empty() {
        return format!("JSON.stringify(({expr}) ?? null)");
    }
    let scope_json = serde_json::to_string(scope).unwrap_or_else(|_| "{}".to_string());
    let destructure: Vec<&str> = scope.keys().map(|k| k.as_str()).collect();
    let keys = destructure.join(", ");
    format!(
        "((__s) => {{ const {{ {keys} }} = __s; return JSON.stringify(({expr}) ?? null); }})({scope_json})"
    )
}

fn eval_json(
    expr: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    scope: &HashMap<String, Value>,
) -> Result<Value, ScriptError> {
    let code = build_scoped_js(expr, scope);
    let raw: String = ctx
        .eval(code)
        .map_err(|e| format_js_err(ctx, e, timed_out))?;
    serde_json::from_str(&raw).map_err(|e| ScriptError::Js(e.to_string()))
}

fn eval_bool(
    expr: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    scope: &HashMap<String, Value>,
) -> Result<bool, ScriptError> {
    let val = eval_json(&format!("Boolean({expr})"), ctx, timed_out, scope)?;
    Ok(val.as_bool().unwrap_or(false))
}

fn format_js_err(
    ctx: &rquickjs::Ctx<'_>,
    err: rquickjs::Error,
    timed_out: &AtomicBool,
) -> ScriptError {
    if timed_out.load(Ordering::Relaxed) {
        return ScriptError::Timeout;
    }
    if err.is_exception() {
        let exc = ctx.catch();
        if let Some(obj) = exc.as_object()
            && let Ok(msg) = obj.get::<_, String>("message")
        {
            return ScriptError::Js(msg);
        }
        return ScriptError::Js(format!("{exc:?}"));
    }
    ScriptError::Js(err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::SourceSpan;

    fn el(tag: &str, attrs: &[(&str, &str)], children: Vec<RawNode>) -> RawNode {
        RawNode::Element(RawElement {
            tag: tag.to_string(),
            attrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            children,
            span: SourceSpan::default(),
        })
    }

    #[test]
    fn expands_script_p_for_p_if_and_component() {
        let dom = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "export const items = [{ name: 'A', ok: true }, { name: 'B', ok: false }, { name: 'C', ok: true }];".into(),
                )],
            ),
            el(
                "component",
                &[("name", "badge")],
                vec![el("p", &[], vec![RawNode::Text("{{ label }}: ".into()), el("slot", &[], vec![])])],
            ),
            el(
                "badge",
                &[("p-for", "(it, i) in items"), ("p-if", "it.ok"), ("label", "{{ it.name }}")],
                vec![RawNode::Text("#{{ i + 1 }}".into())],
            ),
        ];

        let out = expand_dom(&dom, None).unwrap();
        assert_eq!(out.len(), 2);
        if let RawNode::Element(first) = &out[0] {
            assert_eq!(first.tag, "p");
            let text: String = first
                .children
                .iter()
                .filter_map(|c| match c {
                    RawNode::Text(t) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(text, "A: #1");
        } else {
            panic!("expected element");
        }
    }

    #[test]
    fn enforces_infinite_loop_timeout() {
        let dom = vec![el(
            "script",
            &[],
            vec![RawNode::Text("while (true) {}".into())],
        )];
        let err = expand_dom(&dom, None).unwrap_err();
        assert!(matches!(err, ScriptError::Timeout), "got: {err:?}");
    }
}
