//! Text boxes, bullet lists and display math.

use presentlib_ir::text::flatten_bullets;
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{BulletItem, BulletMarker, RichSpan};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, effect_xml, fill_or_none, line_xml, node_name, prst_geom_xml, sp_xml,
    sp_xml_with_placeholder, xfrm_xml,
};
use presentlib_pptx_text::{body_pr, build_run_xml, build_tx_body, line_spacing};

use super::geometry::{emit_side_borders, rounded_or_rect};

/// A bullet list node's content and presentation.
pub struct BulletList<'a> {
    pub items: &'a [BulletItem],
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
}

fn bullet_marker_el(marker: BulletMarker) -> El {
    match marker {
        BulletMarker::Bullet => El::new("a:buChar").attr("char", "•"),
        BulletMarker::Dash => El::new("a:buChar").attr("char", "–"),
        BulletMarker::Number => El::new("a:buAutoNum").attr("type", "arabicPeriod"),
        BulletMarker::None => El::new("a:buNone"),
    }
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
