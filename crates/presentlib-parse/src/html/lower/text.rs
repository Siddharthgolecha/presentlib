use presentlib_ir::{
    BulletItem, BulletMarker, Node, NodeKind, OrderedListType, RawElement as Element,
    RawNode as DomNode, RichSpan,
};

use crate::ParseError;

use super::super::inline::{
    extract_list_item_spans, extract_rich_paragraphs_with_source, is_html_whitespace,
    source_siblings,
};
use super::{attr_flag, attr_lowercase, attr_pt, build_ir_node, lower_children};

const DEFAULT_BULLET_INDENT_PT: f32 = 16.0;
const DEFAULT_BULLET_ITEM_GAP_PT: f32 = 6.0;

pub(super) fn lower_text_node(text: &str) -> Option<Node> {
    let trimmed = text.trim_matches(is_html_whitespace);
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

pub(super) fn lower_text_element(el: &Element) -> Node {
    let default_style = default_text_style(el.tag.as_str());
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
    let mut paragraphs = extract_rich_paragraphs_with_source(&el.children);
    if el.attrs.contains_key("tab-stops") {
        for span in paragraphs.iter_mut().flatten() {
            if let Some(source) = span
                .source_text
                .as_deref()
                .filter(|text| text.contains('\t'))
            {
                let text = source
                    .split('\t')
                    .map(super::super::inline::collapse_whitespace)
                    .collect::<Vec<_>>()
                    .join("\t");
                let text = if span.text.starts_with(' ') {
                    &text
                } else {
                    text.trim_start_matches(' ')
                };
                span.text = if span.text.ends_with(' ') {
                    text
                } else {
                    text.trim_end_matches(' ')
                }
                .to_owned();
            }
        }
    }
    let mut node = build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Text {
            paragraphs,
            text_style,
            wrap,
            autofit,
        },
    );
    if let Some(value) = el.attrs.get("text-warp") {
        if presentlib_ir::native_text::warp_preset(&value.to_ascii_lowercase()).is_some() {
            node.attrs
                .insert("text-warp".into(), value.to_ascii_lowercase());
        }
    }
    if let Some(value) = el.attrs.get("text-warp-adjustment")
        && presentlib_ir::native_text::warp_adjustments(value).is_some()
    {
        node.attrs
            .insert("text-warp-adjustment".into(), value.clone());
    }
    node
}

fn default_text_style(tag: &str) -> &'static str {
    match tag {
        "h1" => "h1",
        "h2" => "h2",
        "h3" => "h3",
        "h4" => "h4",
        "h5" => "h5",
        "h6" => "h6",
        "subtitle" => "subtitle",
        "caption" => "caption",
        "figcaption" => "figcaption",
        "dt" => "dt",
        "dd" => "dd",
        _ => "body",
    }
}

fn list_marker(el: &Element) -> BulletMarker {
    match attr_lowercase(el, "marker") {
        Some(m) => match m.as_str() {
            "number" | "numbered" => BulletMarker::Number,
            "dash" => BulletMarker::Dash,
            "none" => BulletMarker::None,
            _ => BulletMarker::Bullet,
        },
        None if el.tag == "ol" => BulletMarker::Number,
        None => BulletMarker::Bullet,
    }
}

fn list_order(el: &Element) -> (i32, bool, OrderedListType) {
    let start = el
        .attrs
        .get("start")
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(1);
    let reversed = el.attrs.contains_key("reversed")
        && !el
            .attrs
            .get("reversed")
            .is_some_and(|v| v.eq_ignore_ascii_case("false"));
    let list_type = el
        .attrs
        .get("type")
        .and_then(|t| OrderedListType::parse_html_type(t))
        .unwrap_or(OrderedListType::Decimal);
    (start, reversed, list_type)
}

fn list_gap(el: &Element) -> Option<f32> {
    attr_pt(el, "item-gap").or_else(|| attr_pt(el, "gap"))
}

