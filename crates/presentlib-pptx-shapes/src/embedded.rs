//! Emitters for nodes backed by extra package parts: pictures, charts and SmartArt diagrams.

use std::collections::HashMap;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use presentlib_ir::captions::{CaptionPlacement, CaptionTrack, TRACK_RELATIONSHIP, valid_webvtt};
use presentlib_ir::{ChartSpec, MediaKind, SmartArtSpec};
use presentlib_layout::LayoutNode;

use presentlib_pptx_core::parts::{
    ChartPart, DiagramPart, add_rel, diagram_drawing_rel_type, office_rel_type,
};
use presentlib_pptx_core::{MediaTiming, SlideEmitter};

use presentlib_pptx_core::drawingml::object_properties;

use crate::charts::{chart_graphic_frame_xml, chartex_graphic_frame_xml};
use crate::shapes::{MediaPictureInputs, emit_media_picture, emit_picture, emit_svg_picture};
use crate::smartart::{DiagramRelIds, smartart_graphic_frame_xml};
use crate::svg_fit::fit_svg_to_frame;
use crate::svg_png::{generate_media_poster_png, rasterize_svg_fallback_with_fonts};

/// Corner radius (pt) SmartArt shapes use when the node does not set one.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;

/// Relationship ids for the four SmartArt parts the graphic frame references.
struct DiagramRids {
    data: String,
    layout: String,
    quick_style: String,
    colors: String,
    drawing: String,
}

fn smartart_style_ctx(ln: &LayoutNode) -> presentlib_smartart::SmartArtStyleCtx {
    let style = &ln.style;
    let gap_pt = if style.column_gap > 0.0 {
        Some(style.column_gap)
    } else if style.row_gap > 0.0 {
        Some(style.row_gap)
    } else {
        None
    };
    presentlib_smartart::SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt: if style.border_radius > 0.0 {
            style.border_radius
        } else {
            SMARTART_DEFAULT_RADIUS_PT
        },
        gap_pt,
    }
}

/// Embed a local image and emit a `<p:pic>`; silently skipped when the file is unreadable.
pub fn emit_image(em: &mut SlideEmitter<'_>, ln: &LayoutNode, src: &str) {
    if src.is_empty()
        || ln
            .image_content_rect
            .is_some_and(|rect| rect.width <= 0.0 || rect.height <= 0.0)
    {
        return;
    }
    if ln.node.tag == "diagram-raster"
        && let Some(png) = src.strip_prefix("data:image/png;base64,")
        && let Ok(bytes) = BASE64_STANDARD.decode(png)
    {
        let target = em.parts.embed_media_bytes("png", bytes);
        let rid = add_rel(&mut em.rels, office_rel_type("image"), target, false);
        let id = em.alloc_id();
        emit_picture(em, id, ln, &rid);
        return;
    }
    if src.to_ascii_lowercase().ends_with(".svg")
        && let Some(raw_svg) = em.assets.read_text(src)
    {
        emit_svg(em, ln, &raw_svg);
        return;
    }
    let Some(target) = em.parts.embed_media_from(em.assets, src) else {
        return;
    };
    let rid = add_rel(&mut em.rels, office_rel_type("image"), target, false);
    let id = em.alloc_id();
    emit_picture(em, id, ln, &rid);
}

/// Embed an inline `<svg>` as native `asvg:svgBlip` plus a pure-Rust rasterized PNG fallback.
pub fn emit_svg(em: &mut SlideEmitter<'_>, ln: &LayoutNode, raw_svg: &str) {
    if !presentlib_ir::security::safe_svg(raw_svg) {
        return;
    }
    let fallback = (ln.node.tag == "diagram-vector")
        .then(|| ln.node.attrs.get("fallback-png"))
        .flatten()
        .and_then(|png| BASE64_STANDARD.decode(png).ok());
    let mut frame = ln.picture_frame();
    if ln.image_content_rect.is_none()
        && ln.image_src_rect.is_none()
        && (ln.node.tag == "svg"
            || matches!(
                ln.node.kind,
                presentlib_ir::NodeKind::Image {
                    fit: presentlib_ir::ImageFit::Contain,
                    ..
                }
            ))
        && let Some(visible) = crate::svg_fit::meet_frame(raw_svg, frame)
    {
        frame = visible;
    }
    let fitted = fit_svg_to_frame(raw_svg, frame.width, frame.height);
    let svg = fitted.as_deref().unwrap_or(raw_svg);
    let rasterized = if fallback.is_none() {
        let mut fonts = cosmic_text::FontSystem::new();
        rasterize_svg_fallback_with_fonts(svg, frame.width, frame.height, &mut fonts).0
    } else {
        Vec::new()
    };
    let png_bytes = fallback.unwrap_or(rasterized);
    let png_target = em.parts.embed_media_bytes("png", png_bytes);
    let svg_target = em.parts.embed_media_bytes("svg", svg.as_bytes().to_vec());
    let png_rid = add_rel(&mut em.rels, office_rel_type("image"), png_target, false);
    let svg_rid = add_rel(&mut em.rels, office_rel_type("image"), svg_target, false);
    let id = em.alloc_id();
    emit_svg_picture(em, id, ln, frame, &png_rid, &svg_rid);
}

