use presentlib_ir::{Node, NodeKind, RawElement as Element};

use crate::ParseError;

use super::{build_ir_node, lower_children};

pub(super) fn lower_container(
    el: &Element,
    tag: &str,
    make_kind: impl FnOnce(Vec<Node>) -> NodeKind,
) -> Result<Option<Node>, ParseError> {
    let children = lower_children(&el.children)?;
    Ok(Some(build_ir_node(el, tag, make_kind(children))))
}

pub(super) fn lower_grid(el: &Element) -> Result<Node, ParseError> {
    let columns = parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str()));
    let children = lower_children(&el.children)?;
    Ok(build_ir_node(
        el,
        "grid",
        NodeKind::Grid { columns, children },
    ))
}

pub(super) fn lower_box(el: &Element) -> Result<Node, ParseError> {
    let children = lower_children(&el.children)?;
    let mut node = build_ir_node(el, el.tag.as_str(), NodeKind::Box { children });
    if el.tag == "group" {
        node.grouped = true;
    }
    Ok(node)
}

/// Unknown container-like tag falls back to Box.
pub(super) fn lower_unknown(el: &Element) -> Result<Node, ParseError> {
    let children = lower_children(&el.children)?;
    Ok(build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Box { children },
    ))
}

pub(in crate::html) fn parse_grid_columns(raw: Option<&str>) -> Vec<f32> {
    const MAX_GRID_COLS: usize = 1024;
    let Some(s) = raw else {
        return vec![1.0, 1.0];
    };
    let trimmed = s.trim();
    if let Ok(count) = trimmed.parse::<usize>() {
        return vec![1.0; count.clamp(1, MAX_GRID_COLS)];
    }
    let parts: Vec<f32> = trimmed
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim_end_matches("fr").parse::<f32>().ok())
        .filter(|w| w.is_finite() && *w > 0.0)
        .take(MAX_GRID_COLS)
        .collect();
    if parts.is_empty() {
        vec![1.0, 1.0]
    } else {
        parts
    }
}
