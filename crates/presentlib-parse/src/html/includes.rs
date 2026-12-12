use std::path::Path;

use presentlib_ir::{RawElement as Element, RawNode as DomNode};

use crate::ParseError;

use super::tokenizer::HtmlParser;

pub(super) fn resolve_includes(
    nodes: &[DomNode],
    base_dir: Option<&Path>,
    depth: usize,
) -> Result<Vec<DomNode>, ParseError> {
    if depth > 16 {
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
                if el.tag == "include"
                    && let Some(src) = el.attrs.get("src")
                {
                    let path = match base_dir {
                        Some(dir) => dir.join(src),
                        None => Path::new(src).to_path_buf(),
                    };
                    let content =
                        std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
                            path: path.display().to_string(),
                            source,
                        })?;
                    let sub_nodes = HtmlParser::from_file(&content, &path).parse_nodes(None)?;
                    let resolved = resolve_includes(&sub_nodes, path.parent(), depth + 1)?;
                    out.extend(resolved);
                    continue;
                }
                if el.tag == "slide"
                    && let Some(src) = el.attrs.get("src")
                {
                    let path = match base_dir {
                        Some(dir) => dir.join(src),
                        None => Path::new(src).to_path_buf(),
                    };
                    let content =
                        std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
                            path: path.display().to_string(),
                            source,
                        })?;
                    let sub_nodes = HtmlParser::from_file(&content, &path).parse_nodes(None)?;
                    let resolved = resolve_includes(&sub_nodes, path.parent(), depth + 1)?;
                    let has_slide_root = resolved
                        .iter()
                        .any(|n| matches!(n, DomNode::Element(e) if e.tag == "slide"));
                    if has_slide_root {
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
                    } else {
                        let mut attrs = el.attrs.clone();
                        attrs.remove("src");
                        out.push(DomNode::Element(Element {
                            tag: "slide".to_string(),
                            attrs,
                            children: resolved,
                            span: el.span,
                            source_file: el.source_file.clone(),
                        }));
                    }
                    continue;
                }
                let children = resolve_includes(&el.children, base_dir, depth)?;
                out.push(DomNode::Element(Element {
                    tag: el.tag.clone(),
                    attrs: el.attrs.clone(),
                    children,
                    span: el.span,
                    source_file: el.source_file.clone(),
                }));
            }
        }
    }
    Ok(out)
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
            let path = match base_dir {
                Some(dir) => dir.join(href),
                None => Path::new(href).to_path_buf(),
            };
            let content = std::fs::read_to_string(&path).map_err(|source| ParseError::Io {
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
