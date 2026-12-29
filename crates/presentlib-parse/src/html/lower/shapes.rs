use presentlib_ir::{
    ArrowHead, ConnectorRouting, Node, NodeKind, RawElement as Element, RawNode as DomNode,
    ShapeKind, SmartArtKind, ZoomKind,
};

use crate::ParseError;

use super::super::chart::{parse_callouts, parse_chart_spec};
use super::super::inline::{collect_raw_text, extract_rich_paragraphs_with_source};
use super::super::smartart::parse_smartart_spec;
use super::super::tokenizer::decode_entities;
use super::{attr_flag, attr_lowercase, attr_pt, build_ir_node};

const DEFAULT_DIVIDER_THICKNESS_PT: f32 = 1.0;

/// A `<smartart>` element, or any element carrying a valid `smartart` attribute.
pub(super) fn lower_smartart(el: &Element) -> Option<Node> {
    if el.tag == "smartart" {
        let spec = parse_smartart_spec(el, None);
        return Some(build_ir_node(el, "smartart", NodeKind::SmartArt(spec)));
    }
    let kind = SmartArtKind::parse(el.attrs.get("smartart")?)?;
    let spec = parse_smartart_spec(el, Some(kind));
    Some(build_ir_node(el, el.tag.as_str(), NodeKind::SmartArt(spec)))
}

pub(super) fn lower_shape(el: &Element) -> Node {
    let shape = el
        .attrs
        .get("kind")
        .or_else(|| el.attrs.get("shape"))
        .or_else(|| el.attrs.get("type"))
        .map_or(ShapeKind::Rect, |name| ShapeKind::from_html_name(name));
    let paragraphs = extract_rich_paragraphs_with_source(&el.children);
    let label = if paragraphs.is_empty() || (paragraphs.len() == 1 && paragraphs[0].is_empty()) {
        None
    } else {
        Some(paragraphs)
    };
    build_ir_node(el, "shape", NodeKind::Shape { shape, label })
}

pub(super) fn lower_connector(el: &Element) -> Node {
    let endpoint_id = |key: &str| {
        el.attrs
            .get(key)
            .map(|s| s.trim().trim_start_matches('#').to_string())
    };
    let routing = match attr_lowercase(el, "routing").as_deref() {
        Some("elbow") | Some("bent") => ConnectorRouting::Elbow,
        Some("curved") | Some("curve") => ConnectorRouting::Curved,
        _ => ConnectorRouting::Straight,
    };
    let arrow = match attr_lowercase(el, "arrow").as_deref() {
        Some("none") => ArrowHead::None,
        Some("start") => ArrowHead::Start,
        Some("both") => ArrowHead::Both,
        _ => ArrowHead::End,
    };
    build_ir_node(
        el,
        "connector",
        NodeKind::Connector {
            from: endpoint_id("from"),
            to: endpoint_id("to"),
            from_anchor: el.attrs.get("from-anchor").cloned(),
            to_anchor: el.attrs.get("to-anchor").cloned(),
            from_site: el
                .attrs
                .get("from-site")
                .and_then(|value| value.parse().ok()),
            to_site: el.attrs.get("to-site").and_then(|value| value.parse().ok()),
            x1: attr_pt(el, "x1"),
            y1: attr_pt(el, "y1"),
            x2: attr_pt(el, "x2"),
            y2: attr_pt(el, "y2"),
            routing,
            arrow,
            dashed: attr_flag(el, "dashed"),
            label: el.attrs.get("label").cloned(),
        },
    )
}

pub(super) fn lower_divider(el: &Element) -> Node {
    let vertical = el
        .attrs
        .get("orientation")
        .is_some_and(|v| v.eq_ignore_ascii_case("vertical"))
        || el.attrs.contains_key("vertical");
    let thickness_pt = attr_pt(el, "thickness").unwrap_or(DEFAULT_DIVIDER_THICKNESS_PT);
    build_ir_node(
        el,
        "divider",
        NodeKind::Divider {
            vertical,
            thickness_pt,
        },
    )
}

pub(super) fn lower_math(el: &Element) -> Node {
    let latex = decode_entities(&collect_raw_text(&el.children))
        .trim()
        .to_string();
    build_ir_node(el, "math", NodeKind::Math { latex })
}

pub(super) fn lower_diagram(el: &Element) -> Node {
    let source = decode_entities(&collect_raw_text(&el.children));
    build_ir_node(el, "diagram", NodeKind::Diagram { source })
}

pub(super) fn lower_chart(el: &Element) -> Result<Node, ParseError> {
    let mut spec = parse_chart_spec(el)?;
    parse_callouts(el, &mut spec)?;
    Ok(build_ir_node(el, "chart", NodeKind::Chart(spec)))
}

pub(super) fn lower_zoom(el: &Element) -> Node {
    let kind = zoom_kind(el);
    let targets = zoom_targets(el, kind);
    build_ir_node(
        el,
        "zoom",
        NodeKind::Zoom {
            kind,
            targets,
            return_to_zoom: !attr_flag(el, "no-return-to-zoom"),
        },
    )
}

fn zoom_kind(el: &Element) -> ZoomKind {
    match attr_lowercase(el, "type").as_deref() {
        Some("section") => ZoomKind::Section,
        Some("summary") => ZoomKind::Summary,
        _ if attr_lowercase(el, "target").is_some_and(|t| t.starts_with("section:")) => {
            ZoomKind::Section
        }
        _ => ZoomKind::Slide,
    }
}

fn zoom_targets(el: &Element, kind: ZoomKind) -> Vec<String> {
    if kind == ZoomKind::Summary {
        el.children
            .iter()
            .filter_map(|n| match n {
                DomNode::Element(e) if e.tag == "zoom" => e.attrs.get("target").cloned(),
                _ => None,
            })
            .collect()
    } else {
        el.attrs.get("target").cloned().into_iter().collect()
    }
}
