use presentlib_ir::text::xml_escape;
use presentlib_ir::{
    AxisPos, ChartAxis, ChartSeries, ChartSpec, Color, GridlineDash, Theme, TickMark,
};

use crate::axis::{ValueAxis, axis_grid_color, axis_line_color};
use crate::math::trendline_points;
use crate::series_color;

use super::text::{ChartText, LabelAnchor};

/// Outer bounds of a chart in SVG user units.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) addressable: bool,
}

/// PowerPoint expresses the gap between category groups as a percentage of one bar.
pub(super) fn bar_thickness(slot: f32, bars: usize, gap_width: u32) -> f32 {
    slot / (bars.max(1) as f32 + gap_width.min(crate::MAX_GAP_WIDTH) as f32 / 100.0)
}

/// Space reserved for one axis title.
const TITLE_ROOM: f32 = 12.0;

fn axis_with_title(spec: &ChartSpec, pos: AxisPos) -> Option<&ChartAxis> {
    spec.axes
        .iter()
        .find(|a| a.pos == pos && a.visible && a.title.is_some())
}

fn title_room(spec: &ChartSpec, pos: AxisPos, with_titles: bool) -> f32 {
    if with_titles && axis_with_title(spec, pos).is_some() {
        TITLE_ROOM * spec.typography.axis_size(pos, 9.5) / 9.5
    } else {
        0.0
    }
}

/// Authored plot fractions use the entire chart, including its title and legend.
pub(super) fn authored_plot_rect(frame: Frame, spec: &ChartSpec) -> Option<(f32, f32, f32, f32)> {
    let pa = crate::axis::reference_plot(spec).or(spec.plot_area)?;
    (pa.x.is_finite() && pa.y.is_finite() && pa.w.is_finite() && pa.h.is_finite()).then(|| {
        (
            frame.x + frame.width * pa.x.clamp(0.0, 1.0),
            frame.y + frame.height * pa.y.clamp(0.0, 1.0),
            frame.width * pa.w.clamp(0.01, 1.0),
            frame.height * pa.h.clamp(0.01, 1.0),
        )
    })
}

/// The automatic plot uses the frame after space has been reserved for other chart elements.
pub(super) fn plot_rect(
    frame: Frame,
    outer: Frame,
    spec: &ChartSpec,
    with_titles: bool,
) -> (f32, f32, f32, f32) {
    if let Some(rect) = authored_plot_rect(outer, spec) {
        return rect;
    }
    let secondary = spec.series.iter().any(|s| s.secondary_axis)
        || crate::axis::primary_vertical_axis(spec) == AxisPos::Right;
    let left_axis_hidden = spec
        .axes
        .iter()
        .any(|axis| axis.pos == AxisPos::Left && !axis.visible);
    let value_text_scale = |pos| spec.typography.axis_size(pos, 8.5) / 8.5;
    let pad_l = if spec.kind == presentlib_ir::ChartKind::Line && spec.rtl && left_axis_hidden {
        13.0
    } else {
        30.0 * value_text_scale(AxisPos::Left)
    } + title_room(spec, AxisPos::Left, with_titles);
    let pad_r = (if secondary {
        34.0 * value_text_scale(AxisPos::Right)
    } else {
        12.0
    }) + title_room(spec, AxisPos::Right, with_titles);
    let pad_t = 12.0 + title_room(spec, AxisPos::Top, with_titles);
    let pad_b = 22.0 * (spec.typography.axis_size(AxisPos::Bottom, 10.0) / 10.0).max(1.0)
        + category_label_extra_room(spec)
        + title_room(spec, AxisPos::Bottom, with_titles);
    (
        frame.x + pad_l,
        frame.y + pad_t,
        (frame.width - pad_l - pad_r).max(20.0),
        (frame.height - pad_t - pad_b).max(20.0),
    )
}

/// Room to reserve at the left and bottom of `frame` for axis titles.
pub(super) fn title_rooms(spec: &ChartSpec) -> (f32, f32) {
    (
        title_room(spec, AxisPos::Left, true),
        title_room(spec, AxisPos::Bottom, true),
    )
}

