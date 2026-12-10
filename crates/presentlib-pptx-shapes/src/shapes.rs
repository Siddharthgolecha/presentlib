//! Shape emitters: boxes, preset geometry, text boxes, bullets, math, pictures and connectors.

use presentlib_ir::text::flatten_bullets;
use presentlib_ir::units::{EMU_PER_PT, pt_to_emu, pt_to_hundredths};
use presentlib_ir::{
    ArrowHead, BulletItem, BulletMarker, Color, ConnectorRouting, RichSpan, ShapeKind,
};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, blip_fill_xml, color_xml, effect_xml, fill_or_none, line_xml, no_fill_xml,
    node_name, nv_pr_with_placeholder, prst_geom_xml, solid_line_xml, sp_xml,
    sp_xml_with_placeholder, styled_line_xml, xfrm_xml,
};
use presentlib_pptx_core::parts::{add_rel, office_rel_type};
use presentlib_pptx_text::{body_pr, build_run_xml, build_tx_body, line_spacing};

/// Rotation (in 60000ths of a degree) that turns a right brace into an up-pointing brace.
const BRACE_UP_ROT: i32 = 16_200_000;
/// Rotation that turns a right brace into a down-pointing brace.
const BRACE_DOWN_ROT: i32 = 5_400_000;
/// Minimum corner radius (pt) applied to rounded preset shapes.
const MIN_SHAPE_RADIUS_PT: f32 = 6.0;
/// Stroke width (pt) for braces that define no border of their own.
const BRACE_DEFAULT_STROKE_PT: f32 = 1.5;
/// Default connector stroke width (pt).
const CONNECTOR_DEFAULT_STROKE_PT: f32 = 1.5;
/// Connector colour used when neither the node nor the theme provides one.
const CONNECTOR_FALLBACK_COLOR: Color = Color::rgb(51, 51, 51);
/// Largest font size (pt) used for connector labels.
const CONNECTOR_LABEL_MAX_FONT_PT: f32 = 10.5;
/// Connector label box height (pt).
const CONNECTOR_LABEL_HEIGHT_PT: f32 = 16.0;
/// Approximate glyph width (pt) used to size connector label boxes.
const CONNECTOR_LABEL_CHAR_WIDTH_PT: f32 = 6.5;
/// Horizontal padding (pt) added to connector label boxes.
const CONNECTOR_LABEL_PADDING_PT: f32 = 10.0;
/// Minimum connector label box width (pt).
const CONNECTOR_LABEL_MIN_WIDTH_PT: f32 = 28.0;

/// A bullet list node's content and presentation.
pub struct BulletList<'a> {
    pub items: &'a [BulletItem],
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

/// A connector node's presentation.
pub struct ConnectorSpec<'a> {
    pub routing: ConnectorRouting,
    pub arrow: ArrowHead,
    pub dashed: bool,
    pub label: Option<&'a str>,
}

fn rounded_or_rect(ln: &LayoutNode) -> &'static str {
    if ln.style.border_radius > 0.0 {
        "roundRect"
    } else {
        "rect"
    }
}

fn is_brace(kind: ShapeKind) -> bool {
    matches!(
        kind,
        ShapeKind::BraceLeft | ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown
    )
}

fn preset_name(kind: ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Rect => "rect",
        ShapeKind::Rounded => "roundRect",
        ShapeKind::Ellipse | ShapeKind::Circle => "ellipse",
        ShapeKind::Chevron => "chevron",
        ShapeKind::Pentagon => "homePlate",
        ShapeKind::Arrow => "rightArrow",
        ShapeKind::Triangle => "triangle",
        ShapeKind::Diamond => "diamond",
        ShapeKind::Line => "line",
        ShapeKind::BraceLeft => "leftBrace",
        ShapeKind::BraceRight | ShapeKind::BraceUp | ShapeKind::BraceDown => "rightBrace",
    }
}

/// Up/down braces are right braces rotated about the node centre, so swap width and height.
fn rotated_brace_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    let rot = if kind == ShapeKind::BraceUp {
        BRACE_UP_ROT
    } else {
        BRACE_DOWN_ROT
    };
    let cx = ln.rect.x + ln.rect.width * 0.5;
    let cy = ln.rect.y + ln.rect.height * 0.5;
    let rx = cx - ln.rect.height * 0.5;
    let ry = cy - ln.rect.width * 0.5;
    El::new("a:xfrm")
        .attr("rot", rot)
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(rx))
                .attr("y", pt_to_emu(ry)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(ln.rect.height.max(1.0)))
                .attr("cy", pt_to_emu(ln.rect.width.max(1.0))),
        )
        .to_xml()
}

