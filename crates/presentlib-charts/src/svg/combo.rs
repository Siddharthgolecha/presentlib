use super::text::ChartText;
use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartSeries, ChartSpec, Color, SeriesKind, Theme};

use super::common::{
    Frame, PlotArea, Point, TickSide, TrendScale, category_axis_visible, category_count,
    draw_axis_titles, draw_category_axis, draw_ref_lines_svg, draw_trendlines_svg, draw_value_axis,
    fmt_label, label_format, label_visible, plot_rect, value_label,
};
use super::error_bars::ErrorBars;
use crate::axis::ValueAxis;
use crate::{effective_series_kind, series_color};

/// Shared geometry and value scales for a combo chart's plot area.
struct ComboScale {
    plot: PlotArea,
    cats: usize,
    has_secondary: bool,
    rtl: bool,
    axes: [ValueAxis; 2],
    frame: Frame,
}

impl ComboScale {
    fn new(spec: &ChartSpec, frame: Frame, outer: Frame, theme: &Theme) -> Self {
        let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
        let (x, y, w, h) = plot_rect(frame, outer, spec, true);
        let plot = PlotArea { x, y, w, h };
        let cats = category_count(spec);
        Self {
            plot,
            cats,
            has_secondary,
            rtl: spec.rtl,
            frame: outer,
            axes: [
                ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme)),
                ValueAxis::resolve_with_theme(spec, AxisPos::Right, Some(theme)),
            ],
        }
    }

    fn axis_for(&self, series: &ChartSeries) -> ValueAxis {
        self.axes[usize::from(series.secondary_axis)]
    }

    /// Horizontal centre of category `i`.
    fn category_x(&self, i: usize) -> f32 {
        let i = if self.rtl { self.cats - 1 - i } else { i };
        self.plot.x + ((i as f32 + 0.5) / self.cats as f32) * self.plot.w
    }

    /// Vertical position of value `v` on the axis that applies to series `s`.
    fn scaled_y(&self, v: f64, s: &ChartSeries) -> f32 {
        self.plot.y + self.plot.h - self.axis_for(s).ratio(v) * self.plot.h
    }
}

