//! Picture shapes: plain images, SVG pictures with a PNG fallback, and media posters.

use presentlib_ir::captions::{
    CaptionKind, CaptionPlacement, CaptionTrack, TRACK_INFO_URI, TRACK_NAMESPACE,
    TRACK_OPTIONS_NAMESPACE, TRACK_OPTIONS_URI,
};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_ir::freeform::{NATIVE_ATTRIBUTE, NativeGeometryMetadata};
use presentlib_ir::picture_mask::PictureMaskCommand;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    RECT_GEOM, effect_xml, node_name, nv_pr_with_placeholder, prst_geom_xml, rounded_custom_geom,
    xfrm_xml_at,
};

/// Radius fraction of the shorter side above which a rounded picture is clipped to an ellipse.
const ELLIPSE_RADIUS_RATIO: f32 = 0.49;

/// The parts of a `<p:pic>` that differ between plain, SVG and media pictures.
struct PicContent<'a> {
    frame: presentlib_layout::Rect,
    id: u32,
    name: &'a str,
    blip: El,
    src_rect: Option<El>,
    nv_pr: El,
}

fn picture_src_rect(ln: &LayoutNode) -> Option<El> {
    ln.image_src_rect.map(|[t, r, b, l]| {
        let pct = |f: f32| (f * presentlib_ir::units::OOXML_PCT_UNITS).round() as i64;
        El::new("a:srcRect")
            .attr("l", pct(l))
            .attr("t", pct(t))
            .attr("r", pct(r))
            .attr("b", pct(b))
    })
}

fn picture_geom_xml(ln: &LayoutNode) -> String {
    if let Some(mask) = ln.picture_mask() {
        let paths = mask.paths.iter().map(|source| {
            source.commands.iter().fold(
                El::new("a:path")
                    .attr("w", mask.width)
                    .attr("h", mask.height),
                |path, command| match command {
                    PictureMaskCommand::MoveTo((x, y)) => path.child(
                        El::new("a:moveTo").child(El::new("a:pt").attr("x", *x).attr("y", *y)),
                    ),
                    PictureMaskCommand::LineTo((x, y)) => path.child(
                        El::new("a:lnTo").child(El::new("a:pt").attr("x", *x).attr("y", *y)),
                    ),
                    PictureMaskCommand::QuadraticTo {
                        control: (cx, cy),
                        to: (x, y),
                    } => path.child(El::new("a:quadBezTo").children([
                        El::new("a:pt").attr("x", *cx).attr("y", *cy),
                        El::new("a:pt").attr("x", *x).attr("y", *y),
                    ])),
                    PictureMaskCommand::CubicTo {
                        control_1: (x1, y1),
                        control_2: (x2, y2),
                        to: (x, y),
                    } => path.child(El::new("a:cubicBezTo").children([
                        El::new("a:pt").attr("x", *x1).attr("y", *y1),
                        El::new("a:pt").attr("x", *x2).attr("y", *y2),
                        El::new("a:pt").attr("x", *x).attr("y", *y),
                    ])),
                    PictureMaskCommand::ArcTo {
                        width_radius,
                        height_radius,
                        start_angle,
                        sweep_angle,
                    } => path.child(
                        El::new("a:arcTo")
                            .attr("wR", *width_radius)
                            .attr("hR", *height_radius)
                            .attr("stAng", *start_angle)
                            .attr("swAng", *sweep_angle),
                    ),
                    PictureMaskCommand::Close => path.child(El::new("a:close")),
                },
            )
        });
        let native = ln
            .node
            .attrs
            .get(NATIVE_ATTRIBUTE)
            .and_then(|value| NativeGeometryMetadata::parse(value));
        return El::new("a:custGeom")
            .children(super::geometry::native_geometry_elements(
                native.as_ref(),
                true,
            ))
            .child(El::new("a:pathLst").children(paths))
            .to_xml();
    }
    let rect = ln.picture_frame();
    if let Some(custom) = rounded_custom_geom(&ln.style, rect) {
        return custom;
    }
    let r = ln.style.border_radius;
    if r <= 0.0 {
        return RECT_GEOM.to_string();
    }
    let min_side = rect.width.min(rect.height).max(1.0);
    if r >= min_side * ELLIPSE_RADIUS_RATIO {
        prst_geom_xml("ellipse", 0.0, rect.width, rect.height)
    } else {
        prst_geom_xml("roundRect", r, rect.width, rect.height)
    }
}

/// Assemble and emit a `<p:pic>` from the parts that vary per picture kind.
fn emit_pic(em: &mut SlideEmitter<'_>, ln: &LayoutNode, content: PicContent<'_>) {
    let nv_pic_pr = El::new("p:nvPicPr")
        .child(em.shape_props(content.id, content.name, ln))
        .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
        .child(content.nv_pr);
    let blip_fill = El::new("p:blipFill")
        .child(content.blip)
        .child_opt(content.src_rect)
        .child(El::new("a:stretch").child(El::new("a:fillRect")));
    let mut sp_pr = El::new("p:spPr")
        .raw(xfrm_xml_at(ln, content.frame))
        .raw(picture_geom_xml(ln));
    if let Some(shadow) = ln.style.picture_drop_shadow {
        let mut style = ln.style.clone();
        style.box_shadow = Some(shadow);
        style.inner_shadow = None;
        sp_pr = sp_pr.raw(effect_xml(&style));
    }
    let pic = El::new("p:pic")
        .child(nv_pic_pr)
        .child(blip_fill)
        .child(sp_pr);
    em.out.push_str(&pic.to_xml());
}

