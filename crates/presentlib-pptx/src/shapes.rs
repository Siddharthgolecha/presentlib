//! Shape emitters: boxes, preset geometry, text boxes, bullets, math, pictures and connectors.

use presentlib_ir::text::{flatten_bullets, xml_escape};
use presentlib_ir::units::{EMU_PER_PT, pt_to_emu, pt_to_hundredths};
use presentlib_ir::{
    ArrowHead, BulletItem, BulletMarker, Color, ConnectorRouting, RichSpan, ShapeKind,
};
use presentlib_layout::LayoutNode;

use crate::drawingml::{
    RECT_GEOM, body_insets_attrs, color_xml, effect_xml, fill_or_none, line_xml, no_fill_xml,
    node_name, prst_geom_xml, sp_xml, xfrm_xml,
};
use crate::emitter::SlideEmitter;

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
pub(crate) struct BulletList<'a> {
    pub items: &'a [BulletItem],
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

/// A connector node's presentation.
pub(crate) struct ConnectorSpec<'a> {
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
    format!(
        "<a:xfrm rot=\"{rot}\"><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>",
        pt_to_emu(rx),
        pt_to_emu(ry),
        pt_to_emu(ln.rect.height.max(1.0)),
        pt_to_emu(ln.rect.width.max(1.0))
    )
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
        format!(
            "<a:ln w=\"{}\"><a:solidFill>{}</a:solidFill></a:ln>",
            pt_to_emu(BRACE_DEFAULT_STROKE_PT),
            color_xml(clr, ln.style.opacity)
        )
    } else {
        line_xml(&ln.style)
    }
}

fn bullet_marker_xml(marker: BulletMarker) -> &'static str {
    match marker {
        BulletMarker::Bullet => "<a:buChar char=\"•\"/>",
        BulletMarker::Dash => "<a:buChar char=\"–\"/>",
        BulletMarker::Number => "<a:buAutoNum type=\"arabicPeriod\"/>",
        BulletMarker::None => "<a:buNone/>",
    }
}

fn picture_src_rect_xml(ln: &LayoutNode) -> String {
    ln.image_src_rect
        .map(|[t, r, b, l]| {
            let pct = |f: f32| (f.clamp(0.0, 0.99) * 100_000.0).round() as i64;
            format!(
                "<a:srcRect l=\"{}\" t=\"{}\" r=\"{}\" b=\"{}\"/>",
                pct(l),
                pct(t),
                pct(r),
                pct(b)
            )
        })
        .unwrap_or_default()
}

fn connector_prst(routing: ConnectorRouting) -> &'static str {
    match routing {
        ConnectorRouting::Straight => "straightConnector1",
        ConnectorRouting::Elbow => "bentConnector3",
        ConnectorRouting::Curved => "curvedConnector3",
    }
}

fn connector_head_xml(arrow: ArrowHead) -> &'static str {
    if matches!(arrow, ArrowHead::Start | ArrowHead::Both) {
        "<a:headEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
    } else {
        "<a:headEnd type=\"none\"/>"
    }
}

fn connector_tail_xml(arrow: ArrowHead) -> &'static str {
    if matches!(arrow, ArrowHead::End | ArrowHead::Both) {
        "<a:tailEnd type=\"triangle\" w=\"med\" len=\"med\"/>"
    } else {
        "<a:tailEnd type=\"none\"/>"
    }
}

