use super::common::{
    Frame, PlotArea, Point, TickSide, TrendScale, category_axis_visible, category_count,
    draw_axis_titles, draw_category_axis, draw_ref_lines_svg, draw_trendlines_svg, draw_value_axis,
    fmt_label, label_format, label_visible, plot_rect, value_label,
};
use super::error_bars::ErrorBars;
use super::text::{ChartText, LabelAnchor};
use crate::axis::ValueAxis;
use crate::{contrasting_text, series_color};
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, LineLabelPosition, MarkerStyle};

/// Plot geometry and value scale shared by every series of a line/area chart.
struct LineScale {
    plot: PlotArea,
    cats: usize,
    rtl: bool,
    area: bool,
    frame: Frame,
    axis: ValueAxis,
}

impl LineScale {
    /// Horizontal centre of category `i`.
    fn x(&self, i: usize) -> f32 {
        let ratio = if self.area && self.cats > 1 {
            i as f32 / (self.cats - 1) as f32
        } else {
            (i as f32 + 0.5) / self.cats as f32
        };
        self.plot.x + (if self.rtl { 1.0 - ratio } else { ratio }) * self.plot.w
    }

    /// Vertical position of value `v`.
    fn value_y(&self, v: f64) -> f32 {
        self.plot.y + self.plot.h - self.axis.ratio(v) * self.plot.h
    }
}

pub(super) fn render_line_area(
    spec: &ChartSpec,
    frame: Frame,
    outer: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let (px, py, pw, ph) = plot_rect(frame, outer, spec, true);
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let cats = category_count(spec);
    let stacked = spec.kind == ChartKind::StackedArea;
    let axis_pos = crate::axis::primary_vertical_axis(spec);
    let axis = ValueAxis::resolve_with_theme(spec, axis_pos, Some(theme));
    let scale = LineScale {
        plot,
        cats,
        rtl: spec.rtl,
        area: matches!(spec.kind, ChartKind::Area | ChartKind::StackedArea),
        frame,
        axis,
    };
    draw_value_axis(spec, plot, axis, TickSide::vertical(axis_pos), theme, out);
    let show_categories = category_axis_visible(spec, AxisPos::Bottom);
    if show_categories {
        draw_category_axis(plot, AxisPos::Bottom, axis, theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    let mut errors = ErrorBars::new(theme, frame.addressable, false);
    if stacked {
        draw_stacked_areas(spec, &scale, text, out, &mut errors);
    } else {
        for s_idx in 0..spec.series.len() {
            draw_series(spec, &scale, s_idx, text, out, &mut errors);
        }
    }
    let trend_scale = TrendScale {
        plot,
        cats: scale.cats,
        axes: [axis; 2],
    };
    draw_trendlines_svg(spec, trend_scale, theme, out);
    draw_ref_lines_svg(spec, plot, axis, outer, text, out);
    if show_categories {
        draw_category_labels(spec, &scale, frame, text, out);
    }
    errors.append(out);
}

fn draw_stacked_areas(
    spec: &ChartSpec,
    scale: &LineScale,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    use std::fmt::Write;

    let mut totals = vec![[0.0f64; 2]; scale.cats];
    for (s_idx, series) in spec.series.iter().enumerate() {
        let mut band = Vec::with_capacity(scale.cats);
        for (i, totals) in totals.iter_mut().enumerate() {
            let Some(value) = series
                .values
                .get(i)
                .copied()
                .filter(|value| value.is_finite())
            else {
                band.push(None);
                continue;
            };
            let total = &mut totals[usize::from(value >= 0.0)];
            let base = scale.value_y(*total);
            *total += value;
            errors.point((s_idx, series), i, scale.x(i), *total, 1.0, |v| {
                scale.value_y(v)
            });
            band.push(Some((scale.x(i), base, scale.value_y(*total))));
        }
        let color = series_color(spec, text.theme, series, s_idx);
        super::common::open_mark(out, scale.frame.addressable, s_idx, None);
        for run in band.split(Option::is_none).filter(|run| !run.is_empty()) {
            out.push_str("  <polygon points=\"");
            for &(x, _, top) in run.iter().flatten() {
                let _ = write!(out, "{x:.2},{top:.2} ");
            }
            for &(x, base, _) in run.iter().rev().flatten() {
                let _ = write!(out, "{x:.2},{base:.2} ");
            }
            let _ = writeln!(out, "\" fill=\"{}\"/>", color.to_css());
        }
        super::common::close_mark(out, scale.frame.addressable);
        for (i, (&value, coords)) in series.values.iter().zip(band).enumerate() {
            let Some((x, base, top)) = coords else {
                continue;
            };
            super::common::open_mark(out, scale.frame.addressable, s_idx, Some(i));
            if label_visible(spec, series, i) {
                value_label(
                    Point::new(x, (base + top) * 0.5),
                    value,
                    label_format(spec, series),
                    super::common::series_label_color(spec, series, text.theme)
                        .unwrap_or_else(|| contrasting_text(color)),
                    scale.frame,
                    text,
                    out,
                );
            }
            super::common::close_mark(out, scale.frame.addressable);
        }
    }
}

/// One series: optional area fill, the line, point markers and value labels.
fn draw_series(
    spec: &ChartSpec,
    scale: &LineScale,
    s_idx: usize,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    let s = &spec.series[s_idx];
    let clr = series_color(spec, text.theme, s, s_idx);
    super::common::open_mark(out, scale.frame.addressable, s_idx, None);
    for (start, run) in super::common::finite_runs(&s.values) {
        if s.smooth && spec.kind == ChartKind::Line {
            super::common::draw_smoothed_line(
                run.iter()
                    .enumerate()
                    .map(|(i, &v)| Point::new(scale.x(start + i), scale.value_y(v))),
                clr,
                out,
            );
            continue;
        }
        let mut pts = String::new();
        for (i, &v) in run.iter().enumerate() {
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                scale.x(start + i),
                scale.value_y(v)
            ));
        }
        if scale.area {
            draw_area_fill(scale, start, run.len(), &pts, clr, out);
        } else {
            out.push_str(&format!(
                "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>\n",
                clr.to_css()
            ));
        }
    }
    super::common::close_mark(out, scale.frame.addressable);
    let text_clr = super::common::series_label_color(spec, s, text.theme)
        .or_else(|| text.theme.resolve_color("text"))
        .unwrap_or(Color::DEFAULT_TEXT);
    let marker = s.marker.unwrap_or(MarkerStyle::Circle);
    for (i, &v) in s.values.iter().enumerate().filter(|(_, v)| v.is_finite()) {
        super::common::open_mark(out, scale.frame.addressable, s_idx, Some(i));
        let at = Point::new(scale.x(i), scale.value_y(v));
        errors.point((s_idx, s), i, at.x, v, 1.0, |v| scale.value_y(v));
        if !scale.area {
            draw_marker(marker, at, clr, 3.0, out);
        }
        if label_visible(spec, s, i) {
            if scale.area {
                value_label(
                    Point::new(at.x, (at.y + scale.value_y(0.0)) * 0.5),
                    v,
                    label_format(spec, s),
                    text_clr,
                    scale.frame,
                    text,
                    out,
                );
            } else {
                let label_origin =
                    if scale.rtl && spec.line_label_position == Some(LineLabelPosition::Above) {
                        // PowerPoint leaves extra clearance above RTL line points.
                        Point::new(at.x, at.y - 9.0)
                    } else {
                        at
                    };
                draw_point_label(
                    &fmt_label(v, label_format(spec, s)),
                    label_origin,
                    spec.line_label_position,
                    scale.frame,
                    text_clr,
                    text,
                    out,
                );
            }
        }
        super::common::close_mark(out, scale.frame.addressable);
    }
}

