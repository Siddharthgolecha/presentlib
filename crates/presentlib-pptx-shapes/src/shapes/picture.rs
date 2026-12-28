//! Picture shapes: plain images, SVG pictures with a PNG fallback, and media posters.

use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    RECT_GEOM, node_name, nv_pr_with_placeholder, prst_geom_xml, rounded_custom_geom, xfrm_xml_at,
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
        let pct =
            |f: f32| (f.clamp(0.0, 0.99) * presentlib_ir::units::OOXML_PCT_UNITS).round() as i64;
        El::new("a:srcRect")
            .attr("l", pct(l))
            .attr("t", pct(t))
            .attr("r", pct(r))
            .attr("b", pct(b))
    })
}

fn picture_geom_xml(ln: &LayoutNode) -> String {
    if let Some(mask) = ln
        .node
        .attrs
        .get("mask-polygon")
        .and_then(|s| presentlib_ir::picture_mask::PictureMask::parse(s))
    {
        let mut path = El::new("a:path")
            .attr("w", mask.width)
            .attr("h", mask.height);
        for (index, (x, y)) in mask.points.iter().enumerate() {
            let command = if index == 0 { "a:moveTo" } else { "a:lnTo" };
            path = path.child(El::new(command).child(El::new("a:pt").attr("x", *x).attr("y", *y)));
        }
        path = path.child(El::new("a:close"));
        return El::new("a:custGeom")
            .child(El::new("a:avLst"))
            .child(El::new("a:gdLst"))
            .child(El::new("a:ahLst"))
            .child(El::new("a:cxnLst"))
            .child(
                El::new("a:rect")
                    .attr("l", "l")
                    .attr("t", "t")
                    .attr("r", "r")
                    .attr("b", "b"),
            )
            .child(El::new("a:pathLst").child(path))
            .to_xml();
    }
    let rect = ln.image_content_rect.unwrap_or(ln.rect);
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
    let sp_pr = El::new("p:spPr")
        .raw(xfrm_xml_at(ln, content.frame))
        .raw(picture_geom_xml(ln));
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
            frame: ln.image_content_rect.unwrap_or(ln.rect),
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
}

pub fn emit_media_picture(em: &mut SlideEmitter<'_>, inputs: &MediaPictureInputs<'_>) {
    let media_tag = if inputs.is_video {
        "a:videoFile"
    } else {
        "a:audioFile"
    };
    let default_name = if inputs.is_video { "video" } else { "audio" };
    let nv_pr = nv_pr_with_placeholder(inputs.ln.placeholder_match.as_ref())
        .child(El::new(media_tag).attr("r:link", inputs.media_link_rid))
        .child(
            El::new("p:extLst").child(
                El::new("p:ext")
                    .attr("uri", "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}")
                    .child(
                        El::new("p14:media")
                            .attr(
                                "xmlns:p14",
                                "http://schemas.microsoft.com/office/powerpoint/2010/main",
                            )
                            .attr("r:embed", inputs.media_embed_rid),
                    ),
            ),
        );
    emit_pic(
        em,
        inputs.ln,
        PicContent {
            frame: inputs.ln.image_content_rect.unwrap_or(inputs.ln.rect),
            id: inputs.id,
            name: node_name(inputs.ln, default_name),
            blip: El::new("a:blip").attr("r:embed", inputs.poster_rid),
            src_rect: None,
            nv_pr,
        },
    );
}
