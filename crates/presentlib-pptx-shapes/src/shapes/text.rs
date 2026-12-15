//! Text boxes, bullet lists and display math.

use presentlib_ir::text::flatten_bullets;
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{BulletItem, BulletMarker, OrderedListType, RichSpan, TextDir};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use crate::text_body::{body_pr, build_run_xml, build_tx_body, styled_line_spacing};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, effect_xml, fill_or_none, line_xml, node_name, shape_with_properties,
    sp_xml, xfrm_xml,
};

use super::geometry::{box_geometry, emit_with_side_borders};

/// A bullet list node's content and presentation.
pub struct BulletList<'a> {
    pub items: &'a [BulletItem],
    pub marker: BulletMarker,
    pub indent_pt: f32,
    pub item_gap_pt: f32,
    pub start: i32,
    pub reversed: bool,
    pub list_type: OrderedListType,
}

fn bullet_marker_el(marker: BulletMarker, list_type: OrderedListType, start_at: Option<i32>) -> El {
    match marker {
        BulletMarker::Bullet => El::new("a:buChar").attr("char", "•"),
        BulletMarker::Dash => El::new("a:buChar").attr("char", "–"),
        BulletMarker::Number => {
            let mut el = El::new("a:buAutoNum").attr("type", list_type.ooxml_autonum_type());
            if let Some(s) = start_at.filter(|&n| n > 1) {
                el = el.attr("startAt", s.min(32_767));
            }
            el
        }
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
        geom = box_geometry(ln),
        fill = fill_or_none(&ln.style),
        line = line_xml(&ln.style),
        eff = effect_xml(&ln.style),
    );
    emit_with_side_borders(em, id, ln, &ln.node.tag, |em, sid| {
        let props = em.shape_props(sid, node_name(ln, &ln.node.tag), ln);
        em.out.push_str(&shape_with_properties(
            props,
            true,
            ln.placeholder_match.as_ref(),
            &sp_pr,
            &body,
        ));
    });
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
    emit_with_side_borders(em, id, ln, "math", |em, sid| {
        em.out.push_str(&sp_xml(sid, "math", true, &sp_pr, &body));
    });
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
    emit_with_side_borders(em, id, ln, "bullets", |em, sid| {
        let props = em.shape_props(sid, node_name(ln, "bullets"), ln);
        em.out.push_str(&shape_with_properties(
            props,
            true,
            ln.placeholder_match.as_ref(),
            &sp_pr,
            &body,
        ));
    });
}

fn bullets_tx_body(em: &mut SlideEmitter<'_>, ln: &LayoutNode, list: &BulletList<'_>) -> String {
    let mut flat: Vec<(usize, &[RichSpan])> = Vec::new();
    flatten_bullets(list.items, 0, &mut flat);
    let spc_aft = pt_to_hundredths(list.item_gap_pt);
    let rtl = ln.style.dir == TextDir::Rtl;
    let use_explicit_nums = list.marker == BulletMarker::Number
        && (list.reversed || list.items.iter().any(|it| it.value.is_some()));

    let mut tx_body = El::new("p:txBody")
        .child(crate::native_text::apply_body(
            body_pr("square", Insets::of(&ln.style), "t"),
            ln,
        ))
        .child(El::new("a:lstStyle"));
    let mut top_idx = 0usize;
    let top_count = list.items.len() as i32;
    let mut current_num = if list.reversed {
        if list.start != 1 {
            list.start
        } else {
            top_count
        }
    } else {
        list.start
    };
    for (depth, spans) in flat {
        let marker_el = if use_explicit_nums && depth == 0 {
            El::new("a:buNone")
        } else {
            let start_at = (depth == 0 && top_idx == 0).then_some(list.start);
            bullet_marker_el(list.marker, list.list_type, start_at)
        };
        let safe_indent = if list.indent_pt.is_finite() {
            list.indent_pt.clamp(-1000.0, 1000.0)
        } else {
            0.0
        };
        let ppr = crate::native_text::apply_indent(
            El::new("a:pPr")
                .attr("lvl", depth)
                .attr_opt("rtl", rtl.then_some(1)),
            ln,
            Some((
                pt_to_emu(safe_indent * (depth as f32 + 1.0)),
                pt_to_emu(safe_indent * 0.75).saturating_neg(),
            )),
        )
        .child(styled_line_spacing(&ln.style))
        .child(El::new("a:spcAft").child(El::new("a:spcPts").attr("val", spc_aft)))
        .child_opt(if use_explicit_nums && depth == 0 {
            Some(marker_el)
        } else {
            crate::native_text::bullet(ln, Some(marker_el), depth == 0 && top_idx == 0)
        })
        .child_opt(crate::native_text::tabs(ln));
        let mut runs = String::new();
        if use_explicit_nums && depth == 0 {
            if let Some(explicit) = list.items.get(top_idx).and_then(|it| it.value) {
                current_num = explicit;
            }
            let prefix =
                presentlib_ir::native_shape::format_ordered_marker(current_num, list.list_type);
            let prefix_span = RichSpan::plain(format!("{prefix} "));
            runs.push_str(&build_run_xml(em, &prefix_span, ln));
            current_num = current_num.saturating_add(if list.reversed { -1 } else { 1 });
        }
        if depth == 0 {
            top_idx += 1;
        }
        for span in spans {
            runs.push_str(&build_run_xml(em, span, ln));
        }
        tx_body = tx_body.child(El::new("a:p").child(ppr).raw(runs));
    }
    tx_body.to_xml()
}
