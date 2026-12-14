//! Native editable PowerPoint shape emitters for HTML5 widgets:
//! `<progress>`, `<meter>`, `<input type="checkbox">`, and `<fieldset>`/`<legend>`.

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{Color, RichSpan};
use presentlib_layout::{LayoutNode, Rect};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    GROUP_CLOSE_XML, color_xml, group_open_for_rect, node_name, shape_with_properties, sp_xml,
    xfrm_xml_at,
};
use presentlib_style::Background;
use presentlib_xml::El;

use crate::text_body::build_run_xml;

const CHECKBOX_GEOM: &str = r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val 18000"/></a:avLst></a:prstGeom>"#;
const RECT_GEOM: &str = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;

fn widget_round_geom(rect: Rect, radius_pt: f32, default_adj: i32) -> String {
    let adj = if radius_pt > 0.0 {
        let min_dim = rect.width.min(rect.height).max(1.0);
        ((radius_pt / min_dim) * presentlib_ir::units::OOXML_PCT_UNITS)
            .round()
            .clamp(0.0, 50_000.0) as i32
    } else {
        default_adj
    };
    format!(
        r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {adj}"/></a:avLst></a:prstGeom>"#
    )
}

fn widget_track_color(em: &SlideEmitter<'_>, ln: &LayoutNode) -> Color {
    match &ln.style.background {
        Some(Background::Solid(c)) => *c,
        _ => em
            .theme
            .resolve_color("surface")
            .unwrap_or(Color::rgb(230, 233, 238)),
    }
}

/// A filled bar over a track: the shared look of `<progress>` and `<meter>`.
struct BarWidget {
    fallback_name: &'static str,
    ratio: f32,
    track_color: Color,
    fill_color: Color,
}

pub(crate) fn emit_progress(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    value: Option<f32>,
    max: f32,
) {
    let ratio = value
        .map(|v| (v / max.max(1e-6)).clamp(0.0, 1.0))
        .unwrap_or(0.35);
    let fill_color = ln
        .style
        .accent_color
        .or_else(|| em.theme.resolve_color("primary"))
        .unwrap_or(Color::DEFAULT_PRIMARY);
    let track_color = widget_track_color(em, ln);
    let bar = BarWidget {
        fallback_name: "progress",
        ratio,
        track_color,
        fill_color,
    };
    emit_bar_widget(em, ln, &bar);
}

pub(crate) struct MeterParams {
    pub(crate) value: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) low: Option<f32>,
    pub(crate) high: Option<f32>,
    pub(crate) optimum: Option<f32>,
}

pub(crate) fn emit_meter(em: &mut SlideEmitter<'_>, ln: &LayoutNode, meter: MeterParams) {
    let span = (meter.max - meter.min).max(1e-6);
    let ratio = ((meter.value - meter.min) / span).clamp(0.0, 1.0);
    let fill_color = ln
        .style
        .accent_color
        .unwrap_or_else(|| meter_zone_color(em, &meter));
    let track_color = widget_track_color(em, ln);
    let bar = BarWidget {
        fallback_name: "meter",
        ratio,
        track_color,
        fill_color,
    };
    emit_bar_widget(em, ln, &bar);
}

fn meter_zone_color(em: &SlideEmitter<'_>, meter: &MeterParams) -> Color {
    let MeterParams {
        value,
        low,
        high,
        optimum,
        ..
    } = *meter;
    let green = em
        .theme
        .resolve_color("green")
        .unwrap_or(Color::rgb(25, 128, 56));
    let orange = em
        .theme
        .resolve_color("orange")
        .unwrap_or(Color::rgb(255, 131, 43));
    let red = em
        .theme
        .resolve_color("red")
        .unwrap_or(Color::rgb(218, 30, 40));

    let in_low = low.is_some_and(|l| value < l);
    let in_high = high.is_some_and(|h| value > h);
    match optimum {
        Some(opt) if low.is_some_and(|l| opt < l) => {
            if in_low {
                green
            } else if in_high {
                red
            } else {
                orange
            }
        }
        Some(opt) if high.is_some_and(|h| opt > h) => {
            if in_high {
                green
            } else if in_low {
                red
            } else {
                orange
            }
        }
        _ => {
            if in_low || in_high {
                orange
            } else {
                green
            }
        }
    }
}