fn geom_xfrm(ln: &LayoutNode, kind: ShapeKind) -> String {
    match kind {
        ShapeKind::BraceUp | ShapeKind::BraceDown => rotated_brace_xfrm(ln, kind),
        _ => xfrm_xml(ln),
    }
}

fn geom_fill(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) || kind == ShapeKind::Line {
        no_fill_xml()
    } else {
        fill_or_none(&ln.style)
    }
}

fn geom_line(ln: &LayoutNode, kind: ShapeKind) -> String {
    if is_brace(kind) && ln.style.border_width <= 0.0 {
        let clr = ln.style.border_color.unwrap_or(ln.style.color);
        solid_line_xml(BRACE_DEFAULT_STROKE_PT, clr, ln.style.opacity)
    } else {
        line_xml(&ln.style)
    }
}

fn bullet_marker_el(marker: BulletMarker) -> El {
    match marker {
        BulletMarker::Bullet => El::new("a:buChar").attr("char", "•"),
        BulletMarker::Dash => El::new("a:buChar").attr("char", "–"),
        BulletMarker::Number => El::new("a:buAutoNum").attr("type", "arabicPeriod"),
        BulletMarker::None => El::new("a:buNone"),
    }
}

fn picture_src_rect(ln: &LayoutNode) -> Option<El> {
    ln.image_src_rect.map(|[t, r, b, l]| {
        let pct = |f: f32| (f.clamp(0.0, 0.99) * 100_000.0).round() as i64;
        El::new("a:srcRect")
            .attr("l", pct(l))
            .attr("t", pct(t))
            .attr("r", pct(r))
            .attr("b", pct(b))
    })
}

fn connector_prst(routing: ConnectorRouting) -> &'static str {
    match routing {
        ConnectorRouting::Straight => "straightConnector1",
        ConnectorRouting::Elbow => "bentConnector3",
        ConnectorRouting::Curved => "curvedConnector3",
    }
}

fn arrow_end(tag: &'static str, visible: bool) -> El {
    if visible {
        El::new(tag)
            .attr("type", "triangle")
            .attr("w", "med")
            .attr("len", "med")
    } else {
        El::new(tag).attr("type", "none")
    }
}

pub fn emit_box_shape(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode) {
    let bg_img_fill = ln
        .style
        .background_image
        .as_ref()
        .filter(|b| !b.src.is_empty())
        .and_then(|bg_img| {
            let target = em.parts.embed_media(em.base_dir, &bg_img.src)?;
            let rid = add_rel(&mut em.rels, office_rel_type("image"), target, false);
            Some(blip_fill_xml(&rid, bg_img.fit, ln.style.opacity))
        });
    let sp_pr = format!(
        "{xfrm}{geom}{fill}{line}{eff}",
        xfrm = xfrm_xml(ln),
        geom = prst_geom_xml(
            rounded_or_rect(ln),
            ln.style.border_radius,
            ln.rect.width,
            ln.rect.height
        ),
        fill = bg_img_fill.unwrap_or_else(|| fill_or_none(&ln.style)),
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
    );
    em.out.push_str(&sp_xml_with_placeholder(
        id,
        node_name(ln, &ln.node.tag),
        false,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        "",
    ));
    emit_side_borders(em, ln);
}

pub fn emit_side_borders(em: &mut SlideEmitter<'_>, ln: &LayoutNode) {
    let borders = ln.style.resolved_borders();
    if borders.is_uniform() || !borders.has_any() {
        return;
    }
    let r = ln.rect;
    let edges = [
        (borders.top, r.x, r.y, r.width, 0.0),
        (borders.right, r.x + r.width, r.y, 0.0, r.height),
        (borders.bottom, r.x, r.y + r.height, r.width, 0.0),
        (borders.left, r.x, r.y, 0.0, r.height),
    ];
    for (side_opt, x, y, w, h) in edges {
        let Some(side) = side_opt else {
            continue;
        };
        let sid = em.alloc_id();
        let xfrm = El::new("a:xfrm")
            .child(
                El::new("a:off")
                    .attr("x", pt_to_emu(x))
                    .attr("y", pt_to_emu(y)),
            )
            .child(
                El::new("a:ext")
                    .attr("cx", pt_to_emu(w.max(0.0)))
                    .attr("cy", pt_to_emu(h.max(0.0))),
            )
            .to_xml();
        let geom = r#"<a:prstGeom prst="line"><a:avLst/></a:prstGeom>"#;
        let line = styled_line_xml(side.width, side.color, side.style, ln.style.opacity);
        let sp_pr = format!("{xfrm}{geom}{line}");
        em.out
            .push_str(&sp_xml(sid, "border-side", false, &sp_pr, ""));
    }
}