pub(super) fn draw_point_label(
    value: &str,
    at: Point,
    position: Option<LineLabelPosition>,
    frame: Frame,
    color: Color,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let (x, y, anchor) = match position {
        Some(LineLabelPosition::Above) => (at.x, at.y - 9.0, LabelAnchor::Middle),
        Some(LineLabelPosition::Below) => (at.x, at.y + 9.0, LabelAnchor::Middle),
        Some(LineLabelPosition::Left) => (at.x - 5.0, at.y, LabelAnchor::Right),
        Some(LineLabelPosition::Right) => (at.x + 5.0, at.y, LabelAnchor::Left),
        None => (at.x + 8.0, at.y, LabelAnchor::Left),
    };
    text.draw_data_label(value, Point::new(x, y), anchor, frame, color, out);
}

/// Fill between the line through `pts` and the zero baseline.
fn draw_area_fill(
    scale: &LineScale,
    start: usize,
    count: usize,
    pts: &str,
    clr: Color,
    out: &mut String,
) {
    let first_x = scale.x(start);
    let last_x = scale.x(start + count - 1);
    out.push_str(&format!(
        "  <polygon points=\"{first_x:.2},{:.2} {pts}{last_x:.2},{:.2}\" fill=\"{}\"/>\n",
        scale.value_y(0.0),
        scale.value_y(0.0),
        clr.to_css()
    ));
}

/// The marker shape of one data point.
pub(super) fn draw_marker(
    marker: MarkerStyle,
    at: Point,
    clr: Color,
    radius: f32,
    out: &mut String,
) {
    let Point { x: cx, y: cy } = at;
    let tip = radius + 0.5;
    match marker {
        MarkerStyle::None => {}
        MarkerStyle::Square => {
            out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
                cx - radius,
                cy - radius,
                radius * 2.0,
                radius * 2.0,
                clr.to_css()
            ));
        }
        MarkerStyle::Diamond => {
            out.push_str(&format!(
                "  <polygon points=\"{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}\" fill=\"{}\"/>\n",
                cy - tip,
                cx + tip,
                cy + tip,
                cx - tip,
                clr.to_css()
            ));
        }
        MarkerStyle::Triangle => {
            out.push_str(&format!(
                "  <polygon points=\"{cx:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\"/>\n",
                cy - tip,
                cx + tip,
                cy + radius,
                cx - tip,
                cy + radius,
                clr.to_css()
            ));
        }
        MarkerStyle::Circle | MarkerStyle::Auto => {
            out.push_str(&format!(
                "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{radius}\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
        }
    }
}

fn draw_category_labels(
    spec: &ChartSpec,
    scale: &LineScale,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let ticks: Vec<_> = spec
        .categories
        .iter()
        .enumerate()
        .map(|(i, label)| (scale.x(i), label.as_str()))
        .collect();
    text.draw_horizontal_ticks(
        &ticks,
        (frame.x, frame.x + frame.width),
        scale.plot.y + scale.plot.h + 14.0,
        super::common::category_label_interval(spec, AxisPos::Bottom),
        true,
        out,
    );
}
