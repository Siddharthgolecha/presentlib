use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, AxisScale, ChartAxis, ChartSeries, ChartSpec, Color, Theme};

use crate::math::{map_axis_ratio, trendline_points};
use crate::series_color;

/// Outer bounds of a chart in SVG user units.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

/// Space reserved for one axis title.
const TITLE_ROOM: f32 = 12.0;
/// Font size of axis numbers and data labels.
const SMALL_FONT: f32 = 8.5;

fn axis_with_title(spec: &ChartSpec, pos: AxisPos) -> Option<&ChartAxis> {
    spec.axes
        .iter()
        .find(|a| a.pos == pos && a.visible && a.title.is_some())
}

fn title_room(spec: &ChartSpec, pos: AxisPos, with_titles: bool) -> f32 {
    if with_titles && axis_with_title(spec, pos).is_some() {
        TITLE_ROOM
    } else {
        0.0
    }
}

/// Plot rectangle `(x, y, width, height)` inside `frame`, leaving room for axis numbers, a
/// secondary axis and (when `with_titles`) the axis titles.
pub(super) fn plot_rect(frame: Frame, spec: &ChartSpec, with_titles: bool) -> (f32, f32, f32, f32) {
    let secondary = spec.series.iter().any(|s| s.secondary_axis);
    let pad_l = 30.0 + title_room(spec, AxisPos::Left, with_titles);
    let pad_r =
        (if secondary { 34.0 } else { 12.0 }) + title_room(spec, AxisPos::Right, with_titles);
    let pad_t = 12.0 + title_room(spec, AxisPos::Top, with_titles);
    let pad_b = 22.0 + title_room(spec, AxisPos::Bottom, with_titles);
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
        let transform = rotate
            .map(|deg| format!(" transform=\"rotate({deg} {x:.2} {y:.2})\""))
            .unwrap_or_default();
        out.push_str(&format!(
            "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\"{transform} font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(title)
        ));
    }
}

/// Whether the data label of point `idx` of series `s` is shown, as in the `.pptx`: explicit
/// label points win, otherwise the series (or chart-wide) setting applies.
pub(super) fn label_visible(spec: &ChartSpec, s: &ChartSeries, idx: usize) -> bool {
    if s.label_points.is_empty() {
        s.show_values.unwrap_or(spec.data_labels.visible)
    } else {
        s.label_points.contains(&idx)
    }
}

/// A position in SVG user units.
#[derive(Clone, Copy)]
pub(super) struct Point {
    pub(super) x: f32,
    pub(super) y: f32,
}

impl Point {
    pub(super) fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// A small data label centred on `at`.
pub(super) fn value_label(at: Point, v: f32, color: Color, theme: &Theme, out: &mut String) {
    let Point { x, y } = at;
    out.push_str(&format!(
        "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{SMALL_FONT}\" fill=\"{}\">{}</text>\n",
        xml_escape(&theme.body_font),
        color.to_css(),
        fmt_num(v)
    ));
}

/// Where the numbers of a value axis sit.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum TickSide {
    Left,
    Right,
    Bottom,
}

/// Relative slack letting a log tick that equals the axis maximum survive `f32` rounding error
/// from repeated multiplication by the base.
const LOG_TICK_MAX_TOLERANCE: f32 = 1.0001;
/// Most ticks a log axis is labelled with, so a wide range cannot crowd the axis.
const MAX_LOG_TICKS: usize = 12;

/// `(position ratio, value)` pairs along a value axis.
///
/// Linear axes are labelled at every quarter (every half when `crowded`); log axes at each power
/// of the base between the axis minimum and maximum.
fn value_ticks(
    min_val: f32,
    max_val: f32,
    axis: Option<&ChartAxis>,
    crowded: bool,
) -> Vec<(f32, f32)> {
    if let Some(ax) = axis
        && ax.scale == AxisScale::Log
    {
        let base = ax.log_base.unwrap_or(10.0).max(1.01);
        let min_v = ax.min.unwrap_or(1.0).max(1e-4);
        let max_v = ax.max.unwrap_or(max_val).max(min_v * base);
        let mut ticks = Vec::new();
        let mut v = min_v;
        while v <= max_v * LOG_TICK_MAX_TOLERANCE && ticks.len() < MAX_LOG_TICKS {
            ticks.push((map_axis_ratio(v, max_val, axis), v));
            v *= base;
        }
        if ticks.len() >= 2 {
            return ticks;
        }
    }
    let steps: &[f32] = if crowded {
        &[0.0, 0.5, 1.0]
    } else {
        &[0.0, 0.25, 0.5, 0.75, 1.0]
    };
    steps
        .iter()
        .map(|r| (*r, min_val + (max_val - min_val) * r))
        .collect()
}