impl SlideEmitter<'_> {
    pub(crate) fn emit_box_shape(&mut self, id: u32, ln: &LayoutNode) {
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
        self.out
            .push_str(&sp_xml(id, node_name(ln, &ln.node.tag), false, &sp_pr, ""));
    }

    pub(crate) fn emit_geom_shape(
        &mut self,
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
            .map(|paras| self.build_tx_body(ln, paras, true))
            .unwrap_or_default();
        self.out
            .push_str(&sp_xml(id, node_name(ln, "shape"), false, &sp_pr, &body));
    }

    pub(crate) fn emit_text_shape(
        &mut self,
        id: u32,
        ln: &LayoutNode,
        paragraphs: &[Vec<RichSpan>],
        wrap: bool,
    ) {
        let body = self.build_tx_body(ln, paragraphs, wrap);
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
        self.out.push_str(&sp_xml(
            id,
            node_name(ln, &ln.node.tag),
            true,
            &sp_pr,
            &body,
        ));
    }

    pub(crate) fn emit_math_shape(&mut self, id: u32, ln: &LayoutNode, latex: &str) {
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
        let insets = body_insets_attrs(&ln.style);
        let body = format!(
            "        <p:txBody>\n          <a:bodyPr wrap=\"square\" {insets} anchor=\"ctr\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n          <a:p><a:pPr algn=\"ctr\"/>{omml}</a:p>\n        </p:txBody>\n"
        );
        self.out.push_str(&sp_xml(id, "math", true, &sp_pr, &body));
    }

    pub(crate) fn emit_bullets_shape(&mut self, id: u32, ln: &LayoutNode, list: &BulletList<'_>) {
        let body = self.bullets_tx_body(ln, list);
        let sp_pr = format!(
            "{xfrm}{RECT_GEOM}{fill}{line}",
            xfrm = xfrm_xml(ln),
            fill = fill_or_none(&ln.style),
            line = line_xml(&ln.style),
        );
        self.out
            .push_str(&sp_xml(id, node_name(ln, "bullets"), true, &sp_pr, &body));
    }

    fn bullets_tx_body(&mut self, ln: &LayoutNode, list: &BulletList<'_>) -> String {
        let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
        flatten_bullets(list.items, 0, &mut flat);

        let insets = body_insets_attrs(&ln.style);
        let ln_spc_pct = (ln.style.line_height * 100000.0).round() as i32;
        let spc_aft = pt_to_hundredths(list.item_gap_pt);
        let bu_xml = bullet_marker_xml(list.marker);

        let mut body = format!(
            "        <p:txBody>\n          <a:bodyPr wrap=\"square\" {insets} anchor=\"t\"><a:noAutofit/></a:bodyPr>\n          <a:lstStyle/>\n"
        );
        for (depth, spans) in flat {
            let mar_l = pt_to_emu(list.indent_pt * (depth as f32 + 1.0));
            let indent = -pt_to_emu(list.indent_pt * 0.75);
            body.push_str(&format!(
                "          <a:p><a:pPr lvl=\"{depth}\" marL=\"{mar_l}\" indent=\"{indent}\"><a:lnSpc><a:spcPct val=\"{ln_spc_pct}\"/></a:lnSpc><a:spcAft><a:spcPts val=\"{spc_aft}\"/></a:spcAft>{bu_xml}</a:pPr>"
            ));
            for span in spans {
                body.push_str(&self.build_run_xml(span, ln));
            }
            body.push_str("</a:p>\n");
        }
        body.push_str("        </p:txBody>\n");
        body
    }

    pub(crate) fn emit_picture(&mut self, id: u32, ln: &LayoutNode, rid: &str) {
        let name = node_name(ln, "image");
        self.out.push_str(&format!(
            "      <p:pic>\n        <p:nvPicPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr>\n        <p:blipFill><a:blip r:embed=\"{rid}\"/>{src_rect}<a:stretch><a:fillRect/></a:stretch></p:blipFill>\n        <p:spPr>{xfrm}{RECT_GEOM}</p:spPr>\n      </p:pic>\n",
            name = xml_escape(name),
            src_rect = picture_src_rect_xml(ln),
            xfrm = xfrm_xml(ln),
        ));
    }

    pub(crate) fn emit_connector_shape(
        &mut self,
        id: u32,
        ln: &LayoutNode,
        spec: &ConnectorSpec<'_>,
    ) {
        let (x1, y1, x2, y2) = ln.connector_points.unwrap_or((
            ln.rect.x,
            ln.rect.y,
            ln.rect.x + ln.rect.width,
            ln.rect.y,
        ));
        let x = pt_to_emu(x1.min(x2));
        let y = pt_to_emu(y1.min(y2));
        let cx = pt_to_emu((x2 - x1).abs());
        let cy = pt_to_emu((y2 - y1).abs());
        let flip_h = if x2 < x1 { " flipH=\"1\"" } else { "" };
        let flip_v = if y2 < y1 { " flipV=\"1\"" } else { "" };
        let prst = connector_prst(spec.routing);
        let clr = self.connector_color(ln);
        let w_emu = pt_to_emu(if ln.style.border_width > 0.0 {
            ln.style.border_width
        } else {
            CONNECTOR_DEFAULT_STROKE_PT
        });
        let dash_xml = if spec.dashed {
            "<a:prstDash val=\"dash\"/>"
        } else {
            ""
        };
        let head = connector_head_xml(spec.arrow);
        let tail = connector_tail_xml(spec.arrow);
        let name = node_name(ln, "connector");
        self.out.push_str(&format!(
            "      <p:cxnSp>\n        <p:nvCxnSpPr><p:cNvPr id=\"{id}\" name=\"{}\"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr>\n        <p:spPr><a:xfrm{flip_h}{flip_v}><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"{prst}\"><a:avLst/></a:prstGeom><a:ln w=\"{w_emu}\"><a:solidFill>{}</a:solidFill>{dash_xml}{head}{tail}</a:ln></p:spPr>\n      </p:cxnSp>\n",
            xml_escape(name),
            color_xml(clr, ln.style.opacity),
        ));

        if let Some(lbl) = spec.label
            && !lbl.trim().is_empty()
        {
            self.emit_connector_label(ln, lbl, (x1 + x2) * 0.5, (y1 + y2) * 0.5, clr);
        }
    }

    fn connector_color(&self, ln: &LayoutNode) -> Color {
        ln.style.border_color.unwrap_or_else(|| {
            if ln.style.color != Color::BLACK {
                ln.style.color
            } else {
                self.theme
                    .resolve_color("border")
                    .unwrap_or(CONNECTOR_FALLBACK_COLOR)
            }
        })
    }

    /// A small white text box centred on the connector's midpoint.
    fn emit_connector_label(&mut self, ln: &LayoutNode, label: &str, mx: f32, my: f32, clr: Color) {
        let lid = self.alloc_id();
        let lw = (label.chars().count() as f32 * CONNECTOR_LABEL_CHAR_WIDTH_PT
            + CONNECTOR_LABEL_PADDING_PT)
            .max(CONNECTOR_LABEL_MIN_WIDTH_PT);
        let lh = CONNECTOR_LABEL_HEIGHT_PT;
        let lx = pt_to_emu(mx - lw * 0.5);
        let ly = pt_to_emu(my - lh * 0.5);
        let sz = pt_to_hundredths(ln.style.font_size.min(CONNECTOR_LABEL_MAX_FONT_PT));
        let inset = EMU_PER_PT as i64;
        self.out.push_str(&format!(
            "      <p:sp>\n        <p:nvSpPr><p:cNvPr id=\"{lid}\" name=\"conn-label\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr>\n        <p:spPr><a:xfrm><a:off x=\"{lx}\" y=\"{ly}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm>{RECT_GEOM}<a:solidFill><a:srgbClr val=\"FFFFFF\"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr>\n        <p:txBody><a:bodyPr lIns=\"{inset}\" rIns=\"{inset}\" tIns=\"0\" bIns=\"0\" anchor=\"ctr\"/><a:lstStyle/><a:p><a:pPr algn=\"ctr\"/><a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" dirty=\"0\"><a:solidFill>{}</a:solidFill><a:latin typeface=\"{}\"/></a:rPr><a:t>{}</a:t></a:r></a:p></p:txBody>\n      </p:sp>\n",
            pt_to_emu(lw),
            pt_to_emu(lh),
            color_xml(clr, 1.0),
            xml_escape(&ln.style.font_family),
            xml_escape(label)
        ));
    }
}