/// Axis titles, centred along their axis: left and right ones rotated.
pub(super) fn draw_axis_titles(
    spec: &ChartSpec,
    frame: Frame,
    plot: PlotArea,
    theme: &Theme,
    out: &mut String,
) {
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    for axis in spec.axes.iter().filter(|a| a.visible) {
        let Some(title) = &axis.title else {
            continue;
        };
        let mid_x = plot.x + plot.w * 0.5;
        let mid_y = plot.y + plot.h * 0.5;
        let (x, y, rotate) = match axis.pos {
            AxisPos::Left => (frame.x + 8.0, mid_y, Some(-90)),
            AxisPos::Right => (frame.x + frame.width - 4.0, mid_y, Some(90)),
            AxisPos::Bottom => (mid_x, frame.y + frame.height - 4.0, None),
            AxisPos::Top => (mid_x, frame.y + 9.0, None),
        };
        let size = spec.typography.axis_size(axis.pos, 9.5);
        let transform = rotate
            .map(|deg| format!(" transform=\"rotate({deg} {x:.2} {y:.2})\""))
            .unwrap_or_default();
        out.push_str(&format!(
            "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\"{transform} font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>\n",
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(title)
        ));
    }
}

/// Whether the data label of point `idx` of series `s` is shown, as in the `.pptx`: explicit
/// label points win, otherwise the series (or chart-wide) setting applies.
pub(crate) fn label_visible(spec: &ChartSpec, s: &ChartSeries, idx: usize) -> bool {
    if s.label_points.is_empty() {
        s.show_values.unwrap_or(spec.data_labels.visible)
    } else {
        s.label_points.contains(&idx)
    }
}

/// A position in SVG user units.
#[derive(Clone, Copy)]
pub(crate) struct Point {
    pub(super) x: f32,
    pub(super) y: f32,
}

impl Point {
    pub(crate) fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Connect the points with cubic segments while keeping every data point on the curve.
pub(super) fn append_smoothed_path(path: &mut String, points: &[Point]) {
    use std::fmt::Write;

    let Some(first) = points.first() else { return };
    let _ = write!(path, "M{:.2},{:.2} ", first.x, first.y);
    for (index, pair) in points.windows(2).enumerate() {
        let (start, end) = (pair[0], pair[1]);
        let before = points[index.saturating_sub(1)];
        let after = points.get(index + 2).copied().unwrap_or(end);
        let _ = write!(
            path,
            "C{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} ",
            start.x + (end.x - before.x) / 6.0,
            start.y + (end.y - before.y) / 6.0,
            end.x - (after.x - start.x) / 6.0,
            end.y - (after.y - start.y) / 6.0,
            end.x,
            end.y
        );
    }
}

pub(super) fn draw_smoothed_line(
    points: impl Iterator<Item = Point>,
    color: Color,
    out: &mut String,
) {
    use std::fmt::Write;

    let mut path = String::new();
    append_smoothed_path(&mut path, &points.collect::<Vec<_>>());
    let _ = writeln!(
        out,
        "  <path d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>",
        color.to_css()
    );
}

pub(super) fn category_label_extra_room(spec: &ChartSpec) -> f32 {
    if crate::has_negative_column_labels(spec) {
        6.0
    } else {
        0.0
    }
}

/// PowerPoint uses the inside base for negative columns with room and falls
/// back below the segment when its label would be taller than the bar.
pub(super) fn clustered_column_label(
    spec: &ChartSpec,
    series: &ChartSeries,
    theme: &Theme,
    fill: Color,
    (top, height): (f32, f32),
    plot_top: f32,
    value: f64,
) -> (f32, Color) {
    let inset = (spec.typography.label_size() * 0.8).min(height * 0.5);
    let inside_base = series.error_bars.is_some();
    let y = if inside_base {
        if value >= 0.0 {
            top + height - inset
        } else {
            top + inset
        }
    } else if value >= 0.0 {
        (top - 7.0).max(plot_top + 4.0)
    } else if height >= 15.0 {
        top + 8.0
    } else {
        top + height + 7.0
    };
    let color = series_label_color(spec, series, theme).unwrap_or_else(|| {
        if inside_base {
            crate::contrasting_text(fill)
        } else {
            theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT)
        }
    });
    (y, color)
}

/// A data label centred on `at`, drawn with the label number `format`.
pub(super) fn value_label(
    at: Point,
    v: f64,
    format: Option<&str>,
    color: Color,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    text.draw_data_label(
        &fmt_label(v, format),
        at,
        LabelAnchor::Middle,
        frame,
        color,
        out,
    );
}