/// One axis number, placed beside the axis.
pub(super) fn tick_text(at: Point, anchor: &str, text: &str, theme: &Theme, out: &mut String) {
    let Point { x, y } = at;
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    out.push_str(&format!(
        "  <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{SMALL_FONT}\" fill=\"{}\">{text}</text>\n",
        xml_escape(&theme.body_font),
        muted.to_css(),
    ));
}

/// A value axis to label: its maximum, definition and the side its numbers sit on.
#[derive(Clone, Copy)]
pub(super) struct TickAxis<'a> {
    pub(super) max_val: f32,
    pub(super) axis: Option<&'a ChartAxis>,
    pub(super) side: TickSide,
}

/// Numbers along a value axis. `percent` labels the scale as 0..100%; a hidden axis draws none.
pub(super) fn draw_value_ticks(
    plot: PlotArea,
    ticks: TickAxis<'_>,
    percent: bool,
    theme: &Theme,
    out: &mut String,
) {
    draw_value_ticks_from(plot, ticks, 0.0, percent, theme, out);
}

pub(super) fn draw_value_ticks_from(
    plot: PlotArea,
    ticks: TickAxis<'_>,
    min_val: f32,
    percent: bool,
    theme: &Theme,
    out: &mut String,
) {
    let TickAxis {
        max_val,
        axis,
        side,
    } = ticks;
    if axis.is_some_and(|a| !a.visible) {
        return;
    }
    let PlotArea { x, y, w, h } = plot;
    let extent = if side == TickSide::Bottom { w } else { h };
    for (ratio, value) in value_ticks(min_val, max_val, axis, extent / 4.0 < 11.0) {
        let text = if percent {
            format!("{}%", fmt_num(value * 100.0))
        } else {
            fmt_num(value)
        };
        let (tx, ty, anchor) = match side {
            TickSide::Left => (x - 4.0, y + h - ratio * h, "end"),
            TickSide::Right => (x + w + 4.0, y + h - ratio * h, "start"),
            TickSide::Bottom => (x + ratio * w, y + h + 9.0, "middle"),
        };
        tick_text(Point::new(tx, ty), anchor, &text, theme, out);
    }
}

/// Number of category slots: the longer of the category list and the longest series.
pub(super) fn category_count(spec: &ChartSpec) -> usize {
    spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    )
}

/// Value of series `s` at category `idx`, with missing and negative values read as zero.
pub(super) fn value_at(s: &ChartSeries, idx: usize) -> f32 {
    s.values.get(idx).copied().unwrap_or(0.0).max(0.0)
}

pub(super) fn error_amount(s: &ChartSeries, idx: usize) -> (f32, f32) {
    use presentlib_ir::ErrorBarKind;
    match s.error_bars.as_ref().map(|bars| &bars.kind) {
        Some(ErrorBarKind::Fixed { value }) => (*value, *value),
        Some(ErrorBarKind::Percentage { value }) => {
            let amount = s.values.get(idx).copied().unwrap_or_default().abs() * value / 100.0;
            (amount, amount)
        }
        Some(ErrorBarKind::Custom { plus, minus }) => (
            plus.get(idx).copied().unwrap_or_default(),
            minus.get(idx).copied().unwrap_or_default(),
        ),
        None => (0.0, 0.0),
    }
}

/// Sum of all series values at category `idx`.
pub(super) fn category_sum(spec: &ChartSpec, idx: usize) -> f32 {
    spec.series.iter().map(|s| value_at(s, idx)).sum::<f32>()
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

/// Axis maximum shared by the bar and column renderers.
///
/// 100%-stacked charts always span `0..1`; stacked charts use the tallest stack; clustered charts
/// use the largest single value. The result is at least 1.
pub(super) fn bar_axis_max(spec: &ChartSpec, cats: usize, stacking: Stacking) -> f32 {
    match stacking {
        Stacking::Percent100 => 1.0,
        Stacking::Stacked => (0..cats)
            .map(|c| category_sum(spec, c))
            .fold(0.0f32, f32::max)
            .max(1.0),
        Stacking::Clustered => spec
            .series
            .iter()
            .flat_map(|s| {
                s.values.iter().enumerate().map(|(i, v)| {
                    let (plus, _) = error_amount(s, i);
                    *v + plus
                })
            })
            .fold(0.0f32, f32::max)
            .max(1.0),
    }
}

pub(super) fn draw_grid_and_baseline(plot: PlotArea, theme: &Theme, out: &mut String) {
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = plot;
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    for step in 1..=3 {
        let gy = py + ph * (step as f32 / 4.0);
        out.push_str(&format!(
            "  <line x1=\"{px:.2}\" y1=\"{gy:.2}\" x2=\"{:.2}\" y2=\"{gy:.2}\" stroke=\"{}\" stroke-width=\"0.6\" opacity=\"0.6\"/>\n",
            px + pw,
            border.to_css()
        ));
    }
    out.push_str(&format!(
        "  <line x1=\"{px:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"1\"/>\n",
        py + ph,
        px + pw,
        py + ph,
        border.to_css()
    ));
}

/// Plot rectangle (x, y, width, height) in SVG user units.
#[derive(Clone, Copy)]
pub(super) struct PlotArea {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) w: f32,
    pub(super) h: f32,
}

