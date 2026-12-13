use presentlib_ir::{RawElement as Element, RawNode as DomNode};

use crate::ParseError;

use super::files::Files;
use super::tokenizer::HtmlParser;

const MAX_INCLUDE_DEPTH: usize = 16;

pub(super) fn resolve_includes(
    nodes: &[DomNode],
    files: &Files<'_>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(ParseError::Html {
            line: 0,
            col: 0,
            message: "maximum <include> nesting depth (16) exceeded — check for circular includes"
                .to_string(),
        });
    }
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            DomNode::Text(_) => out.push(node.clone()),
            DomNode::Element(el) => {
                out.extend(resolve_element_includes(el, files, depth)?);
            }
        }
    }
    Ok(out)
}

fn resolve_element_includes(
    el: &Element,
    files: &Files<'_>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    if el.tag == "include"
        && let Some(src) = el.attrs.get("src")
    {
        return load_and_resolve_included_file(src, files, depth);
    }
    if el.tag == "slide"
        && let Some(src) = el.attrs.get("src")
    {
        return resolve_slide_include(el, src, files, depth);
    }
    let children = resolve_includes(&el.children, files, depth)?;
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
    files: &Files<'_>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    let resolved = load_and_resolve_included_file(src, files, depth)?;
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
    files: &Files<'_>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    let loaded = files.read(src)?;
    let sub_nodes = HtmlParser::from_file(&loaded.content, &loaded.path)
        .with_max_depth(files.max_depth())
        .parse_nodes(None)
        .map_err(|error| in_file(error, &loaded.path, files.is_project()))?;
    resolve_includes(&sub_nodes, &loaded.files(), depth + 1)
}

/// In project mode a markup error names the project file it is in, because a project has no other
/// way to say which of its files the line number belongs to. Filesystem behaviour is unchanged.
fn in_file(error: ParseError, path: &std::path::Path, project: bool) -> ParseError {
    if project {
        ParseError::InFile {
            path: path.display().to_string(),
            source: Box::new(error),
        }
    } else {
        error
    }
}

#[cfg(feature = "script")]
pub(super) fn collect_linked_components(
    nodes: &[DomNode],
    files: &Files<'_>,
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
            let loaded = files.read(href)?;
            let parsed = HtmlParser::from_file(&loaded.content, &loaded.path)
                .with_max_depth(files.max_depth())
                .parse_nodes(None)?;
            out.extend(parsed);
        } else {
            collect_linked_components(&el.children, files, out)?;
        }
    }
    Ok(())
}
