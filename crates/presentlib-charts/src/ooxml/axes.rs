//! Category, value, XY and secondary axis elements.

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{AxisAutoscale, AxisPos, ChartAxis, ChartSpec, Color, GridlineDash, Theme};
use presentlib_xml::El;

use crate::axis::{ValueAxis, axis_grid_color, axis_line_color, is_horizontal_bar};

use super::elements::{
    CAT_AXIS_2_ID, CAT_AXIS_ID, VAL_AXIS_2_ID, VAL_AXIS_ID, flag, rich_text_tx, solid_fill, val_el,
};

/// Axis title font size in 1/100 pt.
const AXIS_TITLE_FONT_SZ: u32 = 1000;

pub(super) fn axis_pos_code(pos: AxisPos) -> &'static str {
    match pos {
        AxisPos::Left => "l",
        AxisPos::Bottom => "b",
        AxisPos::Top => "t",
        AxisPos::Right => "r",
    }
}

pub(super) fn find_axis(axes: &[ChartAxis], pos: AxisPos) -> Option<&ChartAxis> {
    axes.iter().find(|a| a.pos == pos)
}

pub(super) fn is_deleted(axis: Option<&ChartAxis>) -> u8 {
    flag(axis.is_some_and(|a| !a.visible))
}

pub(super) fn axis_title_el(axis: Option<&ChartAxis>) -> Option<El> {
    let title = axis.and_then(|a| a.title.as_deref())?;
    let paragraph = El::new("a:p").child(
        El::new("a:r")
            .child(
                El::new("a:rPr")
                    .attr("lang", "en-US")
                    .attr("sz", AXIS_TITLE_FONT_SZ),
            )
            .child(El::new("a:t").text(title)),
    );
    Some(
        El::new("c:title")
            .child(rich_text_tx(paragraph))
            .child(val_el("c:overlay", 0)),
    )
}

/// The tail every axis shares: label position and crossing.
fn axis_tail(el: El, cross_ax: u32, theme: &Theme) -> El {
    el.child(val_el("c:tickLblPos", "nextTo"))
        .child(line_style(axis_line_color(theme)))
        .child(val_el("c:crossAx", cross_ax))
        .child(val_el("c:crosses", "autoZero"))
}

pub(super) fn orientation() -> El {
    val_el("c:orientation", "minMax")
}

fn line_style(color: Color) -> El {
    // 0.6 points, shared with the SVG stroke.
    El::new("c:spPr").child(El::new("a:ln").attr("w", 7620).child(solid_fill(color)))
}

fn gridline_sp_pr(color: Color, width_pt: f32, dash: GridlineDash) -> El {
    let mut ln = El::new("a:ln")
        .attr("w", pt_to_emu(width_pt.max(0.25)))
        .child(solid_fill(color));
    if dash != GridlineDash::Solid {
        ln = ln.child(El::new("a:prstDash").attr("val", dash.ooxml_val()));
    }
    El::new("c:spPr").child(ln)
}

fn category_axis(id: u32, pos: AxisPos, axis: Option<&ChartAxis>) -> El {
    let major_tick = axis
        .and_then(|a| a.major_tick_mark)
        .map_or("none", |t| t.ooxml_val());
    let minor_tick = axis
        .and_then(|a| a.minor_tick_mark)
        .map_or("none", |t| t.ooxml_val());
    El::new("c:catAx")
        .child(val_el("c:axId", id))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", is_deleted(axis)))
        .child(val_el("c:axPos", axis_pos_code(pos)))
        .child_opt(axis_title_el(axis))
        .child(val_el("c:majorTickMark", major_tick))
        .child(val_el("c:minorTickMark", minor_tick))
}