/// Horizontal reference line at height `ry` across the plot, in colour `color`.
fn draw_ref_line(plot: PlotArea, ry: f32, color: Color, dashed: bool, out: &mut String) {
    let dash = if dashed {
        " stroke-dasharray=\"4,3\""
    } else {
        ""
    };
    out.push_str(&format!(
        "  <line x1=\"{:.2}\" y1=\"{ry:.2}\" x2=\"{:.2}\" y2=\"{ry:.2}\" stroke=\"{}\" stroke-width=\"1.2\"{dash}/>\n",
        plot.x,
        plot.x + plot.w,
        color.to_css()
    ));
}

/// Label of the reference line at height `ry`, right-aligned just above the line.
fn draw_ref_line_label(
    plot: PlotArea,
    ry: f32,
    label: &str,
    color: Color,
    theme: &Theme,
    out: &mut String,
) {
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
        plot.x + plot.w - 2.0,
        (ry - 3.0).max(plot.y + 8.0),
        xml_escape(&theme.body_font),
        color.to_css(),
        xml_escape(label)
    ));
}

pub(super) fn draw_ref_lines_svg(
    spec: &ChartSpec,
    plot: PlotArea,
    max_val: f32,
    theme: &Theme,
    out: &mut String,
) {
    let y_ax = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    for rl in &spec.ref_lines {
        if rl.axis != AxisPos::Left {
            continue;
        }
        let ry = plot.y + plot.h - map_axis_ratio(rl.value, max_val, y_ax) * plot.h;
        let clr = rl
            .color
            .as_deref()
            .and_then(|c| theme.resolve_color(c))
            .unwrap_or(Color::DEFAULT_MUTED);
        draw_ref_line(plot, ry, clr, rl.dashed, out);
        if let Some(lbl) = &rl.label {
            draw_ref_line_label(plot, ry, lbl, clr, theme, out);
        }
    }
}

pub(super) fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

/// Value-axis maxima of the left and right (secondary) axes.
#[derive(Clone, Copy)]
pub(super) struct SideMaxes {
    pub(super) left: f32,
    pub(super) right: f32,
}

impl SideMaxes {
    /// Both sides share the maximum `max`.
    pub(super) fn shared(max: f32) -> Self {
        Self {
            left: max,
            right: max,
        }
    }
}

pub(super) fn draw_trendlines_svg(
    spec: &ChartSpec,
    plot: PlotArea,
    cats: usize,
    maxes: SideMaxes,
    theme: &Theme,
    out: &mut String,
) {
    let SideMaxes {
        left: max_left,
        right: max_right,
    } = maxes;
    let y_left = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    let y_right = spec.axes.iter().find(|a| a.pos == AxisPos::Right);
    for (s_idx, s) in spec.series.iter().enumerate() {
        if s.trendlines.is_empty() {
            continue;
        }
        let s_clr = series_color(spec, theme, s, s_idx);
        let (mval, yax) = if s.secondary_axis {
            (max_right, y_right)
        } else {
            (max_left, y_left)
        };
        for tl in &s.trendlines {
            let pts = trendline_points(&s.values, tl.kind);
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
                    let cx = plot.x + ((idx + 0.5) / cats as f32) * plot.w;
                    let cy = plot.y + plot.h - map_axis_ratio(val, mval, yax) * plot.h;
                    format!("{cx:.2},{cy:.2}")
                })
                .collect::<Vec<_>>()
                .join(" ");
            out.push_str(&format!(
                "  <polyline points=\"{poly}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.6\"{dash}/>\n",
                clr.to_css()
            ));
        }
    }
}