/// Where the numbers of a value axis sit.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum TickSide {
    Left,
    Right,
    Bottom,
}

impl TickSide {
    pub(super) fn vertical(pos: AxisPos) -> Self {
        if pos == AxisPos::Right {
            Self::Right
        } else {
            Self::Left
        }
    }
}

/// One axis number, placed beside the axis.
pub(crate) fn tick_text(
    at: Point,
    anchor: &str,
    text: &str,
    size: f32,
    theme: &Theme,
    out: &mut String,
) {
    let Point { x, y } = at;
    let text = xml_escape(text);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    out.push_str(&format!(
        "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{text}</text>\n",
        xml_escape(&theme.body_font),
        muted.to_css(),
    ));
}

/// Draw the axis line, labels, and marks at the values written to the native chart.
pub(super) fn draw_value_axis(
    spec: &ChartSpec,
    plot: PlotArea,
    axis: ValueAxis,
    side: TickSide,
    theme: &Theme,
    out: &mut String,
) {
    if !axis.visible {
        return;
    }
    draw_rule(
        axis_baseline(plot, side),
        axis_line_color(theme),
        0.6,
        GridlineDash::Solid,
        out,
    );
    let pos = match side {
        TickSide::Bottom => AxisPos::Bottom,
        TickSide::Left => AxisPos::Left,
        TickSide::Right => AxisPos::Right,
    };
    let format = spec
        .axes
        .iter()
        .find(|axis| axis.pos == pos)
        .and_then(|axis| axis.format.as_deref());
    draw_major_ticks(plot, axis, side, format, theme, out);
    draw_minor_ticks(plot, axis, side, theme, out);
}

fn axis_baseline(plot: PlotArea, side: TickSide) -> ((f32, f32), (f32, f32)) {
    let PlotArea { x, y, w, h } = plot;
    let right = x + w;
    let bottom = y + h;
    match side {
        TickSide::Left => ((x, y), (x, bottom)),
        TickSide::Right => ((right, y), (right, bottom)),
        TickSide::Bottom => ((x, bottom), (right, bottom)),
    }
}

/// Gridline across the plot at `ratio` along the value axis.
fn gridline_segment(plot: PlotArea, side: TickSide, ratio: f32) -> ((f32, f32), (f32, f32)) {
    let PlotArea { x, y, w, h } = plot;
    let right = x + w;
    let bottom = y + h;
    if side == TickSide::Bottom {
        let tx = x + ratio * w;
        ((tx, y), (tx, bottom))
    } else {
        let ty = bottom - ratio * h;
        ((x, ty), (right, ty))
    }
}

fn major_grid_color(axis: ValueAxis, theme: &Theme) -> Color {
    axis.major_grid_color
        .unwrap_or_else(|| axis_grid_color(theme))
}

/// Major gridlines, tick marks and number labels.
fn draw_major_ticks(
    plot: PlotArea,
    axis: ValueAxis,
    side: TickSide,
    format: Option<&str>,
    theme: &Theme,
    out: &mut String,
) {
    let axis_color = axis_line_color(theme);
    let grid_color = major_grid_color(axis, theme);
    let tick = Tick {
        length: 4.0,
        mark: axis.major_tick_mark,
        color: axis_color,
    };
    for value in axis.major_values() {
        let ratio = axis.ratio(value);
        if axis.gridlines {
            draw_rule(
                gridline_segment(plot, side, ratio),
                grid_color,
                axis.major_grid_width_pt,
                axis.major_grid_dash,
                out,
            );
        }
        let anchor = draw_axis_mark(plot, side, ratio, tick, out);
        let text = if let Some(format) = format.filter(|code| !code.eq_ignore_ascii_case("general"))
        {
            fmt_label(value, Some(format))
        } else if axis.percent && format.is_none() {
            format!("{:.0}%", value * 100.0)
        } else {
            format_axis_number(value, axis)
        };
        let (point, alignment) = match side {
            TickSide::Left => (Point::new(anchor.0 - 2.0, anchor.1), "end"),
            TickSide::Right => (Point::new(anchor.0 + 2.0, anchor.1), "start"),
            TickSide::Bottom => (Point::new(anchor.0, anchor.1 + 5.5), "middle"),
        };
        tick_text(point, alignment, &text, axis.font_size_pt, theme, out);
    }
}

