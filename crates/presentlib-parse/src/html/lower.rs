use presentlib_ir::{
    Animation, AnimationKind, ArrowHead, BulletItem, BulletMarker, ConnectorRouting, ImageFit,
    Node, NodeKind, RawElement as Element, RawNode as DomNode, RichSpan, ShapeKind, SmartArtKind,
    TableBorder,
};

use crate::ParseError;
use crate::css::parse_declarations;

use super::chart::parse_chart_spec;
use super::inline::{
    InlineCtx, collect_inline_spans, collect_raw_text, extract_rich_paragraphs, trim_spans,
};
use super::smartart::parse_smartart_spec;
use super::table::parse_and_flatten_table;
use super::tokenizer::decode_entities;
use super::util::parse_crop_rect;

const DEFAULT_BULLET_INDENT_PT: f32 = 16.0;
const DEFAULT_BULLET_ITEM_GAP_PT: f32 = 6.0;
const DEFAULT_DIVIDER_THICKNESS_PT: f32 = 1.0;
const DEFAULT_ANIMATION_DURATION_MS: u32 = 400;

/// Boolean attribute that is true when present-and-empty or `"true"`, false otherwise.
fn attr_flag(el: &Element, key: &str) -> bool {
    el.attrs
        .get(key)
        .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

fn attr_lowercase(el: &Element, key: &str) -> Option<String> {
    el.attrs.get(key).map(|s| s.to_ascii_lowercase())
}

fn attr_pt(el: &Element, key: &str) -> Option<f32> {
    el.attrs
        .get(key)
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
}

pub(super) fn lower_node(dom: &DomNode) -> Result<Option<Node>, ParseError> {
    match dom {
        DomNode::Text(t) => Ok(lower_text_node(t)),
        DomNode::Element(el) => lower_element(el),
    }
}

fn lower_text_node(text: &str) -> Option<Node> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(Node::new(
        "text",
        NodeKind::Text {
            paragraphs: vec![vec![RichSpan::plain(trimmed)]],
            text_style: Some("body".to_string()),
            wrap: true,
            autofit: false,
        },
    ))
}

fn lower_element(el: &Element) -> Result<Option<Node>, ParseError> {
    if el.tag == "smartart" {
        let spec = parse_smartart_spec(el, None);
        return Ok(Some(build_ir_node(
            el,
            "smartart",
            NodeKind::SmartArt(spec),
        )));
    }
    if let Some(sa_attr) = el.attrs.get("smartart")
        && let Some(kind) = SmartArtKind::parse(sa_attr)
    {
        let spec = parse_smartart_spec(el, Some(kind));
        return Ok(Some(build_ir_node(
            el,
            el.tag.as_str(),
            NodeKind::SmartArt(spec),
        )));
    }
    match el.tag.as_str() {
        "row" => lower_container(el, "row", |children| NodeKind::Row { children }),
        "col" | "column" => lower_container(el, "column", |children| NodeKind::Column { children }),
        "grid" => {
            let columns = parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str()));
            let children = lower_children(&el.children)?;
            Ok(Some(build_ir_node(
                el,
                "grid",
                NodeKind::Grid { columns, children },
            )))
        }
        "stack" => lower_container(el, "stack", |children| NodeKind::Stack { children }),
        "box" | "div" | "card" | "section" | "group" => {
            let children = lower_children(&el.children)?;
            let mut node = build_ir_node(el, el.tag.as_str(), NodeKind::Box { children });
            if el.tag == "group" {
                node.grouped = true;
            }
            Ok(Some(node))
        }
        "h1" | "h2" | "h3" | "p" | "text" | "span" | "subtitle" | "caption" => {
            Ok(Some(lower_text_element(el)))
        }
        "ul" | "ol" | "bullets" => Ok(Some(lower_bullets(el))),
        "shape" => Ok(Some(lower_shape(el))),
        "img" | "image" => Ok(Some(lower_image(el))),
        "connector" => Ok(Some(lower_connector(el))),
        "hr" | "divider" => Ok(Some(lower_divider(el))),
        "spacer" => Ok(Some(build_ir_node(el, "spacer", NodeKind::Spacer))),
        "math" => {
            let latex = decode_entities(&collect_raw_text(&el.children))
                .trim()
                .to_string();
            Ok(Some(build_ir_node(el, "math", NodeKind::Math { latex })))
        }
        "chart" => {
            let spec = parse_chart_spec(el);
            Ok(Some(build_ir_node(el, "chart", NodeKind::Chart(spec))))
        }
        "table" => Ok(Some(lower_table(el))),
        "style" | "script" | "notes" => Ok(None),
        other => {
            // Unknown container-like tag falls back to Box
            let children = lower_children(&el.children)?;
            Ok(Some(build_ir_node(el, other, NodeKind::Box { children })))
        }
    }
}