pub(super) fn lower_bullets(el: &Element) -> Node {
    let marker = list_marker(el);
    let (start, reversed, list_type) = list_order(el);
    let indent_pt = attr_pt(el, "indent").unwrap_or(DEFAULT_BULLET_INDENT_PT);
    let item_gap_pt = list_gap(el).unwrap_or(DEFAULT_BULLET_ITEM_GAP_PT);
    let items = extract_bullet_items(&el.children);
    build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Bullets {
            items,
            marker,
            indent_pt,
            item_gap_pt,
            start,
            reversed,
            list_type,
        },
    )
}

pub(super) fn lower_anchor(el: &Element) -> Result<Option<Node>, ParseError> {
    let has_block_child = el.children.iter().any(|child| {
        matches!(
            child,
            DomNode::Element(c)
                if !matches!(
                    c.tag.as_str(),
                    "b" | "strong"
                        | "i"
                        | "em"
                        | "u"
                        | "s"
                        | "del"
                        | "ins"
                        | "code"
                        | "mark"
                        | "sup"
                        | "sub"
                        | "small"
                        | "kbd"
                        | "samp"
                        | "var"
                        | "abbr"
                        | "cite"
                        | "q"
                        | "time"
                        | "wbr"
                        | "br"
                        | "span"
                        | "m"
                        | "slide-number"
                        | "slide-count"
                )
        )
    });
    let mut node = if has_block_child {
        let children = lower_children(&el.children)?;
        build_ir_node(el, "a", NodeKind::Box { children })
    } else {
        lower_text_element(el)
    };
    node.href = el.attrs.get("href").cloned();
    if let Some(title) = el.attrs.get("title") {
        node.tooltip = Some(title.clone());
    }
    Ok(Some(node))
}

fn extract_bullet_items(nodes: &[DomNode]) -> Vec<BulletItem> {
    extract_bullet_items_at(nodes, &[])
}

fn extract_bullet_items_at(
    nodes: &[DomNode],
    ancestors: &[presentlib_ir::SourceBranch],
) -> Vec<BulletItem> {
    use presentlib_ir::SourceBranch;

    let siblings = source_siblings(nodes);
    nodes
        .iter()
        .filter_map(|node| match node {
            DomNode::Element(el) => Some(el),
            _ => None,
        })
        .enumerate()
        .filter(|(_, el)| el.tag == "li")
        .map(|(index, el)| {
            let mut path = ancestors.to_vec();
            path.push(SourceBranch {
                index,
                siblings: siblings.clone(),
            });
            let nested_siblings = source_siblings(&el.children);
            let children = el
                .children
                .iter()
                .filter_map(|node| match node {
                    DomNode::Element(sub) => Some(sub),
                    _ => None,
                })
                .enumerate()
                .filter(|(_, sub)| matches!(sub.tag.as_str(), "ul" | "ol"))
                .flat_map(|(index, sub)| {
                    let mut path = path.clone();
                    path.push(SourceBranch {
                        index,
                        siblings: nested_siblings.clone(),
                    });
                    let marker = list_marker(sub);
                    let (mut number, reversed, list_type) = list_order(sub);
                    let mut items = extract_bullet_items_at(&sub.children, &path);
                    if reversed && !sub.attrs.contains_key("start") {
                        number = items.len() as i32;
                    }
                    for item in &mut items {
                        item.nested_marker = Some(marker);
                        item.nested_bullet_char = sub.attrs.get("bullet-char").cloned();
                        item.nested_indent_pt = attr_pt(sub, "indent");
                        item.nested_item_gap_pt = list_gap(sub);
                        if marker == BulletMarker::Number {
                            number = item.value.unwrap_or(number);
                            item.nested_list_type = Some(list_type);
                            item.nested_number = Some(number);
                            number = number.saturating_add(if reversed { -1 } else { 1 });
                        }
                    }
                    items
                })
                .collect();
            let spans = extract_list_item_spans(&el.children, path);
            let value = el
                .attrs
                .get("value")
                .and_then(|s| s.trim().parse::<i32>().ok());
            BulletItem {
                spans,
                children,
                value,
                nested_marker: None,
                nested_list_type: None,
                nested_number: None,
                nested_bullet_char: None,
                nested_indent_pt: None,
                nested_item_gap_pt: None,
            }
        })
        .collect()
}
