//! Category, value, XY and secondary axis elements.

use presentlib_ir::{AxisPos, AxisScale, ChartAxis, ChartSpec};
use presentlib_xml::El;

use super::elements::{
    CAT_AXIS_2_ID, CAT_AXIS_ID, VAL_AXIS_2_ID, VAL_AXIS_ID, flag, rich_text_tx, val_el,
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

pub(super) fn log_base_el(axis: Option<&ChartAxis>) -> Option<El> {
    axis.filter(|a| a.scale == AxisScale::Log)
        .map(|a| val_el("c:logBase", a.log_base.unwrap_or(10.0)))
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
pub(super) fn axis_tail(el: El, cross_ax: u32) -> El {
    el.child(val_el("c:tickLblPos", "nextTo"))
        .child(val_el("c:crossAx", cross_ax))
        .child(val_el("c:crosses", "autoZero"))
}

pub(super) fn orientation() -> El {
    val_el("c:orientation", "minMax")
}

pub(super) fn major_gridlines(axis: Option<&ChartAxis>) -> Option<El> {
    axis.is_none_or(|a| a.gridlines)
        .then(|| El::new("c:majorGridlines"))
}

pub(super) fn axes_els(spec: &ChartSpec, horizontal_bars: bool) -> Vec<El> {
    let (cat_pos, val_pos) = if horizontal_bars {
        (AxisPos::Left, AxisPos::Bottom)
    } else {
        (AxisPos::Bottom, AxisPos::Left)
    };
    let cat_ax = find_axis(&spec.axes, cat_pos);
    let val_ax = find_axis(&spec.axes, val_pos);

    let val_scaling = El::new("c:scaling")
        .child_opt(log_base_el(val_ax))
        .child(orientation())
        .child_opt(val_ax.and_then(|a| a.max).map(|m| val_el("c:max", m)))
        .child_opt(val_ax.and_then(|a| a.min).map(|m| val_el("c:min", m)));

    let cat = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_ID))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", is_deleted(cat_ax)))
        .child(val_el("c:axPos", axis_pos_code(cat_pos)))
        .child_opt(axis_title_el(cat_ax));
    let val = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_ID))
        .child(val_scaling)
        .child(val_el("c:delete", is_deleted(val_ax)))
        .child(val_el("c:axPos", axis_pos_code(val_pos)))
        .child_opt(major_gridlines(val_ax))
        .child_opt(axis_title_el(val_ax));
    vec![axis_tail(cat, VAL_AXIS_ID), axis_tail(val, CAT_AXIS_ID)]
}

pub(super) fn xy_axes_els(spec: &ChartSpec) -> Vec<El> {
    let x_ax = find_axis(&spec.axes, AxisPos::Bottom);
    let y_ax = find_axis(&spec.axes, AxisPos::Left);
    let x = El::new("c:valAx")
        .child(val_el("c:axId", CAT_AXIS_ID))
        .child(
            El::new("c:scaling")
                .child_opt(log_base_el(x_ax))
                .child(orientation()),
        )
        .child(val_el("c:delete", is_deleted(x_ax)))
        .child(val_el("c:axPos", "b"));
    let y = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_ID))
        .child(
            El::new("c:scaling")
                .child_opt(log_base_el(y_ax))
                .child(orientation()),
        )
        .child(val_el("c:delete", is_deleted(y_ax)))
        .child(val_el("c:axPos", "l"))
        .child_opt(major_gridlines(y_ax));
    vec![axis_tail(x, VAL_AXIS_ID), axis_tail(y, CAT_AXIS_ID)]
}

pub(super) fn secondary_axes_els(spec: &ChartSpec) -> Vec<El> {
    let right_ax = find_axis(&spec.axes, AxisPos::Right);
    let val_scaling = El::new("c:scaling")
        .child_opt(log_base_el(right_ax))
        .child(orientation())
        .child_opt(right_ax.and_then(|a| a.max).map(|m| val_el("c:max", m)))
        .child_opt(right_ax.and_then(|a| a.min).map(|m| val_el("c:min", m)));

    let cat2 = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_2_ID))
        .child(El::new("c:scaling").child(orientation()))
        .child(val_el("c:delete", 1))
        .child(val_el("c:axPos", "t"))
        .child(val_el("c:tickLblPos", "none"))
        .child(val_el("c:crossAx", VAL_AXIS_2_ID))
        .child(val_el("c:crosses", "max"));

    let mut val2 = El::new("c:valAx")
        .child(val_el("c:axId", VAL_AXIS_2_ID))
        .child(val_scaling)
        .child(val_el("c:delete", is_deleted(right_ax)))
        .child(val_el("c:axPos", "r"));
    if right_ax.is_some_and(|a| a.gridlines) {
        val2 = val2.child(El::new("c:majorGridlines"));
    }
    val2 = val2
        .child_opt(axis_title_el(right_ax))
        .child(val_el("c:tickLblPos", "nextTo"))
        .child(val_el("c:crossAx", CAT_AXIS_2_ID))
        .child(val_el("c:crosses", "max"));
    vec![cat2, val2]
}