fn value_axis(spec: &ChartSpec, theme: &Theme, pos: AxisPos, id: u32, cross_id: u32) -> El {
    let axis = ValueAxis::resolve_with_theme(spec, pos, Some(theme));
    let (emit_max, emit_min, emit_major_unit, emit_minor_unit) =
        if axis.autoscale == AxisAutoscale::Auto {
            (
                axis.authored_max,
                axis.authored_min,
                axis.authored_major_unit,
                axis.authored_minor_unit,
            )
        } else {
            (
                Some(axis.max),
                Some(axis.min),
                axis.log_base.is_none().then_some(axis.major_unit),
                axis.log_base.is_none().then_some(axis.minor_unit()),
            )
        };
    let scaling = El::new("c:scaling")
        .child_opt(axis.log_base.map(|base| val_el("c:logBase", base)))
        .child(orientation())
        .child_opt(emit_max.map(|v| val_el("c:max", v)))
        .child_opt(emit_min.map(|v| val_el("c:min", v)));
    let major_grid_color = axis
        .major_grid_color
        .unwrap_or_else(|| axis_grid_color(theme));
    let grid = axis.gridlines.then(|| {
        El::new("c:majorGridlines").child(gridline_sp_pr(
            major_grid_color,
            axis.major_grid_width_pt,
            axis.major_grid_dash,
        ))
    });
    let minor_grid_color = axis.minor_grid_color.unwrap_or(major_grid_color);
    let minor_grid = axis.minor_gridlines.then(|| {
        El::new("c:minorGridlines").child(gridline_sp_pr(
            minor_grid_color,
            axis.minor_grid_width_pt,
            axis.minor_grid_dash,
        ))
    });
    let percent_format = axis.percent.then(|| {
        El::new("c:numFmt")
            .attr("formatCode", "0%")
            .attr("sourceLinked", 0)
    });
    let val = El::new("c:valAx")
        .child(val_el("c:axId", id))
        .child(scaling)
        .child(val_el("c:delete", flag(!axis.visible)))
        .child(val_el("c:axPos", axis_pos_code(pos)))
        .child_opt(grid)
        .child_opt(minor_grid)
        .child_opt(axis_title_el(find_axis(&spec.axes, pos)))
        .child_opt(percent_format)
        .child(val_el("c:majorTickMark", axis.major_tick_mark.ooxml_val()))
        .child(val_el("c:minorTickMark", axis.minor_tick_mark.ooxml_val()));
    let val = if pos == AxisPos::Right {
        val.child(val_el("c:tickLblPos", "nextTo"))
            .child(line_style(axis_line_color(theme)))
            .child(val_el("c:crossAx", cross_id))
            .child(val_el("c:crosses", "max"))
    } else {
        axis_tail(val, cross_id, theme)
    };
    val.child_opt(emit_major_unit.map(|u| val_el("c:majorUnit", u)))
        .child_opt(emit_minor_unit.map(|u| val_el("c:minorUnit", u)))
}

pub(super) fn axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let (cat_pos, val_pos) = if is_horizontal_bar(spec.kind) {
        (AxisPos::Left, AxisPos::Bottom)
    } else {
        (AxisPos::Bottom, AxisPos::Left)
    };
    let cat = category_axis(CAT_AXIS_ID, cat_pos, find_axis(&spec.axes, cat_pos));
    vec![
        axis_tail(cat, VAL_AXIS_ID, theme),
        value_axis(spec, theme, val_pos, VAL_AXIS_ID, CAT_AXIS_ID),
    ]
}

pub(super) fn xy_axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    vec![
        value_axis(spec, theme, AxisPos::Bottom, CAT_AXIS_ID, VAL_AXIS_ID),
        value_axis(spec, theme, AxisPos::Left, VAL_AXIS_ID, CAT_AXIS_ID),
    ]
}

pub(super) fn secondary_axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let cat = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_2_ID))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", 1))
        .child(val_el("c:axPos", "t"))
        .child(val_el("c:tickLblPos", "none"))
        .child(val_el("c:crossAx", VAL_AXIS_2_ID))
        .child(val_el("c:crosses", "max"));
    vec![
        cat,
        value_axis(spec, theme, AxisPos::Right, VAL_AXIS_2_ID, CAT_AXIS_2_ID),
    ]
}
