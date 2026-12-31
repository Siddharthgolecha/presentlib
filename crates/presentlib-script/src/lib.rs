//! Sandboxed embedded QuickJS (`rquickjs`) runtime and declarative template expander
//! (`<script>`, `<component>` with `<slot />`, `p-for`, `p-if`, `{{ expr }}`, `loadJSON`, `loadCSV`).
//!
//! The public entry points live here; `runtime` owns the sandbox, `sources` finds scripts and
//! components in the DOM, and `expander` rewrites the DOM.

mod expander;
mod extensions;
pub use extensions::{ExtensionContext, ExtensionRegistry, register_review_extensions};
mod modules;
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
    #[error(
        "Unsupported p-for input type '{0}' (expected an array, plain object, or nonnegative integer)"
    )]
    UnsupportedForInput(String),
    #[error("Duplicate component prop name '{0}'")]
    DuplicateComponentProp(String),
}

impl ScriptError {
    fn at_element(self, element: &RawElement) -> Self {
        let Self::Js(message) = self else { return self };
        if has_source_location(&message) {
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

    fn at_component_use(self, element: &RawElement) -> Self {
        let Self::Js(message) = self else { return self };
        let file = element
            .source_file
            .as_deref()
            .map_or_else(|| "<deck>".to_owned(), |path| path.display().to_string());
        let use_site = format!("{file}:{}:{}", element.span.line, element.span.col);
        if has_source_location(&message) {
            Self::Js(format!("{message} (component use at {use_site})"))
        } else {
            Self::Js(format!("element at {use_site}: {message}"))
        }
    }
}

fn has_source_location(message: &str) -> bool {
    message.starts_with("element at ")
        || message.starts_with("source at ")
        || message.starts_with("script at ")
}

/// Quick check to avoid spinning up QuickJS when a deck is purely static primitives.
pub fn needs_expansion(nodes: &[RawNode], known_components: &[&str]) -> bool {
    for n in nodes {
        match n {
            RawNode::Text(t) | RawNode::LocatedText { text: t, .. } => {
                if t.contains("{{") && t.contains("}}") {
                    return true;
                }
            }
            RawNode::Element(el) => {
                if el.is_json_data_block() {
                    continue;
                }
                if el.tag == "script"
                    || matches!(el.tag.as_str(), "component" | "template")
                    || known_components.iter().any(|c| *c == el.tag)
                {
                    return true;
                }
                if el.attrs.contains_key("p-for")
                    || el.attrs.contains_key("p-if")
                    || el.attrs.contains_key("p-else-if")
                    || el.attrs.contains_key("p-else")
                    || el.attrs.contains_key("p-style-vars")
                    || el.attrs.keys().any(|name| name.starts_with("bind:"))
                {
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
    let mut data = HashMap::new();
    collect_scripts_and_components(
        preloaded_components,
        base_dir,
        &mut preloaded_scripts,
        &mut components,
        &mut data,
    )?;

    let known_names: Vec<&str> = components.keys().map(|s| s.as_str()).collect();
    if !needs_expansion(nodes, &known_names) {
        return Ok(nodes.to_vec());
    }

    // Pass 1: collect deck-local <script> blocks and <component> definitions (overriding stdlib)
    let mut scripts = preloaded_scripts;
    collect_scripts_and_components(nodes, base_dir, &mut scripts, &mut components, &mut data)?;
    let timed_out = Arc::new(AtomicBool::new(false));
    let runtime = build_runtime(&timed_out)?;
    let context = Context::full(&runtime).map_err(js_err)?;
    install_prelude(&context, base_dir, &timed_out, extensions, data)?;
    if scripts.iter().any(|source| source.module) {
        modules::install_module_loader(&runtime, base_dir);
    }
    run_scripts(&context, &scripts, &timed_out)?;

    // Pass 2: recursively expand p-for, p-if, <component>, and {{ expr }}
    context.with(|ctx| {
        let empty_scope = HashMap::new();
        let limits = presentlib_ir::security::limits();
        let expander = Expander {
            ctx: &ctx,
            timed_out: &timed_out,
            components: &components,
            depth: std::cell::Cell::new(0),
            inside_slide: std::cell::Cell::new(false),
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
    fn legacy_exports_do_not_rewrite_script_literals() {
        let input = "const literal = `start\r\nexport const untouched = 'literal';\nend`;\n/*\nexport const comment = 5;\n*/\nexport const suffix = 'live';";
        let dom = [
            el("script", &[], vec![RawNode::Text(input.into())]),
            RawNode::Text("{{ literal }} / {{ suffix }}".into()),
        ];
        let expanded = expand_dom(&dom, None).unwrap();
        assert!(
            matches!(&expanded[..], [RawNode::Text(value)] if value == "start\nexport const untouched = 'literal';\nend / live")
        );
    }

    #[test]
    fn inline_json_is_inert_and_read_by_id() {
        let block = el(
            "script",
            &[
                ("type", "application/json; charset=utf-8"),
                ("id", "metrics"),
            ],
            vec![RawNode::Text(
                r#"{"quoted key":{"value":"{{ untouched }}"}}"#.into(),
            )],
        );
        assert!(!needs_expansion(std::slice::from_ref(&block), &[]));
        let output = expand_dom(
            &[
                block.clone(),
                RawNode::Text(r#"{{ loadJSONBlock('metrics')['quoted key'].value }}"#.into()),
            ],
            None,
        )
        .unwrap();
        assert!(matches!(&output[..], [RawNode::Text(value)] if value == "{{ untouched }}"));
        let err = expand_dom(
            &[block.clone(), block, RawNode::Text("{{ 1 }}".into())],
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("duplicate JSON data block"));
        let invalid = el_at(
            "script",
            &[("type", "application/json"), ("id", "broken")],
            vec![RawNode::Text("not JSON".into())],
            "deck.html",
            4,
            2,
        );
        let output = expand_dom(&[invalid.clone(), RawNode::Text("{{ 1 }}".into())], None);
        assert!(output.is_ok());
        let err = expand_dom(
            &[
                invalid,
                RawNode::Text("{{ loadJSONBlock('broken') }}".into()),
            ],
            None,
        )
        .unwrap_err()
        .to_string();
        assert!(
            err.contains("JSON data block 'broken' at deck.html:4:2"),
            "{err}"
        );
    }

    fn el_at(
        tag: &str,
        attrs: &[(&str, &str)],
        children: Vec<RawNode>,
        file: &str,
        line: usize,
        col: usize,
    ) -> RawNode {
        let mut node = el(tag, attrs, children);
        let RawNode::Element(element) = &mut node else {
            unreachable!()
        };
        element.source_file = Some(file.into());
        element.span = SourceSpan { line, col };
        node
    }

    #[test]
    fn imports_project_modules_and_publishes_only_entry_exports() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/guide/05-data-driven-decks/modules");
        let nodes = [
            el("script", &[("type", "module"), ("src", "scripts/summary.js")], vec![]),
            el("script", &[("type", "module"), ("src", "./scripts/summary.js")], vec![]),
            el("script", &[("type", "module")], vec![RawNode::Text(
                "import { total as initial } from './scripts/summary.js';
                  export let count = initial;
                  export function increase() { count++; return count; }".into(),
            )]),
            el("script", &[], vec![RawNode::Text("const classic = 'classic';".into())]),
            RawNode::Text(
                "{{ moduleExports.default }} / {{ total }} / {{ increase() }} / {{ count }} / {{ typeof rows }} / {{ classic }}".into(),
            ),
        ];
        let expanded = expand_dom(&nodes, Some(&base)).unwrap();
        assert!(matches!(
            expanded.as_slice(),
            [RawNode::Text(text)] if text == "Library visits by branch / 2180 / 2181 / 2181 / undefined / classic"
        ));
    }

    #[test]
    fn namespaced_modules_keep_live_exports_without_claiming_globals() {
        let nodes = [
            el("script", &[], vec![RawNode::Text("const total = 99;".into())]),
            el("script", &[("type", "module"), ("namespace", "sales")], vec![RawNode::Text(
                "export default 'sales'; export let total = 2; export function next() { return ++total; }".into(),
            )]),
            el("script", &[("type", "module"), ("namespace", "costs")], vec![RawNode::Text(
                "export default 'costs'; export const total = 4;".into(),
            )]),
            RawNode::Text("{{ moduleExports.sales.default }} {{ moduleExports.costs.default }} {{ moduleExports.sales.next() }} {{ moduleExports.sales.total }} {{ moduleExports.costs.total }} {{ total }}".into()),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        assert!(
            matches!(expanded.as_slice(), [RawNode::Text(text)] if text == "sales costs 3 3 4 99")
        );
    }

    #[test]
    fn rejects_duplicate_module_namespaces() {
        let module = el(
            "script",
            &[("type", "module"), ("namespace", "sales")],
            vec![RawNode::Text("export default 'sales';".into())],
        );
        let nodes = [module.clone(), module];
        let error = expand_dom(&nodes, None).unwrap_err().to_string();
        assert!(
            error.contains("Duplicate deck module namespace: sales"),
            "{error}"
        );
    }

    #[test]
    fn rejects_module_exports_that_shadow_classic_lexical_bindings() {
        let nodes = [
            el(
                "script",
                &[],
                vec![RawNode::Text("const total = 12;".into())],
            ),
            el(
                "script",
                &[("type", "module")],
                vec![RawNode::Text("export const total = 34;".into())],
            ),
            el("p", &[], vec![RawNode::Text("{{ total }}".into())]),
        ];

        let error = expand_dom(&nodes, None).unwrap_err().to_string();
        assert!(
            error.contains("Duplicate deck module export: total"),
            "{error}"
        );
    }

    #[test]
    fn allows_reserved_word_module_export_aliases_through_namespace() {
        let nodes = [
            el(
                "script",
                &[("type", "module")],
                vec![RawNode::Text(
                    "const value = 1; export { value as class };".into(),
                )],
            ),
            el(
                "p",
                &[],
                vec![RawNode::Text("{{ moduleExports.class }}".into())],
            ),
        ];

        let expanded = expand_dom(&nodes, None).unwrap();
        assert!(matches!(
            expanded.as_slice(),
            [RawNode::Element(el)] if matches!(el.children.as_slice(), [RawNode::Text(text)] if text == "1")
        ));
    }

    #[test]
    fn rejects_classic_lexicals_that_shadow_prior_module_exports() {
        let nodes = [
            el(
                "script",
                &[("type", "module")],
                vec![RawNode::Text("export const total = 34;".into())],
            ),
            el(
                "script",
                &[],
                vec![RawNode::Text("const total = 12;".into())],
            ),
        ];

        let error = expand_dom(&nodes, None).unwrap_err().to_string();
        assert!(error.contains("redeclaration of 'total'"), "{error}");
    }

    #[test]
    fn rejects_nonproject_module_specifiers_with_entry_location() {
        for specifier in ["../outside.js", "package", "https://example.test/script.js"] {
            let nodes = [el(
                "script",
                &[("type", "module")],
                vec![RawNode::Text(format!("import {specifier:?};"))],
            )];
            let error = expand_dom(&nodes, None).unwrap_err().to_string();
            assert!(error.contains("<deck>:"), "{error}");
            assert!(error.contains(specifier), "{error}");
            assert!(error.contains("inside the project"), "{error}");
        }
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
        for expression in ["x in Array(5001).fill(0)", "x in Array(2147483648)"] {
            let array = vec![el("box", &[("p-for", expression)], vec![])];
            assert!(matches!(
                expand_dom(&array, None),
                Err(ScriptError::ExpansionLimit(_))
            ));
        }
        let object = vec![el(
            "box",
            &[(
                "p-for",
                "(value, key) in Object.fromEntries(Array.from({ length: 5001 }, (_, i) => [String(i), i]))",
            )],
            vec![],
        )];
        assert!(matches!(
            expand_dom(&object, None),
            Err(ScriptError::ExpansionLimit("p-for object length"))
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
    fn adjacent_else_if_chain_is_lazy_and_uses_loop_scope() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const items = ['first', 'middle', 'last']; let touched = 0; function shouldNotRun() { touched++; return false; }".into(),
                )],
            ),
            el(
                "section",
                &[],
                vec![
                    el("p", &[("p-for", "item in items")], vec![
                        el("i", &[("p-if", "item === 'first'")], vec![RawNode::Text("first".into())]),
                        RawNode::Text(" \n  ".into()),
                        el("i", &[("p-else-if", "item === 'middle'")], vec![RawNode::Text("{{ item }}".into())]),
                        RawNode::Text("\n".into()),
                        el("i", &[("p-else-if", "shouldNotRun()")], vec![RawNode::Text("wrong".into())]),
                        RawNode::Text("\n".into()),
                        el("b", &[("p-else", "")], vec![RawNode::Text("fallback".into())]),
                    ])
                ],
            ),
            RawNode::Text("{{ touched }}".into()),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(text.contains("first"), "{text}");
        assert!(text.contains("middle"), "{text}");
        assert!(text.contains("fallback"), "{text}");
        assert!(text.contains("Text(\"1\")"), "{text}");
        assert!(!text.contains("wrong"), "{text}");
        assert!(!text.contains("p-else-if"), "{text}");
    }

    #[test]
    fn p_for_conditional_branch_orders_with_else_if_and_keeps_loop_bindings_local() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const rows = [{ name: 'A', show: true }, { name: 'B', show: false }];".into(),
                )],
            ),
            el(
                "section",
                &[],
                vec![
                    el(
                        "p",
                        &[("p-if", "row.show"), ("p-for", "row in rows")],
                        vec![RawNode::Text("{{ row.name }}".into())],
                    ),
                    el(
                        "p",
                        &[("p-else", "")],
                        vec![RawNode::Text("fallback".into())],
                    ),
                    el("p", &[], vec![RawNode::Text("{{ typeof row }}".into())]),
                ],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(text.contains("A") && !text.contains("B"), "{text}");
        assert!(text.contains("fallback"), "{text}");
        assert!(text.contains("undefined"), "loop variable leaked: {text}");
    }

    #[test]
    fn conditional_branch_with_own_p_for_uses_its_own_loop_scope() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const rows = [{ show: false }]; const fallback = [{ name: 'X' }, { name: 'Y' }];".into(),
                )],
            ),
            el(
                "p",
                &[("p-if", "primaryRow.show"), ("p-for", "primaryRow in rows")],
                vec![RawNode::Text("primary".into())],
            ),
            el(
                "p",
                &[("p-else", ""), ("p-for", "(other, idx) in fallback")],
                vec![RawNode::Text("{{ other.name }}-{{ idx }}".into())],
            ),
            el("p", &[], vec![RawNode::Text("{{ typeof other }}".into())]),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(text.contains("X-0") && text.contains("Y-1"), "{text}");
        assert!(
            text.contains("undefined"),
            "branch loop variable leaked: {text}"
        );
    }

    #[test]
    fn else_if_with_own_loop_binds_before_condition_and_filters_emitted_values() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const primary = [{ show: false }]; const alternatives = [{ name: 'A', show: false }, { name: 'B', show: true }, { name: 'C', show: true }];".into(),
                )],
            ),
            el(
                "p",
                &[("p-if", "row.show"), ("p-for", "row in primary")],
                vec![RawNode::Text("primary".into())],
            ),
            el(
                "p",
                &[
                    ("p-else-if", "choice.show && index > 0"),
                    ("p-for", "(choice, index) in alternatives"),
                ],
                vec![RawNode::Text("{{ choice.name }}-{{ index }}".into())],
            ),
            el("p", &[], vec![RawNode::Text("{{ typeof choice }}".into())]),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(!text.contains("A-0"), "{text}");
        assert!(text.contains("B-1") && text.contains("C-2"), "{text}");
        assert!(text.contains("undefined"), "branch variable leaked: {text}");
    }

    #[test]
    fn else_if_with_own_loop_uses_enclosing_loop_scope() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const rows = [{ id: 'one' }, { id: 'two' }]; const alternatives = [{ owner: 'one', name: 'A' }, { owner: 'two', name: 'B' }];".into(),
                )],
            ),
            el(
                "section",
                &[("p-for", "row in rows")],
                vec![
                    el(
                        "p",
                        &[("p-if", "false")],
                        vec![RawNode::Text("primary".into())],
                    ),
                    el(
                        "p",
                        &[
                            ("p-else-if", "choice.owner === row.id"),
                            ("p-for", "choice in alternatives"),
                        ],
                        vec![RawNode::Text("{{ row.id }}-{{ choice.name }}".into())],
                    ),
                ],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(text.contains("one-A") && text.contains("two-B"), "{text}");
        assert!(!text.contains("one-B") && !text.contains("two-A"), "{text}");
    }

    #[test]
    fn secondary_conditional_p_for_expands_all_items_in_branch_scope() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const primary = [{ show: false }]; const alternatives = ['A', 'B'];".into(),
                )],
            ),
            el(
                "p",
                &[("p-if", "row.show"), ("p-for", "row in primary")],
                vec![RawNode::Text("primary".into())],
            ),
            el(
                "p",
                &[("p-else", ""), ("p-for", "(choice, index) in alternatives")],
                vec![RawNode::Text("{{ choice }}{{ index }}".into())],
            ),
            el("p", &[], vec![RawNode::Text("{{ typeof choice }}".into())]),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let text = format!("{expanded:?}");
        assert!(text.contains("A0") && text.contains("B1"), "{text}");
        assert!(text.contains("undefined"), "branch variable leaked: {text}");
    }

    #[test]
    fn orphan_else_if_and_else_are_rejected() {
        for branch in [
            el("p", &[("p-else-if", "ready")], vec![]),
            el("p", &[("p-else", "")], vec![]),
        ] {
            let error = expand_dom(&[branch], None).unwrap_err().to_string();
            assert!(error.contains("orphan"), "{error}");
        }
    }

    #[test]
    fn csv_preserves_selected_identifiers_multiline_escaped_quotes_and_crlf() {
        let base = std::env::temp_dir().join(format!("presentlib-csv-{}", std::process::id()));
        std::fs::create_dir_all(base.join("data")).unwrap();
        std::fs::write(
            base.join("data/records.csv"),
            b"account_id,amount,note\r\n00001234567890123456,42,\"first line\r\nsecond line with \"\"quotes\"\"\"\r\n",
        )
        .unwrap();
        let nodes = [
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const row = loadCSV('data/records.csv', { strings: ['account_id'] })[0]; const result = typeof row.account_id + '|' + row.account_id + '|' + typeof row.amount + '|' + row.amount + '|' + row.note;".into(),
                )],
            ),
            RawNode::Text("{{ result }}".into()),
        ];
        let expanded = expand_dom(&nodes, Some(&base)).unwrap();
        let RawNode::Text(result) = &expanded[0] else {
            panic!("expected result text")
        };
        assert_eq!(
            result,
            "string|00001234567890123456|number|42|first line\r\nsecond line with \"quotes\""
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn csv_reports_duplicate_headers_and_malformed_record_location() {
        let base =
            std::env::temp_dir().join(format!("presentlib-csv-errors-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("duplicate.csv"), b"id,name,id\n1,a,2\n").unwrap();
        std::fs::write(base.join("malformed.csv"), b"id,note\n1,\"open\nquote\n").unwrap();
        for (path, expected) in [
            ("duplicate.csv", "duplicate.csv"),
            ("malformed.csv", "malformed.csv record 2"),
        ] {
            let nodes = [el(
                "script",
                &[],
                vec![RawNode::Text(format!("loadCSV('{path}');"))],
            )];
            let error = expand_dom(&nodes, Some(&base)).unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
            if path == "duplicate.csv" {
                assert!(error.contains("header 'id'"), "{error}");
                assert!(error.contains("columns 1 and 3"), "{error}");
            }
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn csv_rejects_unknown_string_selectors_and_extra_fields_but_keeps_short_rows() {
        let base =
            std::env::temp_dir().join(format!("presentlib-csv-shape-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(base.join("good.csv"), b"id,name\n1\n").unwrap();
        std::fs::write(base.join("extra.csv"), b"id,name\n1,a,extra\n").unwrap();
        for (js, expected) in [
            (
                "loadCSV('good.csv', { strings: ['idd'] });",
                "strings selector 'idd'",
            ),
            ("loadCSV('extra.csv');", "extra.csv record 2"),
        ] {
            let error = expand_dom(
                &[el("script", &[], vec![RawNode::Text(js.into())])],
                Some(&base),
            )
            .unwrap_err()
            .to_string();
            assert!(error.contains(expected), "{error}");
        }
        let nodes = [
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const value = loadCSV('good.csv')[0].name;".into(),
                )],
            ),
            RawNode::Text("{{ value }}".into()),
        ];
        let expanded = expand_dom(&nodes, Some(&base)).unwrap();
        assert!(format!("{expanded:?}").contains("Text(\"\")"));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn component_expression_error_keeps_definition_source_and_use_site() {
        let nodes = [
            el_at(
                "component",
                &[("name", "card")],
                vec![el_at(
                    "p",
                    &[],
                    vec![RawNode::Text("{{ missing.value }}".into())],
                    "components/card.html",
                    8,
                    5,
                )],
                "components/card.html",
                2,
                1,
            ),
            el_at("card", &[], vec![], "slides/deck.html", 20, 7),
        ];
        let error = expand_dom(&nodes, None).unwrap_err().to_string();
        assert!(error.contains("components/card.html:8:5"), "{error}");
        assert!(error.contains("slides/deck.html:20:7"), "{error}");
    }

    #[test]
    fn nested_module_runtime_error_reports_the_imported_file_and_line() {
        let base =
            std::env::temp_dir().join(format!("presentlib-module-error-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(
            base.join("main.mjs"),
            "import { nested } from './nested.mjs';\nexport const result = nested();\n",
        )
        .unwrap();
        std::fs::write(
            base.join("nested.mjs"),
            "export function nested() {\n  const value = 1;\n  return missing.value;\n}\n",
        )
        .unwrap();
        let nodes = [el(
            "script",
            &[("type", "module"), ("src", "main.mjs")],
            vec![],
        )];
        let error = expand_dom(&nodes, Some(&base)).unwrap_err().to_string();
        assert!(error.contains("nested.mjs:3:"), "{error}");
        assert!(error.contains("missing is not defined"), "{error}");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn inline_script_error_maps_back_to_original_deck_line_and_column() {
        let node = el_at(
            "script",
            &[],
            vec![RawNode::Text("\nconst safe = 1;\nmissing.value;".into())],
            "slides/deck.html",
            4,
            3,
        );
        let error = expand_dom(&[node], None).unwrap_err().to_string();
        assert!(error.contains("slides/deck.html:6:"), "{error}");
        assert!(error.contains("missing is not defined"), "{error}");
    }

    #[test]
    fn inline_module_error_maps_generated_name_to_html_source_location() {
        let node = el_at(
            "script",
            &[("type", "module")],
            vec![RawNode::Text(
                "\n  export const value = missing.value;".into(),
            )],
            "slides/module.html",
            10,
            3,
        );
        let error = expand_dom(&[node], None).unwrap_err().to_string();
        assert!(error.contains("slides/module.html:11:"), "{error}");
        assert!(error.contains("slides/module.html:11:24:"), "{error}");
        assert!(!error.contains("#presentlib-inline"), "{error}");
    }

    #[test]
    fn loop_items_keep_methods_and_identity() {
        let dom = vec![
            el("script", &[], vec![RawNode::Text(
                "const first = { n: 2, double() { return this.n * 2; } }; const items = [first];".into()
            )]),
            el("p", &[("p-for", "item in items")], vec![RawNode::Text(
                "{{ item.double() }} {{ item === first }}".into()
            )]),
        ];
        let result = expand_dom(&dom, None).unwrap();
        let [RawNode::Element(item)] = result.as_slice() else {
            panic!("expected one paragraph");
        };
        assert!(matches!(item.children.as_slice(), [RawNode::Text(text)] if text == "4 true"));
    }

    #[test]
    fn p_for_iterates_plain_objects_in_own_enumerable_key_order() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const items = { b: 'bee', 10: 'ten', 2: 'two', a: 'aye' }; Object.defineProperty(items, 'hidden', { value: 'no', enumerable: false }); Object.defineProperty(Object.prototype, 'inherited', { value: 'no', configurable: true }); items[Symbol('key')] = 'no';".into(),
                )],
            ),
            el(
                "p",
                &[("p-for", "(value, key) in items")],
                vec![RawNode::Text("{{ key }}={{ value }}".into())],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let rows = expanded
            .iter()
            .filter_map(|node| match node {
                RawNode::Element(element) => match element.children.as_slice() {
                    [RawNode::Text(text)] => Some(text.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(rows, ["2=two", "10=ten", "b=bee", "a=aye"]);
    }

    #[test]
    fn p_for_keeps_array_and_count_inputs_and_rejects_unsupported_inputs() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text("const items = ['a', 'b'];".into())],
            ),
            el(
                "i",
                &[("p-for", "(item, index) in items")],
                vec![RawNode::Text("{{ index }}={{ item }}".into())],
            ),
            el(
                "b",
                &[("p-for", "n in 2")],
                vec![RawNode::Text("{{ n }}".into())],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let values = expanded
            .iter()
            .filter_map(|node| match node {
                RawNode::Element(element) => match element.children.as_slice() {
                    [RawNode::Text(text)] => Some(text.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(values, ["0=a", "1=b", "0", "1"]);

        for expression in [
            "item in 'text'",
            "item in null",
            "item in true",
            "item in new Date()",
        ] {
            let nodes = vec![el("p", &[("p-for", expression)], vec![])];
            assert!(
                matches!(
                    expand_dom(&nodes, None),
                    Err(ScriptError::UnsupportedForInput(_))
                ),
                "{expression}"
            );
        }
    }

    #[test]
    fn typed_component_bindings_preserve_javascript_values_and_identity() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const original = { answer: 42 }; const enabled = false; const special = { safe: true };".into(),
                )],
            ),
            el(
                "component",
                &[("name", "card")],
                vec![el(
                    "p",
                    &[],
                    vec![RawNode::Text(
                        "{{ props.object === original }}|{{ object === original }}|{{ props.count === 2 }}|{{ props.enabled === false }}|{{ Object.prototype.hasOwnProperty.call(props, '__proto__') && props.__proto__ === special }}".into(),
                    )],
                )],
            ),
            el(
                "card",
                &[
                    ("bind:object", "{{ original }}"),
                    ("bind:count", "{{ 2 }}"),
                    ("bind:enabled", "{{ enabled }}"),
                    ("bind:__proto__", "{{ special }}"),
                ],
                vec![],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        let RawNode::Element(card) = &expanded[0] else {
            panic!("expected component root");
        };
        assert!(
            matches!(card.children.as_slice(), [RawNode::Text(text)] if text == "true|true|true|true|true")
        );
    }

    #[test]
    fn component_bindings_reject_duplicate_normalized_prop_names() {
        let nodes = vec![
            el("component", &[("name", "card")], vec![el("p", &[], vec![])]),
            el(
                "card",
                &[("bind:some-prop", "{{ 1 }}"), ("bind:some_prop", "{{ 2 }}")],
                vec![],
            ),
        ];
        assert!(matches!(
            expand_dom(&nodes, None),
            Err(ScriptError::DuplicateComponentProp(name)) if name == "some_prop"
        ));

        let nodes = vec![
            el("component", &[("name", "card")], vec![el("p", &[], vec![])]),
            el(
                "card",
                &[("value", "plain"), ("bind:value", "{{ 2 }}")],
                vec![],
            ),
        ];
        assert!(matches!(
            expand_dom(&nodes, None),
            Err(ScriptError::DuplicateComponentProp(name)) if name == "value"
        ));
    }

    #[test]
    fn p_style_vars_adds_only_safe_scalar_custom_properties() {
        let nodes = vec![
            el(
                "script",
                &[],
                vec![RawNode::Text(
                    "const vars = { '--accent': '#ff0000', '--gap': 12, '--enabled': true, 'not valid': 'ignored' };".into(),
                )],
            ),
            el(
                "style",
                &[],
                vec![RawNode::Text(".title { color: {{ vars.accent }} }".into())],
            ),
            el(
                "p",
                &[
                    ("style", "color: var(--accent)"),
                    ("p-style-vars", "{{ vars }}"),
                ],
                vec![],
            ),
        ];
        let expanded = expand_dom(&nodes, None).unwrap();
        assert!(matches!(
            expanded.first(),
            Some(RawNode::Element(element)) if element.tag == "style" && matches!(element.children.as_slice(), [RawNode::Text(text)] if text == ".title { color: {{ vars.accent }} }")
        ));
        let RawNode::Element(element) = &expanded[1] else {
            panic!("expected element");
        };
        assert_eq!(
            element.attrs.get("style").map(String::as_str),
            Some("color: var(--accent); --accent: #ff0000; --gap: 12; --enabled: true")
        );
        assert!(!element.attrs["style"].contains("not valid"));
    }

    #[test]
    fn p_style_vars_rejects_collisions_injection_and_non_scalar_values() {
        for (style, expression, expected) in [
            (
                "--accent: blue",
                "({ '--accent': 'red' })",
                "collides with an authored inline style",
            ),
            (
                "",
                "({ '--accent': 'red; --other: blue' })",
                "one safe CSS declaration value",
            ),
            (
                "",
                "({ '--accent': { value: 'red' } })",
                "values must be strings, finite numbers, or booleans",
            ),
        ] {
            let nodes = vec![el(
                "p",
                &[
                    ("style", style),
                    ("p-style-vars", &format!("{{{{ {expression} }}}}")),
                ],
                vec![],
            )];
            let error = expand_dom(&nodes, None).unwrap_err().to_string();
            assert!(error.contains(expected), "{error}");
        }

        let component_collision = vec![
            el(
                "component",
                &[("name", "card")],
                vec![el("p", &[("style", "--accent: blue")], vec![])],
            ),
            el(
                "card",
                &[("p-style-vars", "{{ { '--accent': 'red' } }}")],
                vec![],
            ),
        ];
        let error = expand_dom(&component_collision, None)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(
                "collides with an authored inline style declaration on the component root"
            ),
            "{error}"
        );
    }

    #[test]
    fn motion_helpers_build_with_previous_steps_and_slide_lengths() {
        let script = r#"
          const m = presentlib.motion;
          const narration = m.track(["one two", "three"], { leadMs: 500 });
          let late = "";
          try { m.life(0, 100); } catch (e) { late = e.name; }
          export const out = [
            JSON.stringify(m.enter(100)),
            m.leave(0, "float-in")[0].effect,
            m.end(m.life(0, 1000), m.loop("emphasis-pulse", 0, 300, 4), m.loop("emphasis-spin", 0, 9000, "slide-end")),
            m.end(m.enter(0), 1700),
            [narration.items[0].start, narration.items[0].end, narration.cue(1), narration.endMs].join(","),
            narration.items.map((c) => c.seq.length).join(","),
            m.motionPath([[10, 10], [40, 10]], { curve: false }),
            m.svgPath([[5, 5], [35, 5]], { curve: false, origin: [5, 0] }),
            m.shift(m.enter(100), 50)[0].delayMs,
            late,
            Object.isFrozen(m) && typeof __presentlib_motion === "undefined",
          ].join("|");
        "#;
        let dom = vec![
            el("script", &[], vec![RawNode::Text(script.into())]),
            el("p", &[], vec![RawNode::Text("{{ out }}".into())]),
        ];
        let out = expand_dom(&dom, None).unwrap();
        let RawNode::Element(p) = &out[0] else {
            panic!("expected element");
        };
        let RawNode::Text(text) = &p.children[0] else {
            panic!("expected text");
        };
        assert_eq!(
            *text,
            r#"[{"effect":"entrance-fade","trigger":"with-previous","delayMs":100,"durationMs":500}]"#
                .to_owned()
                + "|exit-float-out|1500|1700|500,3500,3500,6500|2,1|M 0 0 L 40 0|M 0 5 L 30 5|150|RangeError|true"
        );
    }

    #[test]
    fn sankey_lays_out_columns_ribbons_and_the_pour() {
        let script = r##"
          const f = presentlib.sankey({
            nodes: [{ id: "a", color: "#111111" }, { id: "b", gap: 4 }, { id: "c" }, { id: "d" }, { id: "e", align: "c", gap: 30 }],
            links: [{ from: "a", to: "c", value: 10 }, { from: "b", to: "c", value: 20 },
                    { from: "c", to: "d", value: 15, color: "#222222", opacity: 0.5 }, { from: "c", to: "e", value: 15 }],
            x: 100, width: 210, top: 50, scale: 2,
          });
          const fit = presentlib.sankey({ nodes: [{ id: "a" }, { id: "b" }, { id: "c" }],
            links: [{ from: "a", to: "c", value: 10 }, { from: "b", to: "c", value: 30 }], columns: [0, 100], height: 100, pour: false });
          const error = (spec) => { try { presentlib.sankey(spec); return "none"; } catch (e) { return e.name + ": " + e.message; } };
          export const out = [
            f.nodes.map((n) => n.column).join(","),
            f.nodes.map((n) => n.y).join(","),
            f.ribbons.map((r) => r.y + "/" + r.h).join(","),
            f.ribbons[1].d,
            f.ribbons[0].svg,
            f.ribbons[2].svg,
            f.ribbons.map((r) => r.at).join(","),
            ["a", "c", "d", "e"].map(f.at).join(","),
            f.done,
            f.columns.join(","),
            JSON.stringify(f.node("c").seq),
            JSON.stringify(f.node("c").railSeq),
            JSON.stringify(f.ribbons[0].seq),
            fit.scale + " " + JSON.stringify(fit.ribbons[0].seq),
            error({ nodes: [{ id: "a" }], links: [{ from: "a", to: "z", value: 1 }], columns: [0] }),
            error({ nodes: [{ id: "a", column: 1 }, { id: "b", column: 0 }], links: [{ from: "a", to: "b", value: 1 }], columns: [0, 1], scale: 1 }),
            error({ nodes: [{ id: "a" }, { id: "b" }], links: [{ from: "a", to: "b", value: 1 }, { from: "b", to: "a", value: 1 }], columns: [0, 1], scale: 1 }),
            Object.isFrozen(presentlib.sankey) && typeof __presentlib_sankey === "undefined",
          ].join("|");
        "##;
        let dom = vec![
            el("script", &[], vec![RawNode::Text(script.into())]),
            el("p", &[], vec![RawNode::Text("{{ out }}".into())]),
        ];
        let out = expand_dom(&dom, None).unwrap();
        let RawNode::Element(p) = &out[0] else {
            panic!("expected element");
        };
        let RawNode::Text(text) = &p.children[0] else {
            panic!("expected text");
        };
        let expected = [
            "0,0,1,2,2",
            "50,74,50,50,80",
            "50/20,70/44,50/30,80/30",
            "M110 74C155 74 155 70 200 70L200 110C155 110 155 114 110 114Z",
            r##"<path d="M110 50C155 50 155 50 200 50L200 70C155 70 155 70 110 70Z" fill="#111111" fill-opacity="0.35"/>"##,
            r##"<path d="M210 50C255 50 255 50 300 50L300 80C255 80 255 80 210 80Z" fill="#222222" fill-opacity="0.5"/>"##,
            "450,520,930,1000",
            "150,930,1410,1480",
            "1730",
            "100,200,300",
            r#"[{"effect":"entrance-wipe","trigger":"with-previous","delayMs":930,"durationMs":250,"direction":"top"}]"#,
            r#"[{"effect":"entrance-fade","trigger":"with-previous","delayMs":210,"durationMs":300}]"#,
            r#"[{"effect":"entrance-wipe","trigger":"with-previous","delayMs":450,"durationMs":600,"direction":"left","options":{"smoothEnd":60}}]"#,
            "2.35 []",
            r#"RangeError: sankey(): link 0 goes to unknown node "z""#,
            r#"RangeError: sankey(): link "a" to "b" must go to a later column"#,
            r#"RangeError: sankey(): the links into "a" form a loop"#,
            "true",
        ]
        .join("|");
        assert_eq!(*text, expected);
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
