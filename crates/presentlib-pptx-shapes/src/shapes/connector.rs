//! Connector lines between nodes, with arrow heads and an optional midpoint label.

use presentlib_ir::units::{EMU_PER_PT, pt_to_emu, pt_to_hundredths};
use presentlib_ir::{ArrowHead, Color, ConnectorRouting};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{RECT_GEOM, color_xml, node_name};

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

/// A connector node's presentation.
pub struct ConnectorSpec<'a> {
    pub routing: ConnectorRouting,
    pub arrow: ArrowHead,
    pub dashed: bool,
    pub label: Option<&'a str>,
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
