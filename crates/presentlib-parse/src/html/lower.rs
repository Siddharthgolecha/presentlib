use presentlib_ir::text::xml_escape_with_apos;
use presentlib_ir::{
    Animation, AnimationKind, AnimationTrigger, ArrowHead, BulletItem, BulletMarker,
    ConnectorRouting, Direction, ImageFit, MediaKind, Node, NodeKind, OrderedListType,
    RawElement as Element, RawNode as DomNode, RichSpan, ShapeKind, SmartArtKind, TableBorder,
    TextDir, ZoomKind,
};

use crate::ParseError;
use crate::css::parse_declarations;

use super::chart::{parse_callouts, parse_chart_spec};
use super::inline::{
    collect_raw_text, extract_list_item_spans, extract_rich_paragraphs_with_source, source_siblings,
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
    if let Some(node) = lower_smartart(el) {
        return Ok(Some(node));
    }
    match el.tag.as_str() {
        "row" => lower_container(el, "row", |children| NodeKind::Row { children }),
        "col" | "column" => lower_container(el, "column", |children| NodeKind::Column { children }),
        "grid" => lower_grid(el).map(Some),
        "stack" => lower_container(el, "stack", |children| NodeKind::Stack { children }),
        "box" | "div" | "card" | "section" | "group" | "header" | "footer" | "main" | "article"
        | "aside" | "nav" | "figure" | "blockquote" | "dl" | "address" => lower_box(el).map(Some),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "subtitle"
        | "caption" | "figcaption" | "dt" | "dd" | "cite" | "time" => {
            Ok(Some(lower_text_element(el)))
        }
        "a" => lower_anchor(el),
        "ul" | "ol" | "bullets" => Ok(Some(lower_bullets(el))),
        "shape" => Ok(Some(lower_shape(el))),
        "img" | "image" => Ok(Some(lower_image(el))),
        "picture" => Ok(Some(lower_picture(el))),
        "progress" => Ok(Some(lower_progress(el))),
        "meter" => Ok(Some(lower_meter(el))),
        "fieldset" => lower_fieldset(el).map(Some),
        "input" => Ok(lower_input(el)),
        "label" => lower_label(el),
        "connector" => Ok(Some(lower_connector(el))),
        "hr" | "divider" => Ok(Some(lower_divider(el))),
        "spacer" => Ok(Some(build_ir_node(el, "spacer", NodeKind::Spacer))),
        "math" => Ok(Some(lower_math(el))),
        "codeblock" | "pre" => Ok(Some(lower_codeblock(el))),
        "diagram" => Ok(Some(lower_diagram(el))),
        "svg" => Ok(Some(lower_svg(el))),
        "icon" => Ok(Some(lower_icon(el))),
        "video" => Ok(Some(lower_media(el, MediaKind::Video))),
        "audio" => Ok(Some(lower_media(el, MediaKind::Audio))),
        "chart" => lower_chart(el).map(Some),
        "table" => Ok(Some(lower_table(el))),
        "zoom" => Ok(Some(lower_zoom(el))),
        "style" | "script" | "notes" => Ok(None),
        _ => lower_unknown(el).map(Some),
    }
}

/// A `<smartart>` element, or any element carrying a valid `smartart` attribute.
fn lower_smartart(el: &Element) -> Option<Node> {
    if el.tag == "smartart" {
        let spec = parse_smartart_spec(el, None);
        return Some(build_ir_node(el, "smartart", NodeKind::SmartArt(spec)));
    }
    let kind = SmartArtKind::parse(el.attrs.get("smartart")?)?;
    let spec = parse_smartart_spec(el, Some(kind));
    Some(build_ir_node(el, el.tag.as_str(), NodeKind::SmartArt(spec)))
}

fn lower_grid(el: &Element) -> Result<Node, ParseError> {
    let columns = parse_grid_columns(el.attrs.get("columns").map(|s| s.as_str()));
    let children = lower_children(&el.children)?;
    Ok(build_ir_node(
        el,
        "grid",
        NodeKind::Grid { columns, children },
    ))
}

fn lower_box(el: &Element) -> Result<Node, ParseError> {
    let children = lower_children(&el.children)?;
    let mut node = build_ir_node(el, el.tag.as_str(), NodeKind::Box { children });
    if el.tag == "group" {
        node.grouped = true;
    }
    Ok(node)
}

fn lower_math(el: &Element) -> Node {
    let latex = decode_entities(&collect_raw_text(&el.children))
        .trim()
        .to_string();
    build_ir_node(el, "math", NodeKind::Math { latex })
}