fn lower_container(
    el: &Element,
    tag: &str,
    make_kind: impl FnOnce(Vec<Node>) -> NodeKind,
) -> Result<Option<Node>, ParseError> {
    let children = lower_children(&el.children)?;
    Ok(Some(build_ir_node(el, tag, make_kind(children))))
}

fn lower_text_element(el: &Element) -> Node {
    let default_style = match el.tag.as_str() {
        "h1" => "h1",
        "h2" => "h2",
        "h3" => "h3",
        "subtitle" => "subtitle",
        "caption" => "caption",
        _ => "body",
    };
    let text_style = el
        .attrs
        .get("text-style")
        .or_else(|| el.attrs.get("variant"))
        .cloned()
        .or_else(|| Some(default_style.to_string()));
    let wrap = el
        .attrs
        .get("wrap")
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);
    let autofit = attr_flag(el, "autofit");
    let paragraphs = extract_rich_paragraphs(&el.children);
    build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Text {
            paragraphs,
            text_style,
            wrap,
            autofit,
        },
    )
}

fn lower_bullets(el: &Element) -> Node {
    let marker = match attr_lowercase(el, "marker") {
        Some(m) => match m.as_str() {
            "number" | "numbered" => BulletMarker::Number,
            "dash" => BulletMarker::Dash,
            "none" => BulletMarker::None,
            _ => BulletMarker::Bullet,
        },
        None if el.tag == "ol" => BulletMarker::Number,
        None => BulletMarker::Bullet,
    };
    let indent_pt = attr_pt(el, "indent").unwrap_or(DEFAULT_BULLET_INDENT_PT);
    let item_gap_pt = el
        .attrs
        .get("item-gap")
        .or_else(|| el.attrs.get("gap"))
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
        .unwrap_or(DEFAULT_BULLET_ITEM_GAP_PT);
    let items = extract_bullet_items(&el.children);
    build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
        },
    )
}

fn lower_shape(el: &Element) -> Node {
    let shape = match el
        .attrs
        .get("kind")
        .or_else(|| el.attrs.get("shape"))
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("rounded") => ShapeKind::Rounded,
        Some("ellipse") => ShapeKind::Ellipse,
        Some("circle") => ShapeKind::Circle,
        Some("chevron") => ShapeKind::Chevron,
        Some("pentagon") => ShapeKind::Pentagon,
        Some("arrow") => ShapeKind::Arrow,
        Some("triangle") => ShapeKind::Triangle,
        Some("diamond") => ShapeKind::Diamond,
        Some("line") => ShapeKind::Line,
        Some("brace-left") | Some("left-brace") => ShapeKind::BraceLeft,
        Some("brace-right") | Some("right-brace") => ShapeKind::BraceRight,
        Some("brace-up") | Some("up-brace") => ShapeKind::BraceUp,
        Some("brace-down") | Some("down-brace") => ShapeKind::BraceDown,
        _ => ShapeKind::Rect,
    };
    let paragraphs = extract_rich_paragraphs(&el.children);
    let label = if paragraphs.is_empty() || (paragraphs.len() == 1 && paragraphs[0].is_empty()) {
        None
    } else {
        Some(paragraphs)
    };
    build_ir_node(el, "shape", NodeKind::Shape { shape, label })
}

fn lower_image(el: &Element) -> Node {
    let src = el.attrs.get("src").cloned().unwrap_or_default();
    let fit = match attr_lowercase(el, "fit").as_deref() {
        Some("cover") => ImageFit::Cover,
        Some("stretch") => ImageFit::Stretch,
        _ => ImageFit::Contain,
    };
    let crop = el.attrs.get("crop").and_then(|s| parse_crop_rect(s));
    build_ir_node(el, "image", NodeKind::Image { src, fit, crop })
}