fn emit_bar_widget(em: &mut SlideEmitter<'_>, ln: &LayoutNode, bar: &BarWidget) {
    let r = ln.rect;
    let grp_id = em.alloc_id();
    let props = em.shape_props(grp_id, node_name(ln, bar.fallback_name), ln);
    em.out.push_str(&group_open_for_rect(props, r));

    emit_bar_segment(em, ln, "track", r, bar.track_color);
    let fill_w = (r.width * bar.ratio).max(0.0);
    if fill_w > 0.5 {
        let fill_rect = Rect { width: fill_w, ..r };
        emit_bar_segment(em, ln, "fill", fill_rect, bar.fill_color);
    }

    em.out.push_str(GROUP_CLOSE_XML);
}

/// One rounded, borderless, solid-filled rectangle of a bar widget.
fn emit_bar_segment(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    name: &str,
    rect: Rect,
    color: Color,
) {
    let geom = widget_round_geom(rect, ln.style.border_radius, 50_000);
    let id = em.alloc_id();
    let sp_pr = format!(
        "{xfrm}{geom}<a:solidFill>{fill}</a:solidFill><a:ln><a:noFill/></a:ln>",
        xfrm = xfrm_xml_at(ln, rect),
        fill = color_xml(color, ln.style.opacity),
    );
    em.out.push_str(&sp_xml(id, name, false, &sp_pr, ""));
}

pub(crate) fn emit_checkbox(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    checked: bool,
    label: &[RichSpan],
) {
    let r = ln.rect;
    let grp_id = em.alloc_id();
    let props = em.shape_props(grp_id, node_name(ln, "checkbox"), ln);
    em.out.push_str(&group_open_for_rect(props, r));

    let box_size = 12.0f32.min(r.height.max(8.0));
    emit_checkbox_box(em, ln, checked, box_size);
    if !label.is_empty() {
        emit_checkbox_label(em, ln, label, box_size);
    }

    em.out.push_str(GROUP_CLOSE_XML);
}

/// The square tick box, vertically centred at the left edge of the checkbox row.
fn emit_checkbox_box(em: &mut SlideEmitter<'_>, ln: &LayoutNode, checked: bool, box_size: f32) {
    let r = ln.rect;
    let box_rect = Rect {
        x: r.x,
        y: r.y + ((r.height - box_size) / 2.0).max(0.0),
        width: box_size,
        height: box_size,
    };
    let primary = ln
        .style
        .accent_color
        .or_else(|| em.theme.resolve_color("primary"))
        .unwrap_or(Color::DEFAULT_PRIMARY);
    let box_geom = widget_round_geom(box_rect, ln.style.border_radius, 18_000);
    let border = em
        .theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let box_fill = if checked {
        format!("<a:solidFill>{}</a:solidFill>", color_xml(primary, 1.0))
    } else {
        format!(
            "<a:solidFill>{}</a:solidFill>",
            color_xml(em.theme.background, 1.0)
        )
    };
    let box_line = format!(
        r#"<a:ln w="{}"><a:solidFill>{}</a:solidFill></a:ln>"#,
        pt_to_emu(1.2),
        color_xml(if checked { primary } else { border }, 1.0)
    );
    let check_body = if checked {
        checkmark_body()
    } else {
        String::new()
    };
    let box_id = em.alloc_id();
    let box_sp_pr = format!(
        "{xfrm}{box_geom}{box_fill}{box_line}",
        xfrm = xfrm_xml_at(ln, box_rect),
    );
    em.out.push_str(&sp_xml(
        box_id,
        "checkbox-box",
        false,
        &box_sp_pr,
        &check_body,
    ));
}

/// `<p:txBody>` holding the white check glyph centred in a ticked box.
fn checkmark_body() -> String {
    El::new("p:txBody")
        .child(
            El::new("a:bodyPr")
                .attr("lIns", 0)
                .attr("tIns", 0)
                .attr("rIns", 0)
                .attr("bIns", 0)
                .attr("anchor", "ctr"),
        )
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "ctr"))
                .child(
                    El::new("a:r")
                        .child(
                            El::new("a:rPr")
                                .attr("lang", "en-US")
                                .attr("sz", pt_to_hundredths(9.0))
                                .attr("b", 1)
                                .child(El::new("a:solidFill").raw(color_xml(Color::WHITE, 1.0))),
                        )
                        .child(El::new("a:t").text("✓")),
                ),
        )
        .to_xml()
}

