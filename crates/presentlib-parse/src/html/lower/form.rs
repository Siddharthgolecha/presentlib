use presentlib_ir::{Node, NodeKind, RawElement as Element, RawNode as DomNode, RichSpan};

use crate::ParseError;

use super::super::inline::extract_rich_paragraphs_with_source;
use super::text::lower_text_element;
use super::{build_ir_node, lower_node};

pub(super) fn lower_progress(el: &Element) -> Node {
    let max = el
        .attrs
        .get("max")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(1.0);
    let value = el
        .attrs
        .get("value")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, max));
    build_ir_node(el, "progress", NodeKind::Progress { value, max })
}

pub(super) fn lower_meter(el: &Element) -> Node {
    let min = el
        .attrs
        .get("min")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0);
    let max = el
        .attrs
        .get("max")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > min)
        .unwrap_or_else(|| (min + 1.0).max(1.0));
    let value = el
        .attrs
        .get("value")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(min)
        .clamp(min, max);
    let low = el
        .attrs
        .get("low")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite());
    let high = el
        .attrs
        .get("high")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite());
    let optimum = el
        .attrs
        .get("optimum")
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite());
    build_ir_node(
        el,
        "meter",
        NodeKind::Meter {
            value,
            min,
            max,
            low,
            high,
            optimum,
        },
    )
}

pub(super) fn lower_fieldset(el: &Element) -> Result<Node, ParseError> {
    let mut legend = None;
    let mut child_nodes = Vec::new();
    for child in &el.children {
        if legend.is_none()
            && let DomNode::Element(ce) = child
            && ce.tag == "legend"
        {
            let spans: Vec<RichSpan> = extract_rich_paragraphs_with_source(&ce.children)
                .into_iter()
                .flatten()
                .collect();
            if !spans.is_empty() {
                legend = Some(spans);
            }
            continue;
        }
        if let Some(node) = lower_node(child)? {
            child_nodes.push(node);
        }
    }
    Ok(build_ir_node(
        el,
        "fieldset",
        NodeKind::Fieldset {
            legend,
            children: child_nodes,
        },
    ))
}

pub(super) fn lower_input(el: &Element) -> Option<Node> {
    let kind = el
        .attrs
        .get("type")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "text".to_string());
    if kind == "checkbox" {
        let checked = el.attrs.contains_key("checked")
            && !el
                .attrs
                .get("checked")
                .is_some_and(|v| v.eq_ignore_ascii_case("false"));
        let label = el
            .attrs
            .get("label")
            .map(|t| vec![RichSpan::plain(t)])
            .unwrap_or_default();
        return Some(build_ir_node(
            el,
            "input",
            NodeKind::Checkbox { checked, label },
        ));
    }
    Some(build_ir_node(
        el,
        "input",
        NodeKind::Box {
            children: Vec::new(),
        },
    ))
}

pub(super) fn lower_label(el: &Element) -> Result<Option<Node>, ParseError> {
    let checkbox = el.children.iter().find_map(|c| match c {
        DomNode::Element(ce)
            if ce.tag == "input"
                && ce
                    .attrs
                    .get("type")
                    .is_some_and(|t| t.eq_ignore_ascii_case("checkbox")) =>
        {
            Some(ce)
        }
        _ => None,
    });
    if let Some(cb) = checkbox {
        let checked = cb.attrs.contains_key("checked")
            && !cb
                .attrs
                .get("checked")
                .is_some_and(|v| v.eq_ignore_ascii_case("false"));
        let label_nodes: Vec<DomNode> = el
            .children
            .iter()
            .filter(|c| !matches!(c, DomNode::Element(ce) if ce.tag == "input"))
            .cloned()
            .collect();
        let label: Vec<RichSpan> = extract_rich_paragraphs_with_source(&label_nodes)
            .into_iter()
            .flatten()
            .collect();
        return Ok(Some(build_ir_node(
            el,
            "label",
            NodeKind::Checkbox { checked, label },
        )));
    }
    Ok(Some(lower_text_element(el)))
}