/// Render a built-in `<icon>` into SVG and emit it as native `asvg:svgBlip` + PNG fallback.
pub fn emit_icon(em: &mut SlideEmitter<'_>, ln: &LayoutNode, name: &str, stroke_width: f32) {
    let size = ln.rect.width.min(ln.rect.height).max(12.0);
    let hex = format!("#{}", ln.style.color.to_ooxml_hex());
    let Some(svg) = presentlib_ir::icons::render_icon_svg(name, &hex, stroke_width, size) else {
        return;
    };
    emit_svg(em, ln, &svg);
}

#[derive(Debug, Clone, Copy)]
pub struct MediaInputs<'a> {
    pub ln: &'a LayoutNode,
    pub kind: MediaKind,
    pub src: &'a str,
    pub poster: Option<&'a str>,
    pub autoplay: bool,
    pub loop_playback: bool,
    pub muted: bool,
    pub caption_placement: CaptionPlacement,
    pub tracks: &'a [CaptionTrack],
}

/// Embed a `<video>` or `<audio>` file with poster frame and PowerPoint media relationships.
pub fn emit_media(em: &mut SlideEmitter<'_>, inputs: &MediaInputs<'_>) {
    if inputs.src.is_empty() {
        return;
    }
    let Some((media_target, _ext)) = em
        .parts
        .embed_named_media_from(em.assets, inputs.src, "media")
    else {
        return;
    };
    let caption_relationships: Vec<_> = inputs
        .tracks
        .iter()
        .filter_map(|track| {
            let bytes = em.assets.read(&track.src)?;
            if !valid_webvtt(&bytes) {
                return None;
            }
            let target = em.parts.embed_media_bytes("vtt", bytes);
            let rid = add_rel(&mut em.rels, TRACK_RELATIONSHIP.into(), target, false);
            Some((track, rid))
        })
        .collect();
    let id = emit_media_with_target(
        em,
        inputs.ln,
        inputs.kind,
        inputs.poster,
        media_target,
        inputs.caption_placement,
        &caption_relationships,
    );
    if inputs.autoplay || inputs.loop_playback || inputs.muted {
        em.media_timing.push(MediaTiming {
            spid: id,
            is_video: inputs.kind == MediaKind::Video,
            autoplay: inputs.autoplay,
            loop_playback: inputs.loop_playback,
            muted: inputs.muted,
        });
    }
}

/// Add an editable media picture for an embedded background track.
pub fn emit_background_audio(
    em: &mut SlideEmitter<'_>,
    src: &str,
    width_pt: f32,
    height_pt: f32,
) -> Option<u32> {
    let target = em
        .parts
        .embed_sound(em.assets, src, presentlib_ir::audio::AudioUse::Music)?;
    let size = 28.0_f32.min(width_pt).min(height_pt);
    let mut node = presentlib_ir::Node::new("audio", presentlib_ir::NodeKind::Spacer);
    node.id = Some("Background audio".into());
    let icon = LayoutNode::leaf(
        presentlib_layout::Rect {
            x: (width_pt - size - 8.0).max(0.0),
            y: (height_pt - size - 8.0).max(0.0),
            width: size,
            height: size,
        },
        node,
        presentlib_style::ComputedStyle::root_default(em.theme),
        12.0,
    );
    Some(emit_media_with_target(
        em,
        &icon,
        MediaKind::Audio,
        None,
        target,
        CaptionPlacement::Media,
        &[],
    ))
}

fn emit_media_with_target(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    kind: MediaKind,
    poster: Option<&str>,
    media_target: String,
    caption_placement: CaptionPlacement,
    captions: &[(&CaptionTrack, String)],
) -> u32 {
    let is_video = kind == MediaKind::Video;
    let poster_target = poster
        .and_then(|p| em.parts.embed_media_from(em.assets, p))
        .unwrap_or_else(|| {
            let bytes = generate_media_poster_png(is_video, ln.rect.width, ln.rect.height);
            em.parts.embed_media_bytes("png", bytes)
        });
    let poster_rid = add_rel(&mut em.rels, office_rel_type("image"), poster_target, false);
    let rel_kind = if is_video { "video" } else { "audio" };
    let media_link_rid = add_rel(
        &mut em.rels,
        office_rel_type(rel_kind),
        media_target.clone(),
        false,
    );
    let media_embed_rid = add_rel(
        &mut em.rels,
        "http://schemas.microsoft.com/office/2007/relationships/media".to_string(),
        media_target,
        false,
    );
    let id = em.alloc_id();
    emit_media_picture(
        em,
        &MediaPictureInputs {
            id,
            ln,
            poster_rid: &poster_rid,
            media_link_rid: &media_link_rid,
            media_embed_rid: &media_embed_rid,
            is_video,
            caption_placement,
            captions,
        },
    );
    id
}