/// The editable text box to the right of the tick box.
fn emit_checkbox_label(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    label: &[RichSpan],
    box_size: f32,
) {
    let r = ln.rect;
    let label_rect = Rect {
        x: r.x + box_size + 6.0,
        y: r.y,
        width: (r.width - box_size - 6.0).max(10.0),
        height: r.height.max(box_size),
    };
    let runs: String = label
        .iter()
        .map(|span| build_run_xml(em, span, ln))
        .collect();
    let body = El::new("p:txBody")
        .child(
            El::new("a:bodyPr")
                .attr("wrap", "square")
                .attr("lIns", 0)
                .attr("tIns", 0)
                .attr("rIns", 0)
                .attr("bIns", 0)
                .attr("anchor", "ctr"),
        )
        .child(El::new("a:lstStyle"))
        .child(El::new("a:p").raw(runs))
        .to_xml();
    let lbl_id = em.alloc_id();
    let lbl_sp_pr = format!(
        "{xfrm}{RECT_GEOM}<a:noFill/><a:ln><a:noFill/></a:ln>",
        xfrm = xfrm_xml_at(ln, label_rect),
    );
    em.out
        .push_str(&sp_xml(lbl_id, "checkbox-label", true, &lbl_sp_pr, &body));
}

pub(crate) fn emit_fieldset(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    legend: Option<&[RichSpan]>,
    emit_child: fn(&mut SlideEmitter<'_>, &LayoutNode),
) {
    let r = ln.rect;
    let legend_drop = if legend.is_some() { 6.0 } else { 0.0 };
    let frame_rect = Rect {
        x: r.x,
        y: r.y + legend_drop,
        width: r.width,
        height: (r.height - legend_drop).max(10.0),
    };
    emit_fieldset_frame(em, ln, frame_rect);

    if let Some(spans) = legend
        && !spans.is_empty()
    {
        emit_fieldset_legend(em, ln, spans);
    }

    for child in &ln.children {
        emit_child(em, child);
    }
}

/// The rounded outline of a fieldset, drawn below the legend line.
fn emit_fieldset_frame(em: &mut SlideEmitter<'_>, ln: &LayoutNode, frame_rect: Rect) {
    let frame_id = em.alloc_id();
    let border_color = ln
        .style
        .border_color
        .or_else(|| em.theme.resolve_color("border"))
        .unwrap_or(Color::DEFAULT_BORDER);
    let border_w = if ln.style.border_width > 0.0 {
        ln.style.border_width
    } else {
        1.0
    };
    let frame_sp_pr = format!(
        r#"{xfrm}{CHECKBOX_GEOM}<a:noFill/><a:ln w="{w}"><a:solidFill>{c}</a:solidFill></a:ln>"#,
        xfrm = xfrm_xml_at(ln, frame_rect),
        w = pt_to_emu(border_w),
        c = color_xml(border_color, ln.style.opacity),
    );
    let props = em.shape_props(frame_id, node_name(ln, "fieldset"), ln);
    em.out
        .push_str(&shape_with_properties(props, false, None, &frame_sp_pr, ""));
}

/// The legend label, drawn over the top edge of the fieldset frame.
fn emit_fieldset_legend(em: &mut SlideEmitter<'_>, ln: &LayoutNode, spans: &[RichSpan]) {
    let r = ln.rect;
    let text_len: usize = spans.iter().map(|s| s.text.chars().count()).sum();
    let legend_w = ((text_len as f32) * 7.2 + 12.0).clamp(32.0, (r.width - 20.0).max(32.0));
    let legend_rect = Rect {
        x: r.x + 10.0,
        y: r.y,
        width: legend_w,
        height: 14.0,
    };
    let runs: String = spans
        .iter()
        .map(|span| build_run_xml(em, span, ln))
        .collect();
    let body = El::new("p:txBody")
        .child(
            El::new("a:bodyPr")
                .attr("wrap", "none")
                .attr("lIns", pt_to_emu(4.0))
                .attr("tIns", 0)
                .attr("rIns", pt_to_emu(4.0))
                .attr("bIns", 0)
                .attr("anchor", "ctr"),
        )
        .child(El::new("a:lstStyle"))
        .child(El::new("a:p").raw(runs))
        .to_xml();
    let leg_id = em.alloc_id();
    let leg_sp_pr = format!(
        "{xfrm}{RECT_GEOM}<a:solidFill>{bg}</a:solidFill><a:ln><a:noFill/></a:ln>",
        xfrm = xfrm_xml_at(ln, legend_rect),
        bg = color_xml(em.theme.background, 1.0),
    );
    em.out
        .push_str(&sp_xml(leg_id, "legend", true, &leg_sp_pr, &body));
}
