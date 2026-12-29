use presentlib_ir::captions::{CaptionKind, CaptionPlacement, CaptionTrack};
use presentlib_ir::text::xml_escape_with_apos;
use presentlib_ir::{
    Diagnostic, DiagnosticLevel, ImageFit, MediaKind, Node, NodeKind, RawElement as Element,
    RawNode as DomNode, SlideSize,
};

use super::super::util::parse_crop_rect;
use super::super::{Files, inline::collect_raw_text};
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
    let selected_source = el.children.iter().find_map(|c| {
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
        let has_candidates = child
            .attrs
            .get("srcset")
            .is_some_and(|value| !value.trim().is_empty());
        let has_source = child
            .attrs
            .get("src")
            .is_some_and(|value| !value.trim().is_empty());
        (has_candidates || has_source).then_some(child)
    });
    let source_set = selected_source
        .and_then(|source| source.attrs.get("srcset"))
        .filter(|value| !value.trim().is_empty());
    let source_src = selected_source
        .and_then(|source| source.attrs.get("src"))
        .filter(|value| !value.trim().is_empty());
    let fallback_src = fallback_img
        .and_then(|img| img.attrs.get("src"))
        .filter(|value| !value.trim().is_empty());
    let src = source_src
        .or(fallback_src)
        .cloned()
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
    if let Some(srcset) =
        source_set.or_else(|| fallback_img.and_then(|img| img.attrs.get("srcset")))
    {
        node.attrs.insert("srcset".to_string(), srcset.clone());
    }
    if let Some(sizes) = selected_source
        .and_then(|source| source.attrs.get("sizes"))
        .filter(|value| !value.trim().is_empty())
        .or_else(|| fallback_img.and_then(|img| img.attrs.get("sizes")))
    {
        node.attrs.insert("sizes".to_string(), sizes.clone());
    }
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

pub(in crate::html) fn select_media_sources(
    nodes: &mut [DomNode],
    files: &Files<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for node in nodes {
        let DomNode::Element(element) = node else {
            continue;
        };
        if matches!(element.tag.as_str(), "video" | "audio") && !element.attrs.contains_key("src") {
            let mut unavailable = 0usize;
            let mut unsupported = 0usize;
            let selected = element.children.iter().find_map(|child| {
                let DomNode::Element(source) = child else {
                    return None;
                };
                if source.tag != "source" {
                    return None;
                }
                let src = source.attrs.get("src").map_or("", |value| value.trim());
                let mime = source.attrs.get("type").map(String::as_str);
                if !supported_media_source(&element.tag, src, mime) {
                    unsupported += 1;
                    return None;
                }
                let resolved = files.available_media_source(src, source.source_file.as_deref());
                unavailable += usize::from(resolved.is_none());
                resolved
            });
            if let Some(src) = selected {
                element.attrs.insert("src".to_owned(), src);
            } else {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: None,
                    node_id: None,
                    span: Some(element.span),
                    message: format!(
                        "missing-asset: <{}> has no usable local <source> ({unavailable} unavailable, {unsupported} unsupported)",
                        element.tag
                    ),
                });
            }
        }
        select_media_sources(&mut element.children, files, diagnostics);
    }
}

fn supported_media_source(tag: &str, src: &str, mime: Option<&str>) -> bool {
    let extension = std::path::Path::new(src)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let content_types: &[&str] = match (tag, extension.as_str()) {
        ("video", "mp4") => &["video/mp4"],
        ("video", "webm") => &["video/webm"],
        ("video", "mov") => &["video/quicktime"],
        ("audio", "mp3") => &["audio/mpeg"],
        ("audio", "wav") => &["audio/wav", "audio/x-wav", "audio/wave"],
        ("audio", "m4a") => &["audio/mp4", "audio/x-m4a"],
        ("audio", "ogg") => &["audio/ogg"],
        _ => return false,
    };
    mime.is_none_or(|mime| {
        let media_type = mime.split(';').next().unwrap_or_default().trim();
        content_types
            .iter()
            .any(|expected| expected.eq_ignore_ascii_case(media_type))
    })
}

pub(super) fn lower_media(el: &Element, kind: MediaKind) -> Result<Node, crate::ParseError> {
    let src = el.attrs.get("src").cloned().unwrap_or_default();
    let poster = el.attrs.get("poster").cloned();
    let autoplay = attr_flag(el, "autoplay");
    let loop_playback = attr_flag(el, "loop");
    let muted = attr_flag(el, "muted");
    let caption_placement = lower_caption_placement(el, kind)?;
    let tag = match kind {
        MediaKind::Video => "video",
        MediaKind::Audio => "audio",
    };
    let tracks = lower_caption_tracks(el, kind)?;
    Ok(build_ir_node(
        el,
        tag,
        NodeKind::Media {
            kind,
            src,
            poster,
            autoplay,
            loop_playback,
            muted,
            caption_placement,
            tracks,
        },
    ))
}