/// Build a native chart part (with embedded workbook) and emit its graphic frame.
pub fn emit_chart(em: &mut SlideEmitter<'_>, ln: &LayoutNode, spec: &ChartSpec) {
    let chart_idx = em.parts.charts.len() + 1;
    let is_chartex = spec.chart_ex.is_some();
    let result = if is_chartex {
        presentlib_charts::build_themed_chartex(spec, chart_idx, em.theme)
    } else {
        presentlib_charts::build_ooxml_chart_with_size(
            spec,
            chart_idx,
            em.theme,
            [ln.rect.width, ln.rect.height],
        )
    };
    let Ok(pkg) = result else {
        return;
    };
    let prefix = if is_chartex { "chartEx" } else { "chart" };
    em.parts.charts.push(ChartPart {
        zip_path: format!("ppt/charts/{prefix}{chart_idx}.xml"),
        rels_zip_path: format!("ppt/charts/_rels/{prefix}{chart_idx}.xml.rels"),
        xlsx_zip_path: format!("ppt/embeddings/chart{chart_idx}.xlsx"),
        xml: pkg.chart_xml,
        rels_xml: pkg.chart_rels_xml,
        xlsx_bytes: pkg.xlsx_bytes,
        drawing_xml: pkg.drawing_xml,
        chartex_styles: is_chartex
            .then(|| presentlib_charts::build_themed_chartex_styles(spec, em.theme)),
    });
    let rid = add_rel(
        &mut em.rels,
        if is_chartex {
            "http://schemas.microsoft.com/office/2014/relationships/chartEx".into()
        } else {
            office_rel_type("chart")
        },
        format!("../charts/{prefix}{chart_idx}.xml"),
        false,
    );
    let cid = em.alloc_id();
    let props = object_properties(cid, "chart", &ln.node);
    let frame = if is_chartex {
        chartex_graphic_frame_xml(props, ln, &rid)
    } else {
        chart_graphic_frame_xml(props, ln, &rid)
    };
    em.out.push_str(&frame);
    crate::chart_callouts::emit(em, ln, spec);
}

/// Lay out a SmartArt diagram, register its five parts and emit its graphic frame.
pub fn emit_smartart(em: &mut SlideEmitter<'_>, ln: &LayoutNode, spec: &SmartArtSpec) {
    let diagram_idx = em.parts.diagrams.len() + 1;
    let layout = presentlib_smartart::compute_layout(
        spec,
        ln.rect.width,
        ln.rect.height,
        &smartart_style_ctx(ln),
        em.theme,
    );

    let rids = add_diagram_rels(em, diagram_idx);

    // Embed any local images referenced by SmartArt items into ppt/media/.
    let media_targets: HashMap<_, _> = layout
        .image_sources()
        .into_iter()
        .filter_map(|src| {
            em.parts
                .embed_media_from(em.assets, &src)
                .map(|target| (src, target))
        })
        .collect();

    let pkg = presentlib_smartart::build_ooxml_smartart_at_size(
        spec,
        &layout,
        &rids.drawing,
        &media_targets,
        em.theme,
        (ln.rect.width, ln.rect.height),
    );
    em.parts.diagrams.push(DiagramPart {
        index: diagram_idx,
        data_xml: pkg.data_xml,
        layout_xml: pkg.layout_xml,
        colors_xml: pkg.colors_xml,
        quick_style_xml: pkg.quick_style_xml,
        drawing_xml: pkg.drawing_xml,
        drawing_rels_xml: pkg.drawing_rels_xml,
        data_rels_xml: pkg.data_rels_xml,
    });

    let gid = em.alloc_id();
    let frame_rids = DiagramRelIds {
        data: &rids.data,
        layout: &rids.layout,
        quick_style: &rids.quick_style,
        colors: &rids.colors,
    };
    em.out.push_str(&smartart_graphic_frame_xml(
        object_properties(gid, &format!("SmartArt {diagram_idx}"), &ln.node),
        ln.rect,
        &frame_rids,
    ));
}

fn add_diagram_part_rel(em: &mut SlideEmitter<'_>, rel_type: String, target: String) -> String {
    add_rel(&mut em.rels, rel_type, target, false)
}

fn add_diagram_rels(em: &mut SlideEmitter<'_>, idx: usize) -> DiagramRids {
    DiagramRids {
        data: add_diagram_part_rel(
            em,
            office_rel_type("diagramData"),
            format!("../diagrams/data{idx}.xml"),
        ),
        layout: add_diagram_part_rel(
            em,
            office_rel_type("diagramLayout"),
            format!("../diagrams/layout{idx}.xml"),
        ),
        quick_style: add_diagram_part_rel(
            em,
            office_rel_type("diagramQuickStyle"),
            format!("../diagrams/quickStyle{idx}.xml"),
        ),
        colors: add_diagram_part_rel(
            em,
            office_rel_type("diagramColors"),
            format!("../diagrams/colors{idx}.xml"),
        ),
        drawing: add_diagram_part_rel(
            em,
            diagram_drawing_rel_type(),
            format!("../diagrams/drawing{idx}.xml"),
        ),
    }
}
