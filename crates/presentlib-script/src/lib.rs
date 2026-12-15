//! Sandboxed embedded QuickJS (`rquickjs`) runtime and declarative template expander
//! (`<script>`, `<component>` with `<slot />`, `p-for`, `p-if`, `{{ expr }}`, `loadJSON`, `loadCSV`).
//!
//! The public entry points live here; `runtime` owns the sandbox, `sources` finds scripts and
//! components in the DOM, and `expander` rewrites the DOM.

mod expander;
mod extensions;
pub use extensions::{ExtensionContext, ExtensionRegistry, register_review_extensions};
mod runtime;
mod sources;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use presentlib_ir::{RawElement, RawNode};
use rquickjs::Context;
use thiserror::Error;

use expander::Expander;
use runtime::{build_runtime, install_prelude, js_err, run_scripts};
use sources::collect_scripts_and_components;

/// Built-in HTML/CSS/JS standard library of composable `<component>` definitions.
pub const STDLIB_HTML: &str = include_str!("stdlib.html");

#[derive(Debug, Error)]
pub enum ScriptError {
    #[error("JavaScript error: {0}")]
    Js(String),
    #[error("Script execution exceeded its time budget")]
    Timeout,
    #[error("template expansion limit exceeded: {0}")]
    ExpansionLimit(&'static str),
    #[error("I/O error loading '{path}': {message}")]
    Io { path: String, message: String },
    #[error("Invalid p-for syntax '{0}' (expected 'item in expr' or '(item, i) in expr')")]
    InvalidFor(String),
}

impl ScriptError {
    fn at_element(self, element: &RawElement) -> Self {
        let Self::Js(message) = self else { return self };
        if message.starts_with("element at ") {
            return Self::Js(message);
        }
        let file = element
            .source_file
            .as_deref()
            .map_or_else(|| "<deck>".to_owned(), |path| path.display().to_string());
        Self::Js(format!(
            "element at {file}:{}:{}: {message}",
            element.span.line, element.span.col
        ))
    }
}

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
    expand_dom_with_extensions(
        nodes,
        preloaded_components,
        base_dir,
        &ExtensionRegistry::default(),
    )
}

/// Expand standard templates and make host extensions available to build-time scripts.
pub fn expand_dom_with_extensions(
    nodes: &[RawNode],
    preloaded_components: &[RawNode],
    base_dir: Option<&Path>,
    extensions: &ExtensionRegistry,
) -> Result<Vec<RawNode>, ScriptError> {
    if !presentlib_ir::security::allows_scripts() {
        return Ok(nodes.to_vec());
    }
    let mut components: HashMap<String, RawElement> = HashMap::new();
    let mut preloaded_scripts = Vec::new();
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

    let timed_out = Arc::new(AtomicBool::new(false));
    let runtime = build_runtime(&timed_out)?;
    let context = Context::full(&runtime).map_err(js_err)?;
    install_prelude(&context, base_dir, &timed_out, extensions)?;

    // Pass 1: collect deck-local <script> blocks and <component> definitions (overriding stdlib)
    let mut scripts = preloaded_scripts;
    collect_scripts_and_components(nodes, base_dir, &mut scripts, &mut components)?;
    run_scripts(&context, &scripts, &timed_out)?;

    // Pass 2: recursively expand p-for, p-if, <component>, and {{ expr }}
    let empty_scope = HashMap::new();
    context.with(|ctx| {
        let limits = presentlib_ir::security::limits();
        let expander = Expander {
            ctx: &ctx,
            timed_out: &timed_out,
            components: &components,
            depth: std::cell::Cell::new(0),
            remaining: std::cell::Cell::new(limits.template_nodes),
            remaining_bytes: std::cell::Cell::new(limits.input_bytes),
        };
        expander.expand_nodes(nodes, &empty_scope, None)
    })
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
            source_file: None,
        })
    }

    #[test]
    fn recursive_components_and_oversized_arrays_fail_cleanly() {
        let recursive = vec![
            el(
                "component",
                &[("name", "recur")],
                vec![el("recur", &[], vec![])],
            ),
            el("recur", &[], vec![]),
        ];
        assert!(matches!(
            expand_dom(&recursive, None),
            Err(ScriptError::ExpansionLimit(_))
        ));
        let array = vec![el("box", &[("p-for", "x in Array(501).fill(0)")], vec![])];
        assert!(matches!(
            expand_dom(&array, None),
            Err(ScriptError::ExpansionLimit(_))
        ));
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
    fn keeps_layout_slot_outside_components() {
        let dom = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text("export const n = 1;".into())],
            ),
            el(
                "layout",
                &[("name", "band")],
                vec![el("slot", &[("flex", "2")], vec![])],
            ),
        ];

        let out = expand_dom(&dom, None).unwrap();
        assert_eq!(out.len(), 1);
        let RawNode::Element(layout) = &out[0] else {
            panic!("expected layout element");
        };
        assert_eq!(layout.tag, "layout");
        assert_eq!(layout.children.len(), 1);
        let RawNode::Element(slot) = &layout.children[0] else {
            panic!("expected slot element");
        };
        assert_eq!(slot.tag, "slot");
        assert_eq!(slot.attrs.get("flex").map(String::as_str), Some("2"));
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
