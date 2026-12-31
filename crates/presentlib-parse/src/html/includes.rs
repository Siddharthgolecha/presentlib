use std::cell::Cell;
#[cfg(feature = "script")]
use std::collections::HashSet;
#[cfg(feature = "script")]
use std::path::PathBuf;

use presentlib_ir::{RawElement as Element, RawNode as DomNode};

use crate::ParseError;

use super::files::Files;
use super::tokenizer::HtmlParser;

use presentlib_ir::security::limits;

pub(super) fn resolve_includes(
    nodes: &[DomNode],
    files: &Files<'_>,
    scan_texts: Option<&mut Vec<super::ScannedText>>,
) -> Result<Vec<DomNode>, ParseError> {
    let mut scan_texts = scan_texts;
    resolve_nested(
        nodes,
        files,
        0,
        0,
        &Cell::new(limits().html_nodes),
        &mut scan_texts,
        &mut Vec::new(),
    )
}

fn resolve_nested(
    nodes: &[DomNode],
    files: &Files<'_>,
    include_depth: usize,
    element_depth: usize,
    remaining: &Cell<usize>,
    scan_texts: &mut Option<&mut Vec<super::ScannedText>>,
    ancestors: &mut Vec<String>,
) -> Result<Vec<DomNode>, ParseError> {
    let max_depth = limits().include_depth.min(16);
    if include_depth > max_depth {
        return Err(ParseError::Html {
            line: 0,
            col: 0,
            message: format!("maximum <include> nesting depth ({max_depth}) exceeded"),
        });
    }
    if element_depth > files.max_depth() {
        return Err(ParseError::Html {
            line: 1,
            col: 1,
            message: format!("HTML element nesting exceeds {}", files.max_depth()),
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
            DomNode::Text(_) | DomNode::LocatedText { .. } => {
                out.push(node.clone());
            }
            DomNode::Element(el) => {
                out.extend(resolve_element_includes(
                    el,
                    files,
                    include_depth,
                    element_depth,
                    remaining,
                    scan_texts,
                    ancestors,
                )?);
            }
        }
    }
    Ok(out)
}

fn resolve_element_includes(
    el: &Element,
    files: &Files<'_>,
    include_depth: usize,
    element_depth: usize,
    remaining: &Cell<usize>,
    scan_texts: &mut Option<&mut Vec<super::ScannedText>>,
    ancestors: &mut Vec<String>,
) -> Result<Vec<DomNode>, ParseError> {
    if el.tag == "include"
        && let Some(src) = el.attrs.get("src")
    {
        return load_and_resolve_included_file(
            src,
            files,
            include_depth,
            element_depth,
            remaining,
            scan_texts,
            ancestors,
        );
    }
    if el.tag == "slide"
        && let Some(src) = el.attrs.get("src")
    {
        ancestors.push(el.tag.clone());
        let result = resolve_slide_include(
            el,
            src,
            files,
            IncludeBudget {
                include_depth,
                element_depth,
                remaining,
                scan_texts,
                ancestors,
            },
        );
        ancestors.pop();
        return result;
    }
    ancestors.push(el.tag.clone());
    let children = resolve_nested(
        &el.children,
        files,
        include_depth,
        element_depth + 1,
        remaining,
        scan_texts,
        ancestors,
    );
    ancestors.pop();
    let children = children?;
    Ok(vec![DomNode::Element(Element {
        tag: el.tag.clone(),
        attrs: el.attrs.clone(),
        children,
        span: el.span,
        source_file: el.source_file.clone(),
    })])
}

struct IncludeBudget<'a, 'b> {
    include_depth: usize,
    element_depth: usize,
    remaining: &'a Cell<usize>,
    scan_texts: &'a mut Option<&'b mut Vec<super::ScannedText>>,
    ancestors: &'a mut Vec<String>,
}

fn resolve_slide_include(
    el: &Element,
    src: &str,
    files: &Files<'_>,
    budget: IncludeBudget<'_, '_>,
) -> Result<Vec<DomNode>, ParseError> {
    let resolved = load_and_resolve_included_file(
        src,
        files,
        budget.include_depth,
        budget.element_depth + 1,
        budget.remaining,
        budget.scan_texts,
        budget.ancestors,
    )?;
    let has_slide_root = resolved
        .iter()
        .any(|n| matches!(n, DomNode::Element(e) if e.tag == "slide"));

    if has_slide_root {
        merge_slide_attributes(resolved, el, files)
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

fn merge_slide_attributes(
    mut resolved: Vec<DomNode>,
    el: &Element,
    files: &Files<'_>,
) -> Result<Vec<DomNode>, ParseError> {
    for node in &mut resolved {
        if let DomNode::Element(inner) = node
            && inner.tag == "slide"
        {
            for (k, v) in &el.attrs {
                if k != "src" && !inner.attrs.contains_key(k) {
                    files.charge_source_bytes(k.len() + v.len())?;
                    inner.attrs.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Ok(resolved)
}

fn load_and_resolve_included_file(
    src: &str,
    files: &Files<'_>,
    include_depth: usize,
    element_depth: usize,
    remaining: &Cell<usize>,
    scan_texts: &mut Option<&mut Vec<super::ScannedText>>,
    ancestors: &mut Vec<String>,
) -> Result<Vec<DomNode>, ParseError> {
    let remaining_depth = files.max_depth().saturating_sub(element_depth);
    if remaining_depth == 0 {
        return Err(ParseError::Html {
            line: 1,
            col: 1,
            message: format!("HTML element nesting exceeds {}", files.max_depth()),
        });
    }
    let loaded = files.read(src)?;
    let mut parser =
        HtmlParser::from_file(&loaded.content, &loaded.path).with_max_depth(remaining_depth);
    let logging_text = scan_texts.is_some();
    if logging_text {
        parser = parser.with_source_text_log();
    }
    let sub_nodes = parser
        .parse_nodes(None)
        .map_err(|error| in_file(error, &loaded.path, files.is_project()))?;
    if let Some(texts) = scan_texts.as_deref_mut() {
        texts.extend(
            parser
                .take_source_text_log()
                .into_iter()
                .zip(parser.take_text_positions())
                .map(|((line, col, text, file), _position)| super::ScannedText {
                    text,
                    line,
                    col,
                    file: Some(file),
                    ancestors: ancestors.clone(),
                }),
        );
    }
    let resolved = resolve_nested(
        &sub_nodes,
        loaded.files(),
        include_depth + 1,
        element_depth,
        remaining,
        scan_texts,
        ancestors,
    )?;
    Ok(resolved)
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
    let mut seen = HashSet::new();
    collect_linked_components_inner(nodes, files, out, &mut seen)
}

#[cfg(feature = "script")]
fn collect_linked_components_inner(
    nodes: &[DomNode],
    files: &Files<'_>,
    out: &mut Vec<DomNode>,
    seen: &mut HashSet<PathBuf>,
) -> Result<(), ParseError> {
    const MAX_COMPONENT_LINKS: usize = 64;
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
            if seen.len() >= MAX_COMPONENT_LINKS {
                return Err(ParseError::Html {
                    line: el.span.line,
                    col: el.span.col,
                    message: "too many linked component files".into(),
                });
            }
            let loaded = files.read(href)?;
            if !seen.insert(loaded.path.clone()) {
                continue;
            }
            let parsed = HtmlParser::from_file(&loaded.content, &loaded.path)
                .with_max_depth(files.max_depth())
                .parse_nodes(None)?;
            out.extend(parsed);
        } else {
            collect_linked_components_inner(&el.children, files, out, seen)?;
        }
    }
    Ok(())
}