fn lower_caption_placement(
    el: &Element,
    kind: MediaKind,
) -> Result<CaptionPlacement, crate::ParseError> {
    let Some(value) = attr_lowercase(el, "caption-placement") else {
        return Ok(CaptionPlacement::Media);
    };
    if kind != MediaKind::Video {
        return Err(crate::ParseError::Html {
            line: el.span.line,
            col: el.span.col,
            message: "caption-placement is only supported on <video>".into(),
        });
    }
    match value.as_str() {
        "media" => Ok(CaptionPlacement::Media),
        "slide" => Ok(CaptionPlacement::Slide),
        _ => Err(crate::ParseError::Html {
            line: el.span.line,
            col: el.span.col,
            message: format!("<video> caption-placement must be `media` or `slide`, got `{value}`"),
        }),
    }
}

fn lower_caption_tracks(
    el: &Element,
    kind: MediaKind,
) -> Result<Vec<CaptionTrack>, crate::ParseError> {
    let mut tracks = Vec::new();
    for child in &el.children {
        let DomNode::Element(track) = child else {
            continue;
        };
        if track.tag != "track" {
            continue;
        }
        let error = |message: &str| crate::ParseError::Html {
            line: track.span.line,
            col: track.span.col,
            message: message.into(),
        };
        if kind != MediaKind::Video {
            return Err(error("<track> requires a <video> parent"));
        }
        let kind = match attr_lowercase(track, "kind").as_deref() {
            None | Some("subtitles") => CaptionKind::Subtitles,
            Some("captions") => CaptionKind::Captions,
            _ => return Err(error("<track> kind must be captions or subtitles")),
        };
        let src = track
            .attrs
            .get("src")
            .filter(|path| {
                !presentlib_ir::is_external_reference(path)
                    && path.to_ascii_lowercase().ends_with(".vtt")
            })
            .ok_or_else(|| error("<track> requires a local .vtt src"))?;
        let label = track
            .attrs
            .get("label")
            .filter(|label| !label.trim().is_empty())
            .ok_or_else(|| error("<track> requires a label"))?;
        let default = attr_flag(track, "default");
        if default && tracks.iter().any(|track: &CaptionTrack| track.default) {
            return Err(error("only one <track> per video may be default"));
        }
        tracks.push(CaptionTrack {
            src: src.clone(),
            label: label.clone(),
            language: track
                .attrs
                .get("srclang")
                .filter(|tag| !tag.is_empty())
                .cloned(),
            kind,
            default,
        });
    }
    Ok(tracks)
}

pub(super) fn lower_model3d(el: &Element) -> Result<Node, crate::ParseError> {
    use presentlib_ir::model3d::ModelRotation;
    let error = |message: &str| crate::ParseError::Html {
        line: el.span.line,
        col: el.span.col,
        message: message.into(),
    };
    let file = |name: &str, extension: &str| {
        el.attrs
            .get(name)
            .filter(|path| path.to_ascii_lowercase().ends_with(extension))
            .cloned()
    };
    let src = file("src", ".glb").ok_or_else(|| error("<model3d> requires a local .glb src"))?;
    let poster =
        file("poster", ".png").ok_or_else(|| error("<model3d> requires a local .png poster"))?;
    let degrees = |name: &str| {
        el.attrs
            .get(name)
            .map_or(Some(0.0), |value| value.parse::<f64>().ok())
            .ok_or_else(|| error("<model3d> angles must be numbers in degrees"))
    };
    let rotation =
        ModelRotation::from_degrees(degrees("pitch")?, degrees("yaw")?, degrees("roll")?)
            .ok_or_else(|| error("<model3d> angles must be within -360 and 360 degrees"))?;
    let view = el
        .attrs
        .get("native-view")
        .map(|value| {
            serde_json::from_str::<presentlib_ir::model3d::ModelView>(value)
                .ok()
                .filter(|view| view.is_valid())
                .ok_or_else(|| error("<model3d> has an invalid native-view"))
        })
        .transpose()?;
    Ok(build_ir_node(
        el,
        "model3d",
        NodeKind::Model3d {
            src,
            poster,
            rotation,
            view,
        },
    ))
}