/// Minor gridlines and tick marks.
fn draw_minor_ticks(
    plot: PlotArea,
    axis: ValueAxis,
    side: TickSide,
    theme: &Theme,
    out: &mut String,
) {
    let grid_color = axis
        .minor_grid_color
        .unwrap_or_else(|| major_grid_color(axis, theme));
    let tick = Tick {
        length: 2.0,
        mark: axis.minor_tick_mark,
        color: axis_line_color(theme),
    };
    for value in axis.minor_values() {
        let ratio = axis.ratio(value);
        if axis.minor_gridlines {
            draw_rule(
                gridline_segment(plot, side, ratio),
                grid_color,
                axis.minor_grid_width_pt,
                axis.minor_grid_dash,
                out,
            );
        }
        draw_axis_mark(plot, side, ratio, tick, out);
    }
}

/// Length, style and colour of one axis tick mark.
#[derive(Clone, Copy)]
struct Tick {
    length: f32,
    mark: TickMark,
    color: Color,
}

fn draw_axis_mark(
    plot: PlotArea,
    side: TickSide,
    ratio: f32,
    tick: Tick,
    out: &mut String,
) -> (f32, f32) {
    let Tick {
        length,
        mark,
        color,
    } = tick;
    let bottom = plot.y + plot.h;
    let coordinate = bottom - ratio * plot.h;
    let (base, outer, inner) = match side {
        TickSide::Left => (
            (plot.x, coordinate),
            (plot.x - length, coordinate),
            (plot.x + length, coordinate),
        ),
        TickSide::Right => {
            let right = plot.x + plot.w;
            (
                (right, coordinate),
                (right + length, coordinate),
                (right - length, coordinate),
            )
        }
        TickSide::Bottom => {
            let x = plot.x + ratio * plot.w;
            ((x, bottom), (x, bottom + length), (x, bottom - length))
        }
    };
    match mark {
        TickMark::None => {}
        TickMark::Outside => draw_rule((base, outer), color, 0.6, GridlineDash::Solid, out),
        TickMark::Inside => draw_rule((base, inner), color, 0.6, GridlineDash::Solid, out),
        TickMark::Cross => draw_rule((inner, outer), color, 0.6, GridlineDash::Solid, out),
    }
    outer
}

fn draw_rule(
    ((x1, y1), (x2, y2)): ((f32, f32), (f32, f32)),
    color: Color,
    width: f32,
    dash: GridlineDash,
    out: &mut String,
) {
    use std::fmt::Write;
    let dash_attr = match dash {
        GridlineDash::Solid => "",
        GridlineDash::Dashed => " stroke-dasharray=\"4 3\"",
        GridlineDash::Dotted => " stroke-dasharray=\"1.5 2\"",
    };
    let _ = writeln!(
        out,
        "  <line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{width:.2}\"{dash_attr}/>",
        color.to_css()
    );
}

