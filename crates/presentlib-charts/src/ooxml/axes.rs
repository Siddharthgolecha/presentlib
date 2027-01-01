//! Category, value, XY and secondary axis elements.

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{
    AxisAutoscale, AxisPos, ChartAxis, ChartKind, ChartSpec, Color, GridlineDash, Theme,
};
use presentlib_xml::El;

use crate::axis::{ValueAxis, axis_grid_color, axis_line_color, is_horizontal_bar};

use super::elements::{
    CAT_AXIS_2_ID, CAT_AXIS_ID, VAL_AXIS_2_ID, VAL_AXIS_ID, chart_text_properties, flag,
    horizontal_category_text, label_run, rich_text_tx, solid_fill, val_el,
};

/// Axis title font size in 1/100 pt.
const AXIS_TITLE_FONT_SZ: u32 = 950;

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

fn axis_title_size(spec: &ChartSpec, pos: AxisPos) -> u32 {
    crate::font_sz(
        spec.typography
            .axis_size(pos, AXIS_TITLE_FONT_SZ as f32 / 100.0),
    )
}

pub(super) fn is_deleted(axis: Option<&ChartAxis>) -> u8 {
    flag(axis.is_some_and(|a| !a.visible))
}

pub(super) fn axis_title_el(axis: Option<&ChartAxis>, font_size: u32, theme: &Theme) -> Option<El> {
    let title = axis.and_then(|a| a.title.as_deref())?;
    let paragraph = El::new("a:p").child(
        El::new("a:r")
            .child(
                label_run("a:rPr", font_size, axis_line_color(theme), theme)
                    .attr("lang", "en-US")
                    .attr("b", 0),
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
fn axis_tail(
    el: El,
    cross_ax: u32,
    labels: &str,
    crosses: &str,
    typography: El,
    theme: &Theme,
) -> El {
    el.child(val_el("c:tickLblPos", labels))
        .child(line_style(axis_line_color(theme)))
        .child(typography)
        .child(val_el("c:crossAx", cross_ax))
        .child(val_el("c:crosses", crosses))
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

fn category_axis(
    id: u32,
    pos: AxisPos,
    axis: Option<&ChartAxis>,
    reverse: bool,
    title_size: u32,
    theme: &Theme,
) -> El {
    let major_tick = axis
        .and_then(|a| a.major_tick_mark)
        .map_or("none", |t| t.ooxml_val());
    let minor_tick = axis
        .and_then(|a| a.minor_tick_mark)
        .map_or("none", |t| t.ooxml_val());
    El::new("c:catAx")
        .child(val_el("c:axId", id))
        .child(El::new("c:scaling").child(val_el(
            "c:orientation",
            if reverse { "maxMin" } else { "minMax" },
        )))
        .child(val_el("c:delete", is_deleted(axis)))
        .child(val_el("c:axPos", axis_pos_code(pos)))
        .child_opt(axis_title_el(axis, title_size, theme))
        .child(val_el("c:majorTickMark", major_tick))
        .child(val_el("c:minorTickMark", minor_tick))
}

fn value_axis_crossing(spec: &ChartSpec, id: u32, pos: AxisPos) -> &'static str {
    if matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble) {
        if id == CAT_AXIS_ID && crate::axis::primary_vertical_axis(spec) == AxisPos::Right {
            "max"
        } else {
            "min"
        }
    } else if pos == AxisPos::Right {
        "max"
    } else {
        "autoZero"
    }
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
    let number_format = find_axis(&spec.axes, pos)
        .and_then(|axis| axis.format.as_deref())
        .or_else(|| axis.percent.then_some("0%"))
        .map(|format| {
            El::new("c:numFmt")
                .attr("formatCode", crate::native_number_format(format))
                .attr("sourceLinked", 0)
        });
    let title = axis_title_el(
        find_axis(&spec.axes, pos),
        axis_title_size(spec, pos),
        theme,
    );
    let val = El::new("c:valAx")
        .child(val_el("c:axId", id))
        .child(scaling)
        .child(val_el("c:delete", flag(!axis.visible)))
        .child(val_el("c:axPos", axis_pos_code(pos)))
        .child_opt(grid)
        .child_opt(minor_grid)
        .child_opt(title)
        .child_opt(number_format)
        .child(val_el(
            "c:majorTickMark",
            if spec.kind == ChartKind::Radar {
                "none"
            } else {
                axis.major_tick_mark.ooxml_val()
            },
        ))
        .child(val_el(
            "c:minorTickMark",
            if spec.kind == ChartKind::Radar {
                "none"
            } else {
                axis.minor_tick_mark.ooxml_val()
            },
        ));
    let typography = chart_text_properties(
        "c:txPr",
        crate::font_sz(axis.font_size_pt),
        axis_line_color(theme),
        theme,
    );
    let labels = if spec.kind == ChartKind::Radar {
        "none"
    } else {
        "nextTo"
    };
    let val = axis_tail(
        val,
        cross_id,
        labels,
        value_axis_crossing(spec, id, pos),
        typography,
        theme,
    );
    let extension =
        computed_axis_extension(axis, [emit_min, emit_max, emit_major_unit, emit_minor_unit]);
    val.child_opt(emit_major_unit.map(|u| val_el("c:majorUnit", u)))
        .child_opt(emit_minor_unit.map(|u| val_el("c:minorUnit", u)))
        .child_opt(extension)
}

fn computed_axis_extension(
    axis: ValueAxis,
    [emit_min, emit_max, emit_major_unit, emit_minor_unit]: [Option<f64>; 4],
) -> Option<El> {
    let computed = [
        ("min", axis.authored_min.is_none() && emit_min.is_some()),
        ("max", axis.authored_max.is_none() && emit_max.is_some()),
        (
            "majorUnit",
            axis.authored_major_unit.is_none() && emit_major_unit.is_some(),
        ),
        (
            "minorUnit",
            axis.authored_minor_unit.is_none() && emit_minor_unit.is_some(),
        ),
    ];
    (axis.autoscale == AxisAutoscale::Locked && computed.iter().any(|(_, value)| *value)).then(
        || {
            let mut marker =
                El::new("pl:computedAxis").attr("xmlns:pl", "https://presentlib.com/ooxml");
            for (name, present) in computed {
                marker = marker.attr_opt(name, present.then_some(1));
            }
            El::new("c:extLst").child(
                El::new("c:ext")
                    .attr("uri", presentlib_ir::chart::COMPUTED_AXIS_EXT_URI)
                    .child(marker),
            )
        },
    )
}

pub(super) fn axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let (cat_pos, val_pos) = if is_horizontal_bar(spec.kind) {
        (AxisPos::Left, AxisPos::Bottom)
    } else {
        (AxisPos::Bottom, crate::axis::primary_vertical_axis(spec))
    };
    let axis = find_axis(&spec.axes, cat_pos);
    let cat = category_axis(
        CAT_AXIS_ID,
        cat_pos,
        axis,
        spec.rtl && cat_pos == AxisPos::Bottom,
        axis_title_size(spec, cat_pos),
        theme,
    );
    let scale = ValueAxis::resolve_with_theme(spec, val_pos, Some(theme));
    let value_axis_has_negative = spec.kind != ChartKind::Radar && scale.min < 0.0;
    let labels = if value_axis_has_negative {
        "low"
    } else {
        "nextTo"
    };
    let color = if is_horizontal_bar(spec.kind) {
        theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT)
    } else {
        axis_line_color(theme)
    };
    let typography = (crate::font_sz(spec.category_font_size()), color);
    vec![
        axis_tail(
            cat,
            VAL_AXIS_ID,
            labels,
            if scale.log_base.is_some() {
                "min"
            } else {
                "autoZero"
            },
            if is_horizontal_bar(spec.kind)
                || matches!(
                    spec.kind,
                    ChartKind::Column | ChartKind::StackedColumn | ChartKind::StackedColumn100
                )
            {
                horizontal_category_text(typography.0, typography.1, theme)
            } else {
                chart_text_properties("c:txPr", typography.0, typography.1, theme)
            },
            theme,
        )
        .child_opt(crate::has_negative_column_labels(spec).then(|| val_el("c:lblOffset", 160)))
        .child_opt(
            axis.and_then(|a| a.label_interval)
                .filter(|n| *n > 0)
                .or_else(|| {
                    matches!(
                        spec.kind,
                        ChartKind::Column | ChartKind::StackedColumn | ChartKind::StackedColumn100
                    )
                    .then_some(1)
                })
                .map(|n| val_el("c:tickLblSkip", n)),
        ),
        value_axis(spec, theme, val_pos, VAL_AXIS_ID, CAT_AXIS_ID),
    ]
}

pub(super) fn xy_axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    vec![
        value_axis(spec, theme, AxisPos::Bottom, CAT_AXIS_ID, VAL_AXIS_ID),
        value_axis(
            spec,
            theme,
            crate::axis::primary_vertical_axis(spec),
            VAL_AXIS_ID,
            CAT_AXIS_ID,
        ),
    ]
}

pub(super) fn secondary_axes_els(spec: &ChartSpec, theme: &Theme) -> Vec<El> {
    let cat = El::new("c:catAx")
        .child(val_el("c:axId", CAT_AXIS_2_ID))
        .child(El::new("c:scaling").child(val_el(
            "c:orientation",
            if spec.rtl { "maxMin" } else { "minMax" },
        )))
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
