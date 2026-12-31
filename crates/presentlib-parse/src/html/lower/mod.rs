use presentlib_ir::{
    MediaKind, Node, NodeKind, RawElement as Element, RawNode as DomNode, TextDir,
};

use crate::ParseError;
use crate::css::parse_declarations;

mod animation;
mod codeblock;
mod containers;
mod form;
mod media;
mod shapes;
mod table;
mod text;

pub(super) use containers::parse_grid_columns;
pub(super) use media::{select_media_sources, select_picture_sources};

use animation::parse_animation;
use codeblock::lower_codeblock;
use containers::{lower_box, lower_container, lower_grid, lower_unknown};
use form::{lower_fieldset, lower_input, lower_label, lower_meter, lower_progress};
use media::{lower_icon, lower_image, lower_media, lower_model3d, lower_picture, lower_svg};
use shapes::{
    lower_chart, lower_connector, lower_diagram, lower_divider, lower_math, lower_shape,
    lower_smartart, lower_zoom,
};
use table::lower_table;
use text::{lower_anchor, lower_bullets, lower_text_element, lower_text_node};

/// Boolean attribute that is true when present-and-empty or `"true"`, false otherwise.
pub(super) fn attr_flag(el: &Element, key: &str) -> bool {
    el.attrs
        .get(key)
        .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

pub(super) fn attr_lowercase(el: &Element, key: &str) -> Option<String> {
    el.attrs.get(key).map(|s| s.to_ascii_lowercase())
}

pub(super) fn attr_pt(el: &Element, key: &str) -> Option<f32> {
    el.attrs
        .get(key)
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
}

pub(super) fn lower_node(dom: &DomNode) -> Result<Option<Node>, ParseError> {
    match dom {
        DomNode::Text(t) | DomNode::LocatedText { text: t, .. } => Ok(lower_text_node(t)),
        DomNode::Element(el) => lower_element(el),
    }
}

pub(super) fn lower_element(el: &Element) -> Result<Option<Node>, ParseError> {
    if let Some(node) = lower_smartart(el) {
        return Ok(Some(node));
    }
    match el.tag.as_str() {
        "row" => lower_container(el, "row", |children| NodeKind::Row { children }),
        "col" | "column" => lower_container(el, "column", |children| NodeKind::Column { children }),
        "grid" => lower_grid(el).map(Some),
        "stack" => lower_container(el, "stack", |children| NodeKind::Stack { children }),
        "details" if el.attrs.contains_key("static") && !el.attrs.contains_key("open") => {
            let summary = el.children.iter().find_map(|child| match child {
                DomNode::Element(summary) if summary.tag == "summary" => Some(summary),
                _ => None,
            });
            let children = match summary {
                Some(summary) => lower_element(summary)?.into_iter().collect(),
                None => lower_text_node("Details").into_iter().collect(),
            };
            Ok(Some(build_ir_node(
                el,
                "details",
                NodeKind::Box { children },
            )))
        }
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
        "model3d" => lower_model3d(el).map(Some),
        "video" => lower_media(el, MediaKind::Video).map(Some),
        "audio" => lower_media(el, MediaKind::Audio).map(Some),
        "track" => Err(ParseError::Html {
            line: el.span.line,
            col: el.span.col,
            message: "<track> requires a <video> parent".into(),
        }),
        "chart" => lower_chart(el).map(Some),
        "table" => Ok(Some(lower_table(el))),
        "zoom" => Ok(Some(lower_zoom(el))),
        "style" | "script" | "notes" => Ok(None),
        _ => lower_unknown(el).map(Some),
    }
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
    // `placeholder="none"` binds nothing; it keeps `<deck bind="auto">` from binding the element.
    let opt_out = placeholder
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("none"));
    let placeholder = placeholder.filter(|_| !opt_out);

    let animate = parse_animation(el);
    let mut attrs = el.attrs.clone();
    for name in CONSUMED_ATTRS {
        // Preserve an invalid request for diagnostics and native inspection.
        if name != "animate" || animate.is_some() {
            attrs.remove(name);
        }
    }
    if opt_out {
        attrs.insert("placeholder".to_owned(), "none".to_owned());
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