fn format_axis_number(value: f64, axis: ValueAxis) -> String {
    if value == 0.0 || (axis.log_base.is_none() && value.abs() <= axis.major_unit * 1e-10) {
        return "0".into();
    }
    if value.abs() >= 1e8 || value.abs() < 1e-5 {
        return if axis.log_base.is_some() {
            format!("{value:e}")
        } else {
            format!("{value:.3e}")
        };
    }
    let precision = if axis.log_base.is_some() {
        6
    } else {
        (2.0 - axis.major_unit.log10().floor()).clamp(0.0, 8.0) as usize
    };
    let text = format!("{value:.precision$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// Whether the category axis at `pos` is shown (it is unless explicitly hidden).
pub(super) fn category_axis_visible(spec: &ChartSpec, pos: AxisPos) -> bool {
    !spec
        .axes
        .iter()
        .find(|axis| axis.pos == pos)
        .is_some_and(|axis| !axis.visible)
}

/// Category axes have a baseline crossing the value axis at zero, with no tick marks by default.
pub(super) fn draw_category_axis(
    plot: PlotArea,
    pos: AxisPos,
    value_axis: ValueAxis,
    theme: &Theme,
    out: &mut String,
) {
    let fraction = value_axis.ratio(0.0);
    let segment = if pos == AxisPos::Left {
        let x = plot.x + fraction * plot.w;
        ((x, plot.y), (x, plot.y + plot.h))
    } else {
        let y = plot.y + (1.0 - fraction) * plot.h;
        ((plot.x, y), (plot.x + plot.w, y))
    };
    let color = axis_line_color(theme);
    draw_rule(segment, color, 0.6, GridlineDash::Solid, out);
}

/// Number of category slots: the longer of the category list and the longest series.
pub(crate) fn category_count(spec: &ChartSpec) -> usize {
    spec.categories
        .len()
        .max(
            spec.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(1),
        )
        .max(1)
}

/// Contiguous drawn points, with their original category offset.
pub(super) fn finite_runs(values: &[f64]) -> impl Iterator<Item = (usize, &[f64])> {
    let mut offset = 0;
    values
        .split(|value| !value.is_finite())
        .filter_map(move |run| {
            let start = offset;
            offset += run.len() + 1;
            (!run.is_empty()).then_some((start, run))
        })
}

/// Value of a series at a category, treating a missing value as zero.
pub(super) fn value_at(series: &ChartSeries, index: usize) -> f64 {
    series
        .values
        .get(index)
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or_default()
}

/// Totals used to normalize positive and negative segments independently in a percent stack.
pub(super) fn category_totals(spec: &ChartSpec, index: usize) -> [f64; 2] {
    spec.series.iter().fold([0.0; 2], |mut totals, series| {
        let value = value_at(series, index);
        totals[usize::from(value >= 0.0)] += value.abs();
        totals
    })
}

/// How the series of a bar or column chart combine within one category.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stacking {
    Clustered,
    Stacked,
    Percent100,
}

impl Stacking {
    /// Whether series segments are stacked (absolute or 100%).
    pub(super) fn is_stacked(self) -> bool {
        self != Self::Clustered
    }

    pub(super) fn is_percent(self) -> bool {
        self == Self::Percent100
    }
}

/// Baseline and endpoint for a stacked segment, in value-axis units.
pub(super) fn stack_segment(
    value: f64,
    ends: &mut [f64; 2],
    totals: [f64; 2],
    percent: bool,
) -> (f64, f64) {
    let side = usize::from(value >= 0.0);
    let start = ends[side];
    let increment = if percent && totals[side] > 0.0 {
        value / totals[side]
    } else {
        value
    };
    ends[side] += increment;
    (start, ends[side])
}

/// Plot rectangle (x, y, width, height) in SVG user units.
#[derive(Clone, Copy)]
pub(crate) struct PlotArea {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

pub(crate) const TREND_LABEL_TOP: f32 = 8.0;
pub(crate) const TREND_LABEL_STEP: f32 = 12.0;
pub(crate) const TREND_LABEL_RIGHT_INSET: f32 = 2.0;

/// Where a reference line sits (height `y`) and how it looks.
#[derive(Clone, Copy)]
struct RefMark {
    y: f32,
    color: Color,
    dashed: bool,
}

/// Horizontal reference line across the plot.
fn draw_ref_line(plot: PlotArea, mark: RefMark, out: &mut String) {
    let RefMark { y, color, dashed } = mark;
    let dash = if dashed {
        " stroke-dasharray=\"4,3\""
    } else {
        ""
    };
    out.push_str(&format!(
        "  <line x1=\"{:.2}\" y1=\"{y:.2}\" x2=\"{:.2}\" y2=\"{y:.2}\" stroke=\"{}\" stroke-width=\"1.2\"{dash}/>\n",
        plot.x,
        plot.x + plot.w,
        color.to_css()
    ));
}

/// Label of a reference line just above its right endpoint.
fn draw_ref_line_label(
    span: PlotArea,
    mark: RefMark,
    label: &str,
    size: f32,
    theme: &Theme,
    out: &mut String,
) {
    let right = span.x + span.w;
    let x = right - 2.0;
    let y = (mark.y - 3.0).max(span.y + size - 0.5);
    out.push_str(&format!(
        "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"end\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>\n",
        xml_escape(&theme.body_font),
        mark.color.to_css(),
        xml_escape(label)
    ));
}

pub(super) fn category_label_interval(spec: &ChartSpec, axis: AxisPos) -> Option<usize> {
    spec.axes
        .iter()
        .find(|a| a.pos == axis)?
        .label_interval
        .filter(|n| *n > 0)
        .map(|n| n as usize)
}

pub(super) fn draw_ref_lines_svg(
    spec: &ChartSpec,
    plot: PlotArea,
    axis: ValueAxis,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    // Category series run from the first category centre to the last.
    let span = if matches!(
        spec.kind,
        presentlib_ir::ChartKind::Scatter
            | presentlib_ir::ChartKind::Area
            | presentlib_ir::ChartKind::StackedArea
    ) {
        plot
    } else {
        let inset = plot.w / (2.0 * category_count(spec) as f32);
        PlotArea {
            x: plot.x + inset,
            w: plot.w - 2.0 * inset,
            ..plot
        }
    };
    for rl in &spec.ref_lines {
        if rl.axis != AxisPos::Left {
            continue;
        }
        let mark = RefMark {
            y: plot.y + plot.h - axis.ratio(rl.value) * plot.h,
            color: rl
                .color
                .as_deref()
                .and_then(|c| theme.resolve_color(c))
                .unwrap_or(Color::DEFAULT_MUTED),
            dashed: rl.dashed,
        };
        draw_ref_line(span, mark, out);
        if let Some(lbl) = &rl.label {
            if spec.kind == presentlib_ir::ChartKind::Scatter {
                draw_ref_line_label(span, mark, lbl, rl.label_size(), theme, out);
            } else {
                text.draw_chart_label(
                    lbl,
                    Point::new(span.x + span.w, mark.y - rl.label_size() - 2.0),
                    LabelAnchor::Above,
                    frame,
                    (mark.color, rl.label_size()),
                    out,
                );
            }
        }
    }
}

pub(super) fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// The number format of series `s` data labels, as written to the `.pptx`: the series' own `format`,
/// else the chart-wide one.
pub(super) fn label_format<'a>(spec: &'a ChartSpec, s: &'a ChartSeries) -> Option<&'a str> {
    s.format.as_deref().or(spec.data_labels.format.as_deref())
}

pub(crate) fn series_label_color(
    spec: &ChartSpec,
    series: &ChartSeries,
    theme: &Theme,
) -> Option<Color> {
    series
        .label_color
        .as_deref()
        .or(spec.data_labels.color.as_deref())
        .and_then(|color| theme.resolve_color(color))
}

/// A data label for `v` drawn with the Excel number format `format`, as PowerPoint shows it. The
/// first section of the code is used: fixed (`0.0`) and optional (`0.0#`) decimals, thousands
/// separators (`#,##0`), scaling commas (`#,##0,`), percent (`0%`), quoted or escaped literals
/// (`"$"0.0"B"`) and bracketed colours, which are skipped. A missing, `General` or unrecognised code
/// falls back to [`fmt_num`].
pub(crate) fn fmt_label(v: f64, format: Option<&str>) -> String {
    let Some(code) = format
        .map(str::trim)
        .filter(|c| !c.is_empty() && !c.eq_ignore_ascii_case("general"))
    else {
        return fmt_num(v);
    };
    let mut sections = code.split(';');
    let positive = sections.next().unwrap_or(code);
    let negative = sections.next().filter(|section| !section.trim().is_empty());
    let section = if v < 0.0 {
        negative.unwrap_or(positive)
    } else {
        positive
    };
    if let Some(label) = scientific_label(v, section) {
        return label;
    }
    let (mut prefix, mut suffix, mut pattern) = (String::new(), String::new(), String::new());
    let mut percent = false;
    let mut chars = section.chars();
    while let Some(ch) = chars.next() {
        let literal = match ch {
            '"' => Some(chars.by_ref().take_while(|&c| c != '"').collect::<String>()),
            '\\' => chars.next().map(String::from),
            '[' => {
                chars.by_ref().take_while(|&c| c != ']').for_each(drop);
                None
            }
            '_' | '*' => {
                chars.next();
                None
            }
            '0' | '#' | '?' | '.' | ',' if suffix.is_empty() => {
                pattern.push(ch);
                None
            }
            '%' => {
                percent = true;
                Some("%".to_string())
            }
            c => Some(c.to_string()),
        };
        if let Some(text) = literal {
            if pattern.is_empty() {
                prefix.push_str(&text);
            } else {
                suffix.push_str(&text);
            }
        }
    }
    if !pattern.contains(['0', '#', '?']) {
        return literal_number_format(section).unwrap_or_else(|| fmt_num(v));
    }
    // Commas after the last digit placeholder divide by 1,000 each; others group thousands.
    let scaling = pattern.chars().rev().take_while(|&c| c == ',').count();
    let digits_pattern = pattern.trim_end_matches(',');
    let (int_part, frac_part) = digits_pattern
        .split_once('.')
        .unwrap_or((digits_pattern, ""));
    let required = frac_part.chars().filter(|&c| c == '0').count();
    let optional = frac_part
        .chars()
        .filter(|&c| matches!(c, '#' | '?'))
        .count();
    let grouping = int_part.trim_end_matches(',').contains(',');
    let mut value = v / 1000f64.powi(scaling as i32);
    if percent {
        value *= 100.0;
    }
    let decimals = required + optional;
    let factor = 10.0_f64.powi(decimals as i32);
    let rounded = value.abs() * factor;
    let display = if rounded.is_finite() && factor.is_finite() {
        rounded.round() / factor
    } else {
        value.abs()
    };
    let mut digits = format!("{display:.decimals$}");
    if optional > 0 {
        let keep = digits
            .find('.')
            .map_or(digits.len(), |dot| dot + 1 + required);
        while digits.len() > keep && digits.ends_with('0') {
            digits.pop();
        }
        if digits.ends_with('.') {
            digits.pop();
        }
    }
    if grouping {
        digits = group_thousands(&digits);
    }
    let required_integer = int_part.bytes().filter(|&digit| digit == b'0').count();
    let integer_width = digits
        .split('.')
        .next()
        .unwrap_or_default()
        .bytes()
        .filter(u8::is_ascii_digit)
        .count();
    if required_integer > integer_width {
        digits.insert_str(0, &"0".repeat(required_integer - integer_width));
    }
    let sign =
        if value < 0.0 && negative.is_none() && digits.chars().any(|c| matches!(c, '1'..='9')) {
            "-"
        } else {
            ""
        };
    format!("{sign}{prefix}{digits}{suffix}")
}

pub(crate) fn literal_number_format(code: &str) -> Option<String> {
    let mut literal = String::new();
    let mut chars = code.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                while chars.peek().is_some_and(|&next| next != '"') {
                    literal.push(chars.next()?);
                }
                chars.next()?;
            }
            '\\' => literal.push(chars.next()?),
            ch if ch.is_ascii_whitespace() => literal.push(ch),
            _ => return None,
        }
    }
    (!literal.is_empty()).then_some(literal)
}