pub fn emit_geom_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    kind: ShapeKind,
    label: Option<&[Vec<RichSpan>]>,
) {
    let sp_pr = format!(
        "{xfrm}{geom}{fill}{line}{eff}",
        xfrm = geom_xfrm(ln, kind),
        geom = prst_geom_xml(
            preset_name(kind),
            ln.style.border_radius.max(MIN_SHAPE_RADIUS_PT),
            ln.rect.width,
            ln.rect.height
        ),
        fill = geom_fill(ln, kind),
        line = geom_line(ln, kind),
        eff = effect_xml(&ln.style),
    );
    let body = label
        .map(|paras| build_tx_body(em, ln, paras, true))
        .unwrap_or_default();
    em.out.push_str(&sp_xml_with_placeholder(
        id,
        node_name(ln, "shape"),
        false,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        &body,
    ));
}

pub fn emit_text_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    paragraphs: &[Vec<RichSpan>],
    wrap: bool,
) {
    let body = build_tx_body(em, ln, paragraphs, wrap);
    let sp_pr = format!(
        "{xfrm}{geom}{fill}{line}{eff}",
        xfrm = xfrm_xml(ln),
        geom = prst_geom_xml(
            rounded_or_rect(ln),
            ln.style.border_radius,
            ln.rect.width,
            ln.rect.height
        ),
        fill = fill_or_none(&ln.style),
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
    );
    em.out.push_str(&sp_xml_with_placeholder(
        id,
        node_name(ln, &ln.node.tag),
        true,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        &body,
    ));
    emit_side_borders(em, ln);
}

pub fn emit_math_shape(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode, latex: &str) {
    let omml = presentlib_math::latex_to_omml_display(
        latex,
        ln.effective_font_size,
        &ln.style.color.to_ooxml_hex(),
    );
    let sp_pr = format!(
        "{xfrm}{RECT_GEOM}{fill}{line}",
        xfrm = xfrm_xml(ln),
        fill = fill_or_none(&ln.style),
        line = line_xml(&ln.style),
    );
    let body = El::new("p:txBody")
        .child(body_pr("square", Insets::of(&ln.style), "ctr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "ctr"))
                .raw(omml),
        )
        .to_xml();
    em.out.push_str(&sp_xml(id, "math", true, &sp_pr, &body));
    emit_side_borders(em, ln);
}

pub fn emit_bullets_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    list: &BulletList<'_>,
) {
    let body = bullets_tx_body(em, ln, list);
    let sp_pr = format!(
        "{xfrm}{RECT_GEOM}{fill}{line}",
        xfrm = xfrm_xml(ln),
        fill = fill_or_none(&ln.style),
        line = line_xml(&ln.style),
    );
    em.out.push_str(&sp_xml_with_placeholder(
        id,
        node_name(ln, "bullets"),
        true,
        ln.placeholder_match.as_ref(),
        &sp_pr,
        &body,
    ));
    emit_side_borders(em, ln);
}

fn bullets_tx_body(em: &mut SlideEmitter<'_>, ln: &LayoutNode, list: &BulletList<'_>) -> String {
    let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
    flatten_bullets(list.items, 0, &mut flat);

    let ln_spc_pct = (ln.style.line_height * 100_000.0).round() as i32;
    let spc_aft = pt_to_hundredths(list.item_gap_pt);

    let mut tx_body = El::new("p:txBody")
        .child(body_pr("square", Insets::of(&ln.style), "t"))
        .child(El::new("a:lstStyle"));
    for (depth, spans) in flat {
        let ppr = El::new("a:pPr")
            .attr("lvl", depth)
            .attr("marL", pt_to_emu(list.indent_pt * (depth as f32 + 1.0)))
            .attr("indent", -pt_to_emu(list.indent_pt * 0.75))
            .child(line_spacing(ln_spc_pct))
            .child(El::new("a:spcAft").child(El::new("a:spcPts").attr("val", spc_aft)))
            .child(bullet_marker_el(list.marker));
        let runs: String = spans
            .iter()
            .map(|span| build_run_xml(em, span, ln))
            .collect();
        tx_body = tx_body.child(El::new("a:p").child(ppr).raw(runs));
    }
    tx_body.to_xml()
}

