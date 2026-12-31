//! Text boxes, bullet lists and display math.

use presentlib_ir::text::flatten_list_items;
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{BulletItem, BulletMarker, Length, OrderedListType, RichSpan, TextDir};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use crate::text_body::{body_pr, build_run_xml, build_tx_body, mixed_line_spacing};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, fill_or_none_for_node, line_xml, node_name, shape_with_properties,
    shape_xfrm_xml,
};

use super::geometry::{box_geometry, emit_layered_fill, emit_with_side_borders, rect_sp_pr};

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
            if let Some(s) = start_at {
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
    // PowerPoint can reflow text boxes that were sized to their own measured text because
    // its font metrics differ slightly from the preview's. Such boxes have a shrink-to-fit
    // frame (absolute positioning with no authored width), so disable wrapping there.
    let wrap = wrap
        && !(ln.style.position == presentlib_style::Position::Absolute
            && matches!(ln.style.width, Length::Auto));
    let body = build_tx_body(em, ln, paragraphs, wrap);
    let geom = box_geometry(ln);
    emit_with_side_borders(em, id, ln, &ln.node.tag, |em, sid| {
        emit_layered_fill(em, sid, ln, &geom, |em, sid, overlay| {
            let sp_pr = rect_sp_pr(ln, &geom, overlay, true);
            let props = em.shape_props(sid, node_name(ln, &ln.node.tag), ln);
            em.out.push_str(&shape_with_properties(
                props,
                true,
                ln.placeholder_match.as_ref(),
                &sp_pr,
                &body,
            ));
        });
    });
}

pub fn emit_math_shape(em: &mut SlideEmitter<'_>, id: u32, ln: &LayoutNode, latex: &str) {
    let style = crate::text_body::RunStyle::for_node(ln, None);
    let omml = presentlib_math::latex_to_omml_display_with_fonts(
        latex,
        ln.effective_font_size,
        &ln.style.color.to_ooxml_hex(),
        ln.style.text_align,
        (
            crate::text_body::math_text_typeface(&style, em.theme, None),
            em.theme.math_font.as_deref().unwrap_or("Cambria Math"),
        ),
    );
    let body = El::new("p:txBody")
        .child(body_pr("square", Insets::of(&ln.style), "ctr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", crate::text_body::paragraph_align(ln)))
                .raw(omml),
        )
        .to_xml();
    emit_with_side_borders(em, id, ln, "math", |em, sid| {
        emit_layered_fill(em, sid, ln, RECT_GEOM, |em, sid, overlay| {
            let sp_pr = format!(
                "{xfrm}{RECT_GEOM}{fill}{line}",
                xfrm = shape_xfrm_xml(ln),
                fill = overlay.unwrap_or_else(|| fill_or_none_for_node(ln)),
                line = line_xml(&ln.style),
            );
            let props = em.shape_props(sid, node_name(ln, "math"), ln);
            em.out.push_str(&shape_with_properties(
                props,
                true,
                ln.placeholder_match.as_ref(),
                &sp_pr,
                &body,
            ));
        });
    });
}

pub fn emit_bullets_shape(
    em: &mut SlideEmitter<'_>,
    id: u32,
    ln: &LayoutNode,
    list: &BulletList<'_>,
) {
    let body = bullets_tx_body(em, ln, list);
    emit_with_side_borders(em, id, ln, "bullets", |em, sid| {
        emit_layered_fill(em, sid, ln, RECT_GEOM, |em, sid, overlay| {
            let sp_pr = rect_sp_pr(ln, RECT_GEOM, overlay, false);
            let props = em.shape_props(sid, node_name(ln, "bullets"), ln);
            em.out.push_str(&shape_with_properties(
                props,
                true,
                ln.placeholder_match.as_ref(),
                &sp_pr,
                &body,
            ));
        });
    });
}

fn bullets_tx_body(em: &mut SlideEmitter<'_>, ln: &LayoutNode, list: &BulletList<'_>) -> String {
    let flat = flatten_list_items(list.items, list.indent_pt, list.item_gap_pt);
    let rtl = ln.style.dir == TextDir::Rtl;
    let use_explicit_nums = list.marker == BulletMarker::Number
        && (list.reversed || list.items.iter().any(|it| it.value.is_some()));

    let mut tx_body = El::new("p:txBody")
        .child(crate::native_text::apply_body(
            crate::text_body::shape_body_pr(ln, "square", crate::text_body::text_anchor(ln)),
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
    for row in flat {
        let presentlib_ir::text::ListRow {
            depth,
            item,
            margin,
            indent,
            gap,
        } = row;
        let marker = item.nested_marker.unwrap_or(list.marker);
        let list_type = item.nested_list_type.unwrap_or(list.list_type);
        let nested_literal = item
            .nested_number
            .filter(|number| !(1..=32767).contains(number));
        let literal = nested_literal.is_some() || (use_explicit_nums && depth == 0);
        let marker_el = if literal {
            El::new("a:buNone")
        } else if let Some(marker) = item
            .nested_bullet_char
            .as_deref()
            .and_then(crate::native_text::custom_bullet)
        {
            marker
        } else {
            let start_at = item
                .nested_number
                .or((depth == 0 && top_idx == 0 && list.start > 1).then_some(list.start));
            bullet_marker_el(marker, list_type, start_at)
        };
        let safe_indent = indent.clamp(-1000.0, 1000.0);
        let ppr = crate::native_text::apply_indent(
            El::new("a:pPr")
                .attr("lvl", depth)
                .attr_opt("rtl", rtl.then_some(1)),
            ln,
            Some((
                pt_to_emu(margin.clamp(-1000.0, 9000.0)),
                pt_to_emu(safe_indent * 0.75).saturating_neg(),
            )),
        )
        .child(mixed_line_spacing(
            &ln.style,
            &item.spans,
            ln.effective_font_size,
        ))
        .child(El::new("a:spcAft").child(El::new("a:spcPts").attr("val", pt_to_hundredths(gap))))
        .child_opt(if literal {
            None
        } else if depth > 0 {
            crate::native_text::bullet_font(item.nested_bullet_char.as_deref())
        } else {
            crate::native_text::paragraph_bullet_font(ln)
        })
        .child_opt(if literal || depth > 0 {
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
        if let Some(number) = nested_literal {
            let prefix = presentlib_ir::native_shape::format_ordered_marker(number, list_type);
            runs.push_str(&build_run_xml(
                em,
                &RichSpan::plain(format!("{prefix} ")),
                ln,
            ));
        }
        for span in &item.spans {
            runs.push_str(&crate::text_body::build_run_xml_at_level(
                em, span, ln, depth,
            ));
        }
        tx_body = tx_body.child(El::new("a:p").child(ppr).raw(runs));
    }
    tx_body.to_xml()
}
