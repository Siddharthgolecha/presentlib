//! Locating script and component sources in a raw DOM, with sandboxed path resolution.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use presentlib_ir::{RawElement, RawNode};

use crate::ScriptError;

pub(crate) fn resolve_safe_path(
    rel: &str,
    base_dir: Option<&Path>,
) -> Result<PathBuf, ScriptError> {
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
    // Resolve the real path as well as its lexical components. A deck-local
    // symlink must not grant access outside the deck's directory.
    let base = base_dir
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_base = base.canonicalize().map_err(|e| ScriptError::Io {
        path: base.display().to_string(),
        message: e.to_string(),
    })?;
    let canonical = canonical_base
        .join(p)
        .canonicalize()
        .map_err(|e| ScriptError::Io {
            path: rel.to_string(),
            message: e.to_string(),
        })?;
    if !canonical.starts_with(&canonical_base) {
        return Err(ScriptError::Io {
            path: rel.to_string(),
            message: "symlink target escapes the deck directory".to_string(),
        });
    }
    Ok(canonical)
}

/// Source of a `<script>`: the file named by `src`, else its inline text (`None` when blank).
fn script_source(el: &RawElement, base_dir: Option<&Path>) -> Result<Option<String>, ScriptError> {
    if let Some(src_attr) = el.attrs.get("src") {
        let path = resolve_safe_path(src_attr, base_dir)?;
        let code = std::fs::read_to_string(&path).map_err(|e| ScriptError::Io {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        return Ok(Some(code));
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

pub(crate) fn collect_scripts_and_components(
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
            scripts.extend(script_source(el, base_dir)?);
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
pub(crate) fn normalize_exports(src: &str) -> String {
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
