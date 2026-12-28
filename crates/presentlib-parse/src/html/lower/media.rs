use presentlib_ir::text::xml_escape_with_apos;
use presentlib_ir::{
    Diagnostic, DiagnosticLevel, ImageFit, MediaKind, Node, NodeKind, RawElement as Element,
    RawNode as DomNode, SlideSize,
};

use super::super::inline::collect_raw_text;
use super::super::util::parse_crop_rect;
use super::{attr_flag, attr_lowercase, build_ir_node};

pub(super) fn lower_image(el: &Element) -> Node {
    let src = el.attrs.get("src").cloned().unwrap_or_default();
    let fit = match attr_lowercase(el, "fit").as_deref() {
        Some("cover") => ImageFit::Cover,
        Some("stretch") => ImageFit::Stretch,
        _ => ImageFit::Contain,
    };
    let crop = el.attrs.get("crop").and_then(|s| parse_crop_rect(s));
    build_ir_node(el, "image", NodeKind::Image { src, fit, crop })
}

/// Resolve art direction once the template and deck have established the slide size.
pub(in crate::html) fn select_picture_sources(
    nodes: &mut [DomNode],
    size: SlideSize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for node in nodes {
        let DomNode::Element(element) = node else {
            continue;
        };
        if element.tag == "picture" {
            element.children.retain(|child| {
                let DomNode::Element(source) = child else {
                    return true;
                };
                let Some(media) = source.attrs.get("media").filter(|_| source.tag == "source")
                else {
                    return true;
                };
                if media.trim().is_empty() {
                    return true;
                }
                let Some(query) = crate::css::parse_media(media) else {
                    diagnostics.push(Diagnostic {
                        level: DiagnosticLevel::Advisory,
                        slide: None,
                        node_id: None,
                        span: Some(source.span),
                        message: format!("unsupported <source> media query `{media}`"),
                    });
                    return false;
                };
                query.iter().any(|branch| {
                    branch
                        .iter()
                        .all(|test| test.matches(size.width_pt, size.height_pt))
                })
            });
        }
        select_picture_sources(&mut element.children, size, diagnostics);
    }
}

pub(super) fn lower_picture(el: &Element) -> Node {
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

pub(super) fn lower_svg(el: &Element) -> Node {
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

pub(super) fn lower_icon(el: &Element) -> Node {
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

pub(super) fn lower_media(el: &Element, kind: MediaKind) -> Node {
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