pub fn emit_picture(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode, rid: &str) {
    emit_pic(
        em,
        ln,
        PicContent {
            frame: ln.picture_frame(),
            id,
            name: node_name(ln, "image"),
            blip: El::new("a:blip").attr("r:embed", rid),
            src_rect: picture_src_rect(ln),
            nv_pr: nv_pr_with_placeholder(ln.placeholder_match.as_ref()),
        },
    );
}

pub fn emit_svg_picture(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    frame: presentlib_layout::Rect,
    png_rid: &str,
    svg_rid: &str,
) {
    let blip = El::new("a:blip").attr("r:embed", png_rid).child(
        El::new("a:extLst").child(
            El::new("a:ext")
                .attr("uri", "{96DAC541-7B7A-43D3-8B79-37D633B846F1}")
                .child(
                    El::new("asvg:svgBlip")
                        .attr(
                            "xmlns:asvg",
                            "http://schemas.microsoft.com/office/drawing/2016/SVG/main",
                        )
                        .attr("r:embed", svg_rid),
                ),
        ),
    );
    emit_pic(
        em,
        ln,
        PicContent {
            frame,
            id,
            name: node_name(ln, "svg"),
            blip,
            src_rect: picture_src_rect(ln),
            nv_pr: nv_pr_with_placeholder(ln.placeholder_match.as_ref()),
        },
    );
}

#[derive(Debug, Clone, Copy)]
pub struct MediaPictureInputs<'a> {
    pub id: u32,
    pub ln: &'a LayoutNode,
    pub poster_rid: &'a str,
    pub media_link_rid: &'a str,
    pub media_embed_rid: &'a str,
    pub is_video: bool,
    pub caption_placement: CaptionPlacement,
    pub captions: &'a [(&'a CaptionTrack, String)],
}

pub fn emit_media_picture(em: &mut SlideEmitter<'_>, inputs: &MediaPictureInputs<'_>) {
    let media_tag = if inputs.is_video {
        "a:videoFile"
    } else {
        "a:audioFile"
    };
    let default_name = if inputs.is_video { "video" } else { "audio" };
    let mut media = El::new("p14:media")
        .attr(
            "xmlns:p14",
            "http://schemas.microsoft.com/office/powerpoint/2010/main",
        )
        .attr("r:embed", inputs.media_embed_rid);
    if !inputs.captions.is_empty() {
        media = media.child(caption_extensions(em.sctx.slide_num, inputs));
    }
    let nv_pr = nv_pr_with_placeholder(inputs.ln.placeholder_match.as_ref())
        .child(El::new(media_tag).attr("r:link", inputs.media_link_rid))
        .child(
            El::new("p:extLst").child(
                El::new("p:ext")
                    .attr("uri", "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}")
                    .child(media),
            ),
        );
    emit_pic(
        em,
        inputs.ln,
        PicContent {
            frame: inputs.ln.picture_frame(),
            id: inputs.id,
            name: node_name(inputs.ln, default_name),
            blip: El::new("a:blip").attr("r:embed", inputs.poster_rid),
            src_rect: None,
            nv_pr,
        },
    );
}

/// Native WebVTT tracks, with an extension for HTML-only round-trip metadata.
fn caption_extensions(slide: usize, inputs: &MediaPictureInputs<'_>) -> El {
    let mut list = El::new("p173:trackLst");
    let mut html = El::new("pl:trackOptions").attr("xmlns:pl", TRACK_OPTIONS_NAMESPACE);
    let mut has_html_options = false;
    for (index, (caption, rid)) in inputs.captions.iter().enumerate() {
        let id = format!(
            "{{C4780F47-{:04X}-{:04X}-{:04X}-{:012X}}}",
            slide >> 16,
            slide & 0xFFFF,
            index,
            inputs.id
        );
        let mut track = El::new("p173:track")
            .attr("id", &id)
            .attr("label", &caption.label)
            .attr("r:embed", rid);
        if let Some(language) = &caption.language {
            track = track.attr("lang", language);
        }
        list = list.child(track);
        if caption.kind == CaptionKind::Subtitles || caption.default {
            has_html_options = true;
            html = html.child(
                El::new("pl:trackOption")
                    .attr("id", &id)
                    .attr("kind", caption.kind.as_str())
                    .attr("default", if caption.default { "1" } else { "0" }),
            );
        }
    }
    let mut extensions = El::new("p14:extLst").child(
        El::new("p:ext").attr("uri", TRACK_INFO_URI).child(
            El::new("p173:tracksInfo")
                .attr("xmlns:p173", TRACK_NAMESPACE)
                .attr("displayLoc", inputs.caption_placement.as_str())
                .child(list),
        ),
    );
    if has_html_options {
        extensions = extensions.child(El::new("p:ext").attr("uri", TRACK_OPTIONS_URI).child(html));
    }
    extensions
}
