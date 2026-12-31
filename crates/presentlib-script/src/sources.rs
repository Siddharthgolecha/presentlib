//! Locating script and component sources in a raw DOM, with sandboxed path resolution.

use std::collections::HashMap;
use std::path::{Component, Path};

use presentlib_ir::{RawElement, RawNode};

use crate::ScriptError;

pub(crate) fn read_script_asset(rel: &str, base_dir: Option<&Path>) -> Result<String, ScriptError> {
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
    presentlib_ir::security::read_asset(base_dir, p)
        .and_then(|(path, bytes)| presentlib_ir::security::asset_text(&path, bytes))
        .map_err(|error| ScriptError::Io {
            path: rel.to_string(),
            message: error.to_string(),
        })
}

/// Source of a `<script>`: the file named by `src`, else its inline text (`None` when blank).
fn script_source(el: &RawElement, base_dir: Option<&Path>) -> Result<Option<String>, ScriptError> {
    if let Some(src_attr) = el.attrs.get("src") {
        return read_script_asset(src_attr, base_dir).map(Some);
    }
    let inline: String = el
        .children
        .iter()
        .filter_map(|child| match child {
            RawNode::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    Ok((!inline.trim().is_empty()).then_some(inline))
}

pub(crate) struct ScriptSource {
    pub text: String,
    pub origin: String,
    pub source_name: String,
    pub fallback_location: String,
    pub line_offset: usize,
    pub module: bool,
    pub namespace: Option<String>,
    pub path: Option<String>,
}

pub(crate) struct JsonDataBlock {
    pub text: String,
    pub site: String,
}

pub(crate) fn collect_scripts_and_components(
    nodes: &[RawNode],
    base_dir: Option<&Path>,
    scripts: &mut Vec<ScriptSource>,
    components: &mut HashMap<String, RawElement>,
    data: &mut HashMap<String, JsonDataBlock>,
) -> Result<(), ScriptError> {
    for node in nodes {
        let RawNode::Element(el) = node else {
            continue;
        };
        if el.tag == "script" {
            let file = el
                .source_file
                .as_deref()
                .map_or_else(|| "<deck>".to_owned(), |path| path.display().to_string());
            let site = format!("{file}:{}:{}", el.span.line, el.span.col);
            if el.is_json_data_block() {
                if let Some(id) = el.attrs.get("id").filter(|id| !id.trim().is_empty()) {
                    if let Some(previous) = data.get(id) {
                        return Err(ScriptError::Js(format!(
                            "source at {site}: duplicate JSON data block {id:?} (first at {})",
                            previous.site
                        )));
                    }
                    let text = el
                        .children
                        .iter()
                        .filter_map(|node| match node {
                            RawNode::Text(text) | RawNode::LocatedText { text, .. } => {
                                Some(text.as_str())
                            }
                            RawNode::Element(_) => None,
                        })
                        .collect();
                    data.insert(id.clone(), JsonDataBlock { text, site });
                }
                continue;
            }
            let module = el
                .attrs
                .get("type")
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("module"));
            let namespace = el.attrs.get("namespace").cloned();
            if let Some(name) = &namespace
                && (!module || !crate::runtime::is_valid_js_ident(name))
            {
                return Err(ScriptError::Js(format!(
                    "{site}: namespace must be a valid identifier on a module script"
                )));
            }
            let path = el.attrs.get("src").cloned();
            let text = if module && path.is_some() {
                // The module loader reads all external modules, including entry points.
                Some(String::new())
            } else {
                script_source(el, base_dir)?
            };
            if let Some(text) = text {
                let origin = el
                    .attrs
                    .get("src")
                    .map_or_else(|| site.clone(), |src| format!("{src} (script at {site})"));
                scripts.push(ScriptSource {
                    text,
                    origin,
                    source_name: path.clone().unwrap_or_else(|| file.clone()),
                    fallback_location: site,
                    line_offset: if path.is_none() {
                        el.span.line.saturating_sub(1)
                    } else {
                        0
                    },
                    module,
                    namespace,
                    path,
                });
            }
        } else if el.tag == "component" {
            if let Some(name) = el.attrs.get("name") {
                components.insert(name.to_ascii_lowercase(), el.clone());
            }
        } else if el.tag == "template" {
            if let Some(name) = el.attrs.get("id").or_else(|| el.attrs.get("name")) {
                components.insert(name.to_ascii_lowercase(), el.clone());
            }
        } else {
            collect_scripts_and_components(&el.children, base_dir, scripts, components, data)?;
        }
    }
    Ok(())
}