fn picture_geom_xml(ln: &LayoutNode) -> String {
    let r = ln.style.border_radius;
    if r <= 0.0 {
        return RECT_GEOM.to_string();
    }
    let min_side = ln.rect.width.min(ln.rect.height).max(1.0);
    if r >= min_side * 0.49 {
        prst_geom_xml("ellipse", 0.0, ln.rect.width, ln.rect.height)
    } else {
        prst_geom_xml("roundRect", r, ln.rect.width, ln.rect.height)
    }
}

pub fn emit_picture(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode, rid: &str) {
    let nv_pic_pr = El::new("p:nvPicPr")
        .child(
            El::new("p:cNvPr")
                .attr("id", id)
                .attr("name", node_name(ln, "image")),
        )
        .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
        .child(nv_pr_with_placeholder(ln.placeholder_match.as_ref()));
    let blip_fill = El::new("p:blipFill")
        .child(El::new("a:blip").attr("r:embed", rid))
        .child_opt(picture_src_rect(ln))
        .child(El::new("a:stretch").child(El::new("a:fillRect")));
    let sp_pr = El::new("p:spPr")
        .raw(xfrm_xml(ln))
        .raw(picture_geom_xml(ln));
    let pic = El::new("p:pic")
        .child(nv_pic_pr)
        .child(blip_fill)
        .child(sp_pr);
    em.out.push_str(&pic.to_xml());
}

pub fn emit_svg_picture(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    png_rid: &str,
    svg_rid: &str,
) {
    let nv_pic_pr = El::new("p:nvPicPr")
        .child(
            El::new("p:cNvPr")
                .attr("id", id)
                .attr("name", node_name(ln, "svg")),
        )
        .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
        .child(nv_pr_with_placeholder(ln.placeholder_match.as_ref()));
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
    let blip_fill = El::new("p:blipFill")
        .child(blip)
        .child_opt(picture_src_rect(ln))
        .child(El::new("a:stretch").child(El::new("a:fillRect")));
    let sp_pr = El::new("p:spPr")
        .raw(xfrm_xml(ln))
        .raw(picture_geom_xml(ln));
    let pic = El::new("p:pic")
        .child(nv_pic_pr)
        .child(blip_fill)
        .child(sp_pr);
    em.out.push_str(&pic.to_xml());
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
    let nv_pr = El::new("p:nvPr")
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
    let nv_pic_pr = El::new("p:nvPicPr")
        .child(
            El::new("p:cNvPr")
                .attr("id", inputs.id)
                .attr("name", node_name(inputs.ln, default_name)),
        )
        .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
        .child(nv_pr);
    let blip_fill = El::new("p:blipFill")
        .child(El::new("a:blip").attr("r:embed", inputs.poster_rid))
        .child(El::new("a:stretch").child(El::new("a:fillRect")));
    let sp_pr = El::new("p:spPr")
        .raw(xfrm_xml(inputs.ln))
        .raw(picture_geom_xml(inputs.ln));
    let pic = El::new("p:pic")
        .child(nv_pic_pr)
        .child(blip_fill)
        .child(sp_pr);
    em.out.push_str(&pic.to_xml());
}