fn lower_diagram(el: &Element) -> Node {
    let source = decode_entities(&collect_raw_text(&el.children));
    build_ir_node(el, "diagram", NodeKind::Diagram { source })
}

fn lower_chart(el: &Element) -> Result<Node, ParseError> {
    let mut spec = parse_chart_spec(el);
    parse_callouts(el, &mut spec)?;
    Ok(build_ir_node(el, "chart", NodeKind::Chart(spec)))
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

fn lower_zoom(el: &Element) -> Node {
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

/// Unknown container-like tag falls back to Box.
fn lower_unknown(el: &Element) -> Result<Node, ParseError> {
    let children = lower_children(&el.children)?;
    Ok(build_ir_node(
        el,
        el.tag.as_str(),
        NodeKind::Box { children },
    ))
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
        "h4" => "h4",
        "h5" => "h5",
        "h6" => "h6",
        "subtitle" => "subtitle",
        "caption" => "caption",
        "figcaption" => "figcaption",
        "dt" => "dt",
        "dd" => "dd",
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
    let paragraphs = extract_rich_paragraphs_with_source(&el.children);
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

fn lower_anchor(el: &Element) -> Result<Option<Node>, ParseError> {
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

fn lower_picture(el: &Element) -> Node {
    let fallback_img = el.children.iter().find_map(|c| match c {
        DomNode::Element(child) if matches!(child.tag.as_str(), "img" | "image") => Some(child),
        _ => None,
    });
    let source_src = el.children.iter().find_map(|c| {
        let DomNode::Element(child) = c else {
            return None;
        };
        if child.tag != "source" {
            return None;
        }
        let mime = child
            .attrs
            .get("type")
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let supported_mime = mime.is_empty()
            || matches!(
                mime.as_str(),
                "image/svg+xml" | "image/png" | "image/jpeg" | "image/jpg" | "image/webp"
            );
        if !supported_mime {
            return None;
        }
        child
            .attrs
            .get("srcset")
            .or_else(|| child.attrs.get("src"))
            .and_then(|s| s.split(',').next())
            .and_then(|entry| entry.split_whitespace().next())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    });
    let src = source_src
        .or_else(|| fallback_img.and_then(|img| img.attrs.get("src").cloned()))
        .or_else(|| el.attrs.get("src").cloned())
        .unwrap_or_default();
    let img_el = fallback_img.unwrap_or(el);
    let fit = match attr_lowercase(img_el, "fit")
        .or_else(|| attr_lowercase(el, "fit"))
        .as_deref()
    {
        Some("cover") => ImageFit::Cover,
        Some("stretch") => ImageFit::Stretch,
        _ => ImageFit::Contain,
    };
    let crop = img_el
        .attrs
        .get("crop")
        .or_else(|| el.attrs.get("crop"))
        .and_then(|s| parse_crop_rect(s));
    let mut node = build_ir_node(el, "image", NodeKind::Image { src, fit, crop });
    if node.alt_text().is_none()
        && let Some(alt) = fallback_img.and_then(|img| img.attrs.get("alt"))
    {
        node.attrs.insert("alt".to_string(), alt.clone());
    }
    node
}

fn lower_progress(el: &Element) -> Node {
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

fn lower_meter(el: &Element) -> Node {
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

fn lower_fieldset(el: &Element) -> Result<Node, ParseError> {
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

fn lower_input(el: &Element) -> Option<Node> {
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

fn lower_label(el: &Element) -> Result<Option<Node>, ParseError> {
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

fn lower_shape(el: &Element) -> Node {
    let shape = el
        .attrs
        .get("kind")
        .or_else(|| el.attrs.get("shape"))
        .map_or(ShapeKind::Rect, |name| ShapeKind::from_html_name(name));
    let paragraphs = extract_rich_paragraphs_with_source(&el.children);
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

fn lower_svg(el: &Element) -> Node {
    let inner = collect_raw_text(&el.children);
    let view_box = el.attrs.get("viewbox").and_then(|vb| {
        let nums: Vec<f32> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
            .collect();
        (nums.len() == 4).then(|| [nums[0], nums[1], nums[2], nums[3]])
    });
    let mut open = String::from("<svg");
    if !el.attrs.contains_key("xmlns") {
        open.push_str(r#" xmlns="http://www.w3.org/2000/svg""#);
    }
    let mut keys: Vec<&String> = el.attrs.keys().collect();
    keys.sort();
    for k in keys {
        if matches!(
            k.as_str(),
            "class" | "id" | "style" | "flex" | "x" | "y" | "margin" | "padding" | "placeholder"
        ) {
            continue;
        }
        let attr_name = match k.as_str() {
            "viewbox" => "viewBox",
            "preserveaspectratio" => "preserveAspectRatio",
            other => other,
        };
        let esc = xml_escape_with_apos(&el.attrs[k], "'");
        open.push_str(&format!(" {attr_name}=\"{esc}\""));
    }
    open.push('>');
    let raw_svg = format!("{open}{inner}</svg>");
    build_ir_node(el, "svg", NodeKind::Svg { raw_svg, view_box })
}

fn lower_icon(el: &Element) -> Node {
    let name = el
        .attrs
        .get("name")
        .cloned()
        .unwrap_or_else(|| "circle".to_string());
    let stroke_width = el
        .attrs
        .get("stroke-width")
        .or_else(|| el.attrs.get("stroke_width"))
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(2.0);
    build_ir_node(el, "icon", NodeKind::Icon { name, stroke_width })
}

fn lower_media(el: &Element, kind: MediaKind) -> Node {
    let src = el.attrs.get("src").cloned().unwrap_or_default();
    let poster = el.attrs.get("poster").cloned();
    let autoplay = attr_flag(el, "autoplay");
    let loop_playback = attr_flag(el, "loop");
    let muted = attr_flag(el, "muted");
    let tag = match kind {
        MediaKind::Video => "video",
        MediaKind::Audio => "audio",
    };
    build_ir_node(
        el,
        tag,
        NodeKind::Media {
            kind,
            src,
            poster,
            autoplay,
            loop_playback,
            muted,
        },
    )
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

fn lower_codeblock(el: &Element) -> Node {
    let inner_code = el.children.iter().find_map(|c| match c {
        DomNode::Element(ce) if ce.tag == "code" => Some(ce),
        _ => None,
    });
    let raw = if let Some(ce) = inner_code {
        collect_raw_text(&ce.children)
    } else {
        collect_raw_text(&el.children)
    };
    let code = dedent_code(&decode_entities(&raw));
    let lang = extract_code_lang(el).or_else(|| inner_code.and_then(extract_code_lang));
    let line_numbers = attr_flag(el, "line-numbers") || attr_flag(el, "line_numbers");
    let highlight_lines = el
        .attrs
        .get("highlight")
        .or_else(|| el.attrs.get("highlight-lines"))
        .map(|s| parse_highlight_lines(s))
        .unwrap_or_default();
    let title = el.attrs.get("title").cloned();
    let code_theme = el
        .attrs
        .get("theme")
        .or_else(|| el.attrs.get("code-theme"))
        .cloned();

    build_ir_node(
        el,
        "codeblock",
        NodeKind::CodeBlock {
            code,
            lang,
            line_numbers,
            highlight_lines,
            title,
            code_theme,
        },
    )
}

fn extract_code_lang(el: &Element) -> Option<String> {
    if let Some(l) = el.attrs.get("lang").or_else(|| el.attrs.get("language")) {
        let t = l.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Some(cls) = el.attrs.get("class") {
        for tok in cls.split_whitespace() {
            if let Some(rest) = tok
                .strip_prefix("language-")
                .or_else(|| tok.strip_prefix("lang-"))
                && !rest.is_empty()
            {
                return Some(rest.to_string());
            }
        }
    }
    None
}

fn parse_highlight_lines(raw: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if lines.len() >= 1000 {
            break;
        }
        if let Some((a, b)) = part.split_once('-')
            && let (Ok(start), Ok(end)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>())
            && start > 0
            && end >= start
        {
            for n in start..=end.min(start.saturating_add(500)) {
                if lines.len() >= 1000 {
                    break;
                }
                if !lines.contains(&n) {
                    lines.push(n);
                }
            }
        } else if let Ok(n) = part.parse::<usize>()
            && n > 0
            && !lines.contains(&n)
        {
            lines.push(n);
        }
    }
    lines
}

fn dedent_code(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let Some(start) = lines.iter().position(|l| !l.trim().is_empty()) else {
        return String::new();
    };
    let end = lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .unwrap_or(start);
    let lines = &lines[start..=end];
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.bytes().take_while(|b| *b == b' ' || *b == b'\t').count())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .copied()
        .map(|l| {
            if l.len() >= min_indent && !l.trim().is_empty() {
                &l[min_indent..]
            } else if l.trim().is_empty() {
                ""
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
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
    let parsed = parse_and_flatten_table(el);
    build_ir_node(
        el,
        "table",
        NodeKind::Table {
            rows: parsed.rows,
            col_widths: parsed.col_widths,
            borders,
            header_fill,
            zebra,
            caption: parsed.caption,
            footer_row_count: parsed.footer_row_count,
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

/// Attributes consumed by `build_ir_node`; they are removed from the node's generic `attrs`.
const CONSUMED_ATTRS: [&str; 16] = [
    "id",
    "class",
    "style",
    "group",
    "placeholder",
    "animate",
    "animate-order",
    "animate-duration",
    "animate-trigger",
    "animate-delay",
    "animate-dir",
    "animate-direction",
    "transition",
    "transition-duration",
    "transition-dir",
    "transition-direction",
];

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

    let grouped = el
        .attrs
        .get("group")
        .is_some_and(|v| v.is_empty() || !v.eq_ignore_ascii_case("false"));

    let placeholder = el
        .attrs
        .get("placeholder")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let animate = parse_animation(el);
    let mut attrs = el.attrs.clone();
    for name in CONSUMED_ATTRS {
        // Preserve an invalid request so diagnostics and native inspection can show it.
        if name != "animate" || animate.is_some() {
            attrs.remove(name);
        }
    }

    let mut node = Node {
        tag: tag.to_string(),
        id,
        classes,
        inline_style,
        attrs,
        grouped,
        placeholder,
        animate,
        span: Some(el.span),
        source_file: el.source_file.clone(),
        href: el.attrs.get("href").cloned(),
        tooltip: el.attrs.get("title").cloned(),
        lang: el.attrs.get("lang").cloned(),
        dir: el.attrs.get("dir").and_then(|d| TextDir::parse(d)),
        hidden: el.attrs.contains_key("hidden")
            && !el
                .attrs
                .get("hidden")
                .is_some_and(|v| v.eq_ignore_ascii_case("false")),
        kind,
    };
    if matches!(node.kind, NodeKind::Diagram { .. })
        && (node.alt_text().is_some() || node.is_decorative())
    {
        node.grouped = true;
    }
    node
}

fn parse_animation_kind(raw: &str) -> Option<AnimationKind> {
    Some(match raw.trim().to_ascii_lowercase().as_str() {
        "appear" => AnimationKind::Appear,
        "fade" => AnimationKind::Fade,
        "fly-in" | "fly_in" | "fly" => AnimationKind::FlyIn,
        "wipe" => AnimationKind::Wipe,
        "zoom" => AnimationKind::Zoom,
        "float-in" | "float_in" | "float" => AnimationKind::FloatIn,
        "split" => AnimationKind::Split,
        "fade-out" | "fade_out" => AnimationKind::FadeOut,
        "fly-out" => AnimationKind::FlyOut,
        "blinds-in" => AnimationKind::BlindsIn,
        "disappear" => AnimationKind::Disappear,
        "pulse" => AnimationKind::Pulse,
        "grow" => AnimationKind::Grow,
        _ => return None,
    })
}

fn parse_animation_trigger(raw: Option<&str>) -> AnimationTrigger {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("with-previous") | Some("with_previous") | Some("with") => {
            AnimationTrigger::WithPrevious
        }
        Some("after-previous") | Some("after_previous") | Some("after") => {
            AnimationTrigger::AfterPrevious
        }
        _ => AnimationTrigger::OnClick,
    }
}

fn parse_animation_direction(raw: &str) -> Option<Direction> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "left" | "l" => Some(Direction::Left),
        "right" | "r" => Some(Direction::Right),
        "up" | "top" | "u" => Some(Direction::Up),
        "down" | "bottom" | "d" => Some(Direction::Down),
        _ => None,
    }
}

/// A duration in milliseconds, with an optional `ms` suffix.
fn parse_millis(raw: &str) -> Option<u32> {
    raw.trim_end_matches("ms").parse::<u32>().ok()
}

/// The `animate*` attributes of `el`, or `None` when `animate` is missing or unknown.
fn parse_animation(el: &Element) -> Option<Animation> {
    let kind = parse_animation_kind(el.attrs.get("animate")?)?;
    let attr = |name: &str| el.attrs.get(name).map(String::as_str);
    Some(Animation {
        kind,
        order: attr("animate-order").and_then(|o| o.parse::<u32>().ok()),
        duration_ms: attr("animate-duration")
            .and_then(parse_millis)
            .unwrap_or(DEFAULT_ANIMATION_DURATION_MS),
        trigger: parse_animation_trigger(attr("animate-trigger")),
        direction: attr("animate-dir")
            .or_else(|| attr("animate-direction"))
            .and_then(parse_animation_direction),
        delay_ms: attr("animate-delay").and_then(parse_millis).unwrap_or(0),
    })
}

pub(super) fn parse_grid_columns(raw: Option<&str>) -> Vec<f32> {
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
                    extract_bullet_items_at(&sub.children, &path)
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
            }
        })
        .collect()
}
