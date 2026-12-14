//! Native editable PowerPoint shape emitters for HTML5 widgets:
//! `<progress>`, `<meter>`, `<input type="checkbox">`, and `<fieldset>`/`<legend>`.

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{Color, RichSpan};
use presentlib_layout::{LayoutNode, Rect};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    GROUP_CLOSE_XML, color_xml, group_with_properties, node_name, shape_with_properties, sp_xml,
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
        ((radius_pt / min_dim) * 100_000.0)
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
    emit_bar_widget(em, ln, "progress", ratio, track_color, fill_color);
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
        .unwrap_or_else(|| meter_zone_color(em, meter.value, meter.low, meter.high, meter.optimum));
    let track_color = widget_track_color(em, ln);
    emit_bar_widget(em, ln, "meter", ratio, track_color, fill_color);
}

fn meter_zone_color(
    em: &SlideEmitter<'_>,
    value: f32,
    low: Option<f32>,
    high: Option<f32>,
    optimum: Option<f32>,
) -> Color {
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

fn emit_bar_widget(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    fallback: &str,
    ratio: f32,
    track_color: Color,
    fill_color: Color,
) {
    let r = ln.rect;
    let grp_id = em.alloc_id();
    let props = em.shape_props(grp_id, node_name(ln, fallback), ln);
    em.out.push_str(&group_with_properties(
        props,
        pt_to_emu(r.x),
        pt_to_emu(r.y),
        pt_to_emu(r.width.max(1.0)),
        pt_to_emu(r.height.max(1.0)),
    ));

    let track_geom = widget_round_geom(r, ln.style.border_radius, 50_000);
    let track_id = em.alloc_id();
    let track_sp_pr = format!(
        "{xfrm}{track_geom}<a:solidFill>{fill}</a:solidFill><a:ln><a:noFill/></a:ln>",
        xfrm = xfrm_xml_at(ln, r),
        fill = color_xml(track_color, ln.style.opacity),
    );
    em.out
        .push_str(&sp_xml(track_id, "track", false, &track_sp_pr, ""));

    let fill_w = (r.width * ratio).max(0.0);
    if fill_w > 0.5 {
        let fill_rect = Rect {
            x: r.x,
            y: r.y,
            width: fill_w,
            height: r.height,
        };
        let fill_geom = widget_round_geom(fill_rect, ln.style.border_radius, 50_000);
        let fill_id = em.alloc_id();
        let fill_sp_pr = format!(
            "{xfrm}{fill_geom}<a:solidFill>{fill}</a:solidFill><a:ln><a:noFill/></a:ln>",
            xfrm = xfrm_xml_at(ln, fill_rect),
            fill = color_xml(fill_color, ln.style.opacity),
        );
        em.out
            .push_str(&sp_xml(fill_id, "fill", false, &fill_sp_pr, ""));
    }

    em.out.push_str(GROUP_CLOSE_XML);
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
    em.out.push_str(&group_with_properties(
        props,
        pt_to_emu(r.x),
        pt_to_emu(r.y),
        pt_to_emu(r.width.max(1.0)),
        pt_to_emu(r.height.max(1.0)),
    ));

    let box_size = 12.0f32.min(r.height.max(8.0));
    let box_y = r.y + ((r.height - box_size) / 2.0).max(0.0);
    let box_rect = Rect {
        x: r.x,
        y: box_y,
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
                                    .child(
                                        El::new("a:solidFill").raw(color_xml(Color::WHITE, 1.0)),
                                    ),
                            )
                            .child(El::new("a:t").text("✓")),
                    ),
            )
            .to_xml()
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

    if !label.is_empty() {
        let label_x = r.x + box_size + 6.0;
        let label_rect = Rect {
            x: label_x,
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

    em.out.push_str(GROUP_CLOSE_XML);
}

pub(crate) fn emit_fieldset(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    legend: Option<&[RichSpan]>,
    emit_child: fn(&mut SlideEmitter<'_>, &LayoutNode),
) {
    let r = ln.rect;
    let frame_id = em.alloc_id();
    let frame_rect = Rect {
        x: r.x,
        y: r.y + if legend.is_some() { 6.0 } else { 0.0 },
        width: r.width,
        height: (r.height - if legend.is_some() { 6.0 } else { 0.0 }).max(10.0),
    };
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

    if let Some(spans) = legend
        && !spans.is_empty()
    {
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

    for child in &ln.children {
        emit_child(em, child);
    }
}
