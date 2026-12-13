use std::cell::Cell;
use std::path::Path;

use presentlib_ir::{RawElement as Element, RawNode as DomNode};

use crate::ParseError;

use super::tokenizer::HtmlParser;

#[cfg(feature = "script")]
use presentlib_ir::security::read_asset;
use presentlib_ir::security::{asset_text, limits, read_asset_from};

pub(super) fn resolve_includes(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
) -> Result<Vec<DomNode>, ParseError> {
    resolve_nested_includes(nodes, base_dir, None, 0, &Cell::new(limits().html_nodes))
}

fn resolve_nested_includes(
    nodes: &[DomNode],
    project_root: Option<&Path>,
    base_dir: Option<&Path>,
    depth: usize,
    remaining: &Cell<usize>,
) -> Result<Vec<DomNode>, ParseError> {
    let max_depth = limits().include_depth.min(16);
    if depth > max_depth {
        return Err(ParseError::Html {
            line: 0,
            col: 0,
            message: format!("maximum <include> nesting depth ({max_depth}) exceeded"),
        });
    }
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        remaining.set(
            remaining
                .get()
                .checked_sub(1)
                .ok_or_else(|| ParseError::Html {
                    line: 1,
                    col: 1,
                    message: "expanded HTML exceeds the configured node limit".into(),
                })?,
        );
        match node {
            DomNode::Text(_) => out.push(node.clone()),
            DomNode::Element(el) => {
                out.extend(resolve_element_includes(
                    el,
                    project_root,
                    base_dir,
                    depth,
                    remaining,
                )?);
            }
        }
    }
    Ok(out)
}

fn resolve_element_includes(
    el: &Element,
    project_root: Option<&Path>,
    base_dir: Option<&Path>,
    depth: usize,
    remaining: &Cell<usize>,
) -> Result<Vec<DomNode>, ParseError> {
    if el.tag == "include"
        && let Some(src) = el.attrs.get("src")
    {
        return load_and_resolve_included_file(src, project_root, base_dir, depth, remaining);
    }
    if el.tag == "slide"
        && let Some(src) = el.attrs.get("src")
    {
        return resolve_slide_include(el, src, project_root, base_dir, depth, remaining);
    }
    let children = resolve_nested_includes(&el.children, project_root, base_dir, depth, remaining)?;
    Ok(vec![DomNode::Element(Element {
        tag: el.tag.clone(),
        attrs: el.attrs.clone(),
        children,
        span: el.span,
        source_file: el.source_file.clone(),
    })])
}

fn resolve_slide_include(
    el: &Element,
    src: &str,
    project_root: Option<&Path>,
    base_dir: Option<&Path>,
    depth: usize,
    remaining: &Cell<usize>,
) -> Result<Vec<DomNode>, ParseError> {
    let resolved = load_and_resolve_included_file(src, project_root, base_dir, depth, remaining)?;
    let has_slide_root = resolved
        .iter()
        .any(|n| matches!(n, DomNode::Element(e) if e.tag == "slide"));

    if has_slide_root {
        Ok(merge_slide_attributes(resolved, el))
    } else {
        let mut attrs = el.attrs.clone();
        attrs.remove("src");
        Ok(vec![DomNode::Element(Element {
            tag: "slide".to_string(),
            attrs,
            children: resolved,
            span: el.span,
            source_file: el.source_file.clone(),
        })])
    }
}

fn merge_slide_attributes(resolved: Vec<DomNode>, el: &Element) -> Vec<DomNode> {
    let mut out = Vec::with_capacity(resolved.len());
    for mut n in resolved {
        if let DomNode::Element(ref mut inner) = n
            && inner.tag == "slide"
        {
            for (k, v) in &el.attrs {
                if k != "src" {
                    inner.attrs.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
        }
        out.push(n);
    }
    out
}

fn load_and_resolve_included_file(
    src: &str,
    project_root: Option<&Path>,
    base_dir: Option<&Path>,
    depth: usize,
    remaining: &Cell<usize>,
) -> Result<Vec<DomNode>, ParseError> {
    let (path, bytes) =
        read_asset_from(project_root, base_dir, Path::new(src)).map_err(|source| {
            ParseError::Io {
                path: src.to_owned(),
                source,
            }
        })?;
    let content = asset_text(&path, bytes).map_err(|source| ParseError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let sub_nodes = HtmlParser::from_file(&content, &path).parse_nodes(None)?;
    resolve_nested_includes(
        &sub_nodes,
        project_root,
        path.parent(),
        depth + 1,
        remaining,
    )
}

#[cfg(feature = "script")]
pub(super) fn collect_linked_components(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    out: &mut Vec<DomNode>,
) -> Result<(), ParseError> {
    for node in nodes {
        let DomNode::Element(el) = node else {
            continue;
        };
        if el.tag == "link"
            && el.attrs.get("rel").is_some_and(|r| {
                r.eq_ignore_ascii_case("component") || r.eq_ignore_ascii_case("components")
            })
            && let Some(href) = el.attrs.get("href")
        {
            let (path, bytes) =
                read_asset(base_dir, Path::new(href)).map_err(|source| ParseError::Io {
                    path: href.to_owned(),
                    source,
                })?;
            let content = asset_text(&path, bytes).map_err(|source| ParseError::Io {
                path: path.display().to_string(),
                source,
            })?;
            let parsed = HtmlParser::from_file(&content, &path).parse_nodes(None)?;
            out.extend(parsed);
        } else {
            collect_linked_components(&el.children, base_dir, out)?;
        }
    }
    Ok(())
}