fn scientific_label(value: f64, code: &str) -> Option<String> {
    let (mantissa, exponent) = code.trim().split_once(['E', 'e'])?;
    let (sign, digits) = exponent.split_at_checked(1)?;
    let decimals = if mantissa == "0" {
        0
    } else {
        let fraction = mantissa.strip_prefix("0.")?;
        if !fraction.bytes().all(|digit| digit == b'0') || fraction.len() > 15 {
            return None;
        }
        fraction.len()
    };
    if !matches!(sign, "+" | "-")
        || digits.is_empty()
        || digits.len() > 8
        || !digits.bytes().all(|digit| digit == b'0')
    {
        return None;
    }
    let scientific = format!("{value:.decimals$e}");
    let (mantissa, exponent) = scientific.split_once('e')?;
    let exponent = exponent.parse::<i32>().ok()?;
    let sign = if exponent < 0 {
        "-"
    } else if sign == "+" {
        "+"
    } else {
        ""
    };
    let exponent = exponent.unsigned_abs();
    let width = digits.len();
    Some(format!("{mantissa}E{sign}{exponent:0width$}"))
}

/// Insert a comma between each group of three integer digits.
fn group_thousands(digits: &str) -> String {
    let (int, frac) = digits
        .split_once('.')
        .map_or((digits, None), |(i, f)| (i, Some(f)));
    let mut out = String::with_capacity(digits.len() + int.len() / 3);
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// Plot geometry and value axes (primary, secondary) trendlines are drawn against.
#[derive(Clone, Copy)]
pub(super) struct TrendScale {
    pub(super) plot: PlotArea,
    pub(super) cats: usize,
    pub(super) axes: [ValueAxis; 2],
}

pub(super) fn draw_trendlines_svg(
    spec: &ChartSpec,
    scale: TrendScale,
    theme: &Theme,
    out: &mut String,
) {
    draw_trendlines(spec, scale, None, theme, out);
}

pub(super) fn draw_trendlines(
    spec: &ChartSpec,
    scale: TrendScale,
    x_axis: Option<ValueAxis>,
    theme: &Theme,
    out: &mut String,
) {
    let TrendScale { plot, cats, axes } = scale;
    let mut label_y = plot.y + TREND_LABEL_TOP;
    for (s_idx, s) in spec.series.iter().enumerate() {
        if s.trendlines.is_empty() {
            continue;
        }
        let s_clr = series_color(spec, theme, s, s_idx);
        let axis = axes[usize::from(s.secondary_axis)];
        let x = x_axis.map(|_| {
            (0..s.values.len())
                .map(|i| crate::axis::xy_point_x(s, i))
                .collect::<Vec<_>>()
        });
        for tl in &s.trendlines {
            let pts = match x.as_deref() {
                Some(x) => crate::math::fitted_points(&s.values, Some(x), tl.kind),
                None => trendline_points(&s.values, tl.kind),
            };
            if pts.len() < 2 {
                continue;
            }
            let clr = tl
                .color
                .as_deref()
                .and_then(|c| theme.resolve_color(c))
                .unwrap_or(s_clr);
            let dash = if tl.dashed {
                " stroke-dasharray=\"5,3\""
            } else {
                ""
            };
            let poly: String = pts
                .iter()
                .map(|&(idx, val)| {
                    let ratio =
                        x_axis.map_or(((idx + 0.5) / cats as f64) as f32, |axis| axis.ratio(idx));
                    let ratio = if x_axis.is_none() && spec.rtl {
                        1.0 - ratio
                    } else {
                        ratio
                    };
                    let cx = plot.x + ratio * plot.w;
                    let cy = plot.y + plot.h - axis.ratio(val) * plot.h;
                    format!("{cx:.2},{cy:.2}")
                })
                .collect::<Vec<_>>()
                .join(" ");
            out.push_str(&format!(
                "  <polyline points=\"{poly}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\"{dash}/>\n",
                clr.to_css()
            ));
            if tl.display_r2
                && let Some(value) = crate::math::trendline_r2(&s.values, x.as_deref(), tl.kind)
            {
                let label = if let Some(name) = &tl.label {
                    format!("{name} · R² = {value:.4}")
                } else {
                    format!("R² = {value:.4}")
                };
                tick_text(
                    Point::new(plot.x + plot.w - TREND_LABEL_RIGHT_INSET, label_y),
                    "end",
                    &label,
                    axis.font_size_pt,
                    theme,
                    out,
                );
                label_y += TREND_LABEL_STEP;
            }
        }
    }
}

pub(super) fn open_mark(out: &mut String, enabled: bool, series: usize, category: Option<usize>) {
    use std::fmt::Write;
    if enabled {
        let _ = write!(out, "<g data-pl-series=\"{series}\"");
        if let Some(category) = category {
            let _ = write!(out, " data-pl-category=\"{category}\"");
        }
        out.push('>');
    }
}

pub(super) fn close_mark(out: &mut String, enabled: bool) {
    if enabled {
        out.push_str("</g>");
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_label;

    #[test]
    fn label_formats_follow_the_number_format_code() {
        assert_eq!(fmt_label(37.0, None), "37");
        assert_eq!(fmt_label(2.5, Some("0")), "3");
        assert_eq!(fmt_label(-180.5, Some("#,##0")), "-181");
        assert_eq!(fmt_label(37.0, Some("General")), "37");
        assert_eq!(fmt_label(37.0, Some("0.0")), "37.0");
        assert_eq!(fmt_label(254.098, Some("0.0")), "254.1");
        assert_eq!(fmt_label(2.5, Some("0.0#")), "2.5");
        assert_eq!(fmt_label(2.567, Some("0.0#")), "2.57");
        assert_eq!(fmt_label(478834.0, Some("#,##0")), "478,834");
        assert_eq!(fmt_label(478834.0, Some("#,##0.0,")), "478.8");
        assert_eq!(fmt_label(0.488, Some("0.0%")), "48.8%");
        assert_eq!(fmt_label(132.2, Some("\"$\"0.0\"B\"")), "$132.2B");
        assert_eq!(fmt_label(-0.1, Some("0.0;(0.0)")), "(0.1)");
        assert_eq!(fmt_label(-0.01, Some("0.0")), "0.0");
        assert_eq!(fmt_label(12.0, Some("[Blue]0")), "12");
        assert_eq!(fmt_label(12.0, Some("@")), "12");
    }
}