pub(super) fn render_combo(
    spec: &ChartSpec,
    frame: Frame,
    outer: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let scale = ComboScale::new(spec, frame, outer, theme);
    let plot = scale.plot;

    draw_value_axis(spec, plot, scale.axes[0], TickSide::Left, theme, out);
    if scale.has_secondary {
        draw_value_axis(spec, plot, scale.axes[1], TickSide::Right, theme, out);
    }
    let show_categories = category_axis_visible(spec, AxisPos::Bottom);
    if show_categories {
        draw_category_axis(plot, AxisPos::Bottom, scale.axes[0], theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    let mut errors = ErrorBars::new(theme, frame.addressable, false);
    draw_columns(spec, &scale, text, out, &mut errors);
    draw_areas_and_lines(spec, &scale, text, out, &mut errors);
    let trend_scale = TrendScale {
        plot,
        cats: scale.cats,
        axes: scale.axes,
    };
    draw_trendlines_svg(spec, trend_scale, theme, out);
    draw_ref_lines_svg(spec, plot, scale.axes[0], outer, text, out);
    if show_categories {
        draw_category_labels(spec, &scale, text, out);
    }
    errors.append(out);
}

/// Clustered columns for every series that renders as a column.
fn draw_columns(
    spec: &ChartSpec,
    scale: &ComboScale,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    let theme = text.theme;
    let col_indices: Vec<usize> = spec
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| effective_series_kind(spec, s) == SeriesKind::Column)
        .map(|(i, _)| i)
        .collect();
    if col_indices.is_empty() {
        return;
    }
    let PlotArea {
        x: _,
        y: py,
        w: pw,
        h: ph,
    } = scale.plot;
    let group_w = pw / scale.cats as f32;
    let bw = super::common::bar_thickness(group_w, col_indices.len(), spec.gap_width);
    for c_idx in 0..scale.cats {
        let gx = scale.category_x(c_idx) - bw * col_indices.len() as f32 / 2.0;
        for (slot, &s_idx) in col_indices.iter().enumerate() {
            let s = &spec.series[s_idx];
            let Some(v) = s.values.get(c_idx).copied().filter(|v| v.is_finite()) else {
                continue;
            };
            super::common::open_mark(out, scale.frame.addressable, s_idx, Some(c_idx));
            let axis = scale.axis_for(s);
            let start = axis.ratio(0.0);
            let end = axis.ratio(v);
            let bh = (end - start).abs() * ph;
            let top = py + (1.0 - end.max(start)) * ph;
            let clr = series_color(spec, theme, s, s_idx);
            let rect_x = gx + slot as f32 * bw;
            errors.set_column_color(Some(clr));
            errors.point((s_idx, s), c_idx, rect_x + bw * 0.5, v, 1.0, |v| {
                scale.scaled_y(v, s)
            });
            out.push_str(&format!(
                "  <rect x=\"{rect_x:.2}\" y=\"{top:.2}\" width=\"{bw:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            if label_visible(spec, s, c_idx) {
                let (ly, color) =
                    super::common::clustered_column_label(spec, s, theme, clr, (top, bh), py, v);
                value_label(
                    Point::new(rect_x + bw * 0.5, ly),
                    v,
                    label_format(spec, s),
                    color,
                    scale.frame,
                    text,
                    out,
                );
            }
            super::common::close_mark(out, scale.frame.addressable);
        }
    }
}

/// Area series first, then line series, so lines draw on top of fills.
fn draw_areas_and_lines(
    spec: &ChartSpec,
    scale: &ComboScale,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    errors.set_column_color(None);
    for pass_kind in [SeriesKind::Area, SeriesKind::Line] {
        for (s_idx, s) in spec.series.iter().enumerate() {
            if effective_series_kind(spec, s) == pass_kind {
                draw_line_series(spec, s_idx, scale, text, out, errors);
            }
        }
    }
}

/// One line series: translucent area fill for area series, the polyline and its point markers.
fn draw_line_series(
    spec: &ChartSpec,
    s_idx: usize,
    scale: &ComboScale,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    let s = &spec.series[s_idx];
    let theme = text.theme;
    let clr = series_color(spec, theme, s, s_idx);
    let filled = effective_series_kind(spec, s) == SeriesKind::Area;
    super::common::open_mark(out, scale.frame.addressable, s_idx, None);
    for (start, run) in super::common::finite_runs(&s.values) {
        if s.smooth && !filled {
            super::common::draw_smoothed_line(
                run.iter()
                    .enumerate()
                    .map(|(i, &v)| Point::new(scale.category_x(start + i), scale.scaled_y(v, s))),
                clr,
                out,
            );
            continue;
        }
        let mut pts = String::new();
        for (i, &v) in run.iter().enumerate() {
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                scale.category_x(start + i),
                scale.scaled_y(v, s)
            ));
        }
        if filled {
            let first_x = scale.category_x(start);
            let last_x = scale.category_x(start + run.len() - 1);
            out.push_str(&format!(
                "  <polygon points=\"{first_x:.2},{:.2} {pts}{last_x:.2},{:.2}\" fill=\"{}\"/>\n",
                scale.scaled_y(0.0, s),
                scale.scaled_y(0.0, s),
                clr.to_css()
            ));
        } else {
            out.push_str(&format!(
                "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>\n",
                clr.to_css()
            ));
        }
    }
    super::common::close_mark(out, scale.frame.addressable);
    let color = super::common::series_label_color(spec, s, theme)
        .or_else(|| theme.resolve_color("text"))
        .unwrap_or(Color::DEFAULT_TEXT);
    for (i, &v) in s
        .values
        .iter()
        .enumerate()
        .filter(|(_, value)| value.is_finite())
    {
        super::common::open_mark(out, scale.frame.addressable, s_idx, Some(i));
        let (cx, cy) = (scale.category_x(i), scale.scaled_y(v, s));
        errors.point((s_idx, s), i, cx, v, 1.0, |v| scale.scaled_y(v, s));
        if !filled {
            super::line_area::draw_marker(
                s.marker.unwrap_or(presentlib_ir::MarkerStyle::Circle),
                Point::new(cx, cy),
                clr,
                3.0,
                out,
            );
        }
        if label_visible(spec, s, i) {
            if filled {
                value_label(
                    Point::new(cx, (cy + scale.scaled_y(0.0, s)) * 0.5),
                    v,
                    label_format(spec, s),
                    color,
                    scale.frame,
                    text,
                    out,
                );
            } else {
                super::line_area::draw_point_label(
                    &fmt_label(v, label_format(spec, s)),
                    Point::new(cx, cy),
                    s.point_label_position(spec),
                    scale.frame,
                    color,
                    text,
                    out,
                );
            }
        }
        super::common::close_mark(out, scale.frame.addressable);
    }
}

/// Category names under the x axis.
fn draw_category_labels(
    spec: &ChartSpec,
    scale: &ComboScale,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    let label_y =
        (scale.plot.y + scale.plot.h + 14.0 + super::common::category_label_extra_room(spec))
            .min(scale.frame.y + scale.frame.height - 2.0);
    let interval = super::common::category_label_interval(spec, AxisPos::Bottom).unwrap_or(1);
    let width = (scale.plot.w / scale.cats as f32 * interval as f32 - 4.0).max(1.0);
    for (i, cat) in spec.categories.iter().enumerate().step_by(interval) {
        let (cat, size) = text.fit_tick(cat, spec.category_font_size(), width);
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{label_y:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{size}\" fill=\"{}\">{}</text>\n",
            scale.category_x(i),
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(&cat)
        ));
    }
}