fn lower_connector(el: &Element) -> Node {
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

fn lower_divider(el: &Element) -> Node {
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

fn lower_table(el: &Element) -> Node {
    let borders = match attr_lowercase(el, "borders").as_deref() {
        Some("all") => TableBorder::All,
        Some("none") => TableBorder::None,
        _ => TableBorder::Horizontal,
    };
    let header_fill = el
        .attrs
        .get("header-fill")
        .or_else(|| el.attrs.get("header_fill"))
        .cloned();
    let zebra = attr_flag(el, "zebra");
    let (rows, col_widths) = parse_and_flatten_table(el);
    build_ir_node(
        el,
        "table",
        NodeKind::Table {
            rows,
            col_widths,
            borders,
            header_fill,
            zebra,
        },
    )
}

pub(super) fn lower_children(nodes: &[DomNode]) -> Result<Vec<Node>, ParseError> {
    let mut out = Vec::new();
    for n in nodes {
        if let Some(ir) = lower_node(n)? {
            out.push(ir);
        }
    }
    Ok(out)
}

pub(super) fn build_ir_node(el: &Element, tag: &str, kind: NodeKind) -> Node {
    let id = el.attrs.get("id").cloned();
    let classes = el
        .attrs
        .get("class")
        .map(|s| s.split_whitespace().map(String::from).collect())
        .unwrap_or_default();
    let inline_style = el
        .attrs
        .get("style")
        .map(|s| parse_declarations(s))
        .unwrap_or_default();

    let animate = el.attrs.get("animate").and_then(|a| {
        let kind = match a.trim().to_ascii_lowercase().as_str() {
            "appear" => AnimationKind::Appear,
            "fade" => AnimationKind::Fade,
            "fly-in" | "fly_in" | "fly" => AnimationKind::FlyIn,
            "wipe" => AnimationKind::Wipe,
            _ => return None,
        };
        let order = el
            .attrs
            .get("animate-order")
            .and_then(|o| o.parse::<u32>().ok());
        let duration_ms = el
            .attrs
            .get("animate-duration")
            .and_then(|d| d.trim_end_matches("ms").parse::<u32>().ok())
            .unwrap_or(DEFAULT_ANIMATION_DURATION_MS);
        Some(Animation {
            kind,
            order,
            duration_ms,
        })
    });

    let grouped = el
        .attrs
        .get("group")
        .is_some_and(|v| v.is_empty() || !v.eq_ignore_ascii_case("false"));

    let mut attrs = el.attrs.clone();
    attrs.remove("id");
    attrs.remove("class");
    attrs.remove("style");
    attrs.remove("group");
    attrs.remove("animate");
    attrs.remove("animate-order");
    attrs.remove("animate-duration");
    attrs.remove("transition");
    attrs.remove("transition-duration");

    Node {
        tag: tag.to_string(),
        id,
        classes,
        inline_style,
        attrs,
        grouped,
        animate,
        span: Some(el.span),
        kind,
    }
}

pub(super) fn parse_grid_columns(raw: Option<&str>) -> Vec<f32> {
    let Some(s) = raw else {
        return vec![1.0, 1.0];
    };
    let trimmed = s.trim();
    if let Ok(count) = trimmed.parse::<usize>() {
        return vec![1.0; count.max(1)];
    }
    let parts: Vec<f32> = trimmed
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.trim_end_matches("fr").parse::<f32>().ok())
        .collect();
    if parts.is_empty() {
        vec![1.0, 1.0]
    } else {
        parts
    }
}

pub(super) fn extract_bullet_items(nodes: &[DomNode]) -> Vec<BulletItem> {
    let mut items = Vec::new();
    for node in nodes {
        if let DomNode::Element(el) = node
            && el.tag == "li"
        {
            let mut spans = Vec::new();
            let mut children = Vec::new();
            for child in &el.children {
                match child {
                    DomNode::Element(sub) if sub.tag == "ul" || sub.tag == "ol" => {
                        children.extend(extract_bullet_items(&sub.children));
                    }
                    _ => {
                        let mut p = vec![Vec::new()];
                        collect_inline_spans(child, InlineCtx::default(), &mut p);
                        for mut para in p {
                            spans.append(&mut para);
                        }
                    }
                }
            }
            trim_spans(&mut spans);
            items.push(BulletItem { spans, children });
        }
    }
    items
}