pub fn emit_connector_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    spec: &ConnectorSpec<'_>,
) {
    let (x1, y1, x2, y2) =
        ln.connector_points
            .unwrap_or((ln.rect.x, ln.rect.y, ln.rect.x + ln.rect.width, ln.rect.y));
    let x = pt_to_emu(x1.min(x2));
    let y = pt_to_emu(y1.min(y2));
    let cx = pt_to_emu((x2 - x1).abs());
    let cy = pt_to_emu((y2 - y1).abs());
    let prst = connector_prst(spec.routing);
    let clr = connector_color(em, ln);
    let stroke_pt = if ln.style.border_width > 0.0 {
        ln.style.border_width
    } else {
        CONNECTOR_DEFAULT_STROKE_PT
    };
    let line = El::new("a:ln")
        .attr("w", pt_to_emu(stroke_pt))
        .child(El::new("a:solidFill").raw(color_xml(clr, ln.style.opacity)))
        .child_opt(
            spec.dashed
                .then(|| El::new("a:prstDash").attr("val", "dash")),
        )
        .child(arrow_end(
            "a:headEnd",
            matches!(spec.arrow, ArrowHead::Start | ArrowHead::Both),
        ))
        .child(arrow_end(
            "a:tailEnd",
            matches!(spec.arrow, ArrowHead::End | ArrowHead::Both),
        ));
    let xfrm = El::new("a:xfrm")
        .attr_opt("flipH", (x2 < x1).then_some(1))
        .attr_opt("flipV", (y2 < y1).then_some(1))
        .child(El::new("a:off").attr("x", x).attr("y", y))
        .child(El::new("a:ext").attr("cx", cx).attr("cy", cy));
    let sp_pr = El::new("p:spPr")
        .child(xfrm)
        .child(
            El::new("a:prstGeom")
                .attr("prst", prst)
                .child(El::new("a:avLst")),
        )
        .child(line);
    let cxn_sp = El::new("p:cxnSp")
        .child(
            El::new("p:nvCxnSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", id)
                        .attr("name", node_name(ln, "connector")),
                )
                .child(El::new("p:cNvCxnSpPr"))
                .child(El::new("p:nvPr")),
        )
        .child(sp_pr);
    em.out.push_str(&cxn_sp.to_xml());

    if let Some(lbl) = spec.label
        && !lbl.trim().is_empty()
    {
        emit_connector_label(em, ln, lbl, (x1 + x2) * 0.5, (y1 + y2) * 0.5, clr);
    }
}

fn connector_color(em: &SlideEmitter<'_>, ln: &LayoutNode) -> Color {
    ln.style.border_color.unwrap_or_else(|| {
        if ln.style.color != Color::BLACK {
            ln.style.color
        } else {
            em.theme
                .resolve_color("border")
                .unwrap_or(CONNECTOR_FALLBACK_COLOR)
        }
    })
}

/// A small white text box centred on the connector's midpoint.
fn emit_connector_label(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    label: &str,
    mx: f32,
    my: f32,
    clr: Color,
) {
    let lid = em.alloc_id();
    let lw = (label.chars().count() as f32 * CONNECTOR_LABEL_CHAR_WIDTH_PT
        + CONNECTOR_LABEL_PADDING_PT)
        .max(CONNECTOR_LABEL_MIN_WIDTH_PT);
    let lh = CONNECTOR_LABEL_HEIGHT_PT;
    let lx = pt_to_emu(mx - lw * 0.5);
    let ly = pt_to_emu(my - lh * 0.5);
    let sz = pt_to_hundredths(ln.style.font_size.min(CONNECTOR_LABEL_MAX_FONT_PT));
    let inset = EMU_PER_PT as i64;
    let sp_pr = El::new("p:spPr")
        .child(
            El::new("a:xfrm")
                .child(El::new("a:off").attr("x", lx).attr("y", ly))
                .child(
                    El::new("a:ext")
                        .attr("cx", pt_to_emu(lw))
                        .attr("cy", pt_to_emu(lh)),
                ),
        )
        .raw(RECT_GEOM)
        .child(El::new("a:solidFill").child(El::new("a:srgbClr").attr("val", "FFFFFF")))
        .child(El::new("a:ln").child(El::new("a:noFill")));
    let run = El::new("a:r")
        .child(
            El::new("a:rPr")
                .attr("lang", "en-US")
                .attr("sz", sz)
                .attr("dirty", 0)
                .child(El::new("a:solidFill").raw(color_xml(clr, 1.0)))
                .child(El::new("a:latin").attr("typeface", &ln.style.font_family)),
        )
        .child(El::new("a:t").text(label));
    let tx_body = El::new("p:txBody")
        .child(
            El::new("a:bodyPr")
                .attr("lIns", inset)
                .attr("rIns", inset)
                .attr("tIns", 0)
                .attr("bIns", 0)
                .attr("anchor", "ctr"),
        )
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "ctr"))
                .child(run),
        );
    let sp = El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", lid)
                        .attr("name", "conn-label"),
                )
                .child(El::new("p:cNvSpPr").attr("txBox", 1))
                .child(El::new("p:nvPr")),
        )
        .child(sp_pr)
        .child(tx_body);
    em.out.push_str(&sp.to_xml());
}
