use presentlib_ir::text::xml_escape_with_apos;
use presentlib_ir::{
    Animation, AnimationKind, AnimationTrigger, ArrowHead, BulletItem, BulletMarker,
    ConnectorRouting, Direction, ImageFit, MediaKind, Node, NodeKind, RawElement as Element,
    RawNode as DomNode, RichSpan, ShapeKind, SmartArtKind, TableBorder, ZoomKind,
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
        "codeblock" | "pre" => Ok(Some(lower_codeblock(el))),
        "diagram" => {
            let source = decode_entities(&collect_raw_text(&el.children));
            Ok(Some(build_ir_node(
                el,
                "diagram",
                NodeKind::Diagram { source },
            )))
        }
        "svg" => Ok(Some(lower_svg(el))),
        "icon" => Ok(Some(lower_icon(el))),
        "video" => Ok(Some(lower_media(el, MediaKind::Video))),
        "audio" => Ok(Some(lower_media(el, MediaKind::Audio))),
        "chart" => {
            let mut spec = parse_chart_spec(el);
            parse_callouts(el, &mut spec)?;
            Ok(Some(build_ir_node(el, "chart", NodeKind::Chart(spec))))
        }
        "table" => Ok(Some(lower_table(el))),
        "zoom" => {
            let kind = match el
                .attrs
                .get("type")
                .map(|s| s.to_ascii_lowercase())
                .as_deref()
            {
                Some("section") => ZoomKind::Section,
                Some("summary") => ZoomKind::Summary,
                _ if el
                    .attrs
                    .get("target")
                    .is_some_and(|s| s.to_ascii_lowercase().starts_with("section:")) =>
                {
                    ZoomKind::Section
                }
                _ => ZoomKind::Slide,
            };
            let targets = if kind == ZoomKind::Summary {
                el.children
                    .iter()
                    .filter_map(|n| match n {
                        DomNode::Element(e) if e.tag == "zoom" => e.attrs.get("target").cloned(),
                        _ => None,
                    })
                    .collect()
            } else {
                el.attrs.get("target").cloned().into_iter().collect()
            };
            Ok(Some(build_ir_node(
                el,
                "zoom",
                NodeKind::Zoom {
                    kind,
                    targets,
                    return_to_zoom: !attr_flag(el, "no-return-to-zoom"),
                },
            )))
        }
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
            .filter_map(|s| s.parse::<f32>().ok())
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
        if let Some((a, b)) = part.split_once('-')
            && let (Ok(start), Ok(end)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>())
            && start > 0
            && end >= start
        {
            for n in start..=end.min(start + 500) {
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
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() {
        return String::new();
    }
    let min_indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.bytes().take_while(|b| *b == b' ' || *b == b'\t').count())
        .min()
        .unwrap_or(0);
    lines
        .into_iter()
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

    let mut attrs = el.attrs.clone();
    for name in CONSUMED_ATTRS {
        attrs.remove(name);
    }

    let mut node = Node {
        tag: tag.to_string(),
        id,
        classes,
        inline_style,
        attrs,
        grouped,
        placeholder,
        animate: parse_animation(el),
        span: Some(el.span),
        source_file: el.source_file.clone(),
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
            BulletItem { spans, children }
        })
        .collect()
}
