use presentlib_ir::{AxisPos, ChartKind, ChartSeries, ChartSpec, Color, MarkerStyle};

use super::common::{
    Frame, PlotArea, Point, TickSide, draw_axis_titles, draw_value_axis, plot_rect,
};
use super::text::ChartText;
use crate::axis::{ValueAxis, xy_point_x};
use crate::series_color;

pub(super) fn render_xy(
    spec: &ChartSpec,
    frame: Frame,
    outer: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let (px, py, pw, ph) = crate::axis::reference_plot(spec).map_or_else(
        || plot_rect(frame, outer, spec, true),
        |plot| {
            (
                outer.x + plot.x * outer.width,
                outer.y + plot.y * outer.height,
                plot.w * outer.width,
                plot.h * outer.height,
            )
        },
    );
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let x_axis = ValueAxis::resolve_with_theme(spec, AxisPos::Bottom, Some(theme));
    let axis_pos = crate::axis::primary_vertical_axis(spec);
    let y_axis = ValueAxis::resolve_with_theme(spec, axis_pos, Some(theme));
    draw_value_axis(spec, plot, x_axis, TickSide::Bottom, theme, out);
    draw_value_axis(spec, plot, y_axis, TickSide::vertical(axis_pos), theme, out);
    draw_axis_titles(spec, frame, plot, theme, out);
    let max_s = spec
        .series
        .iter()
        .flat_map(|s| s.sizes.iter().copied())
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0f64, f64::max)
        .max(1.0);

    let mut horizontal_errors = super::error_bars::ErrorBars::new(theme, frame.addressable, true);
    let mut vertical_errors = super::error_bars::ErrorBars::new(theme, frame.addressable, false);
    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = series_color(spec, theme, s, s_idx);
        if spec.kind == ChartKind::Scatter && s.scatter_connects_points() {
            let points = s.values.iter().enumerate().map(|(i, &y)| {
                let x = xy_point_x(s, i);
                (x.is_finite() && y.is_finite()).then(|| {
                    Point::new(px + x_axis.ratio(x) * pw, py + (1.0 - y_axis.ratio(y)) * ph)
                })
            });
            draw_scatter_line(points, s.smooth, clr, out);
        }
        for (i, &yv) in s.values.iter().enumerate() {
            let xv = xy_point_x(s, i);
            if !xv.is_finite() || !yv.is_finite() {
                continue;
            }
            let size = s.sizes.get(i).copied().unwrap_or(10.0);
            if spec.kind == ChartKind::Bubble && !size.is_finite() {
                continue;
            }
            super::common::open_mark(out, frame.addressable, s_idx, Some(i));
            let cx = px + x_axis.ratio(xv) * pw;
            let cy = py + (1.0 - y_axis.ratio(yv)) * ph;
            if spec.kind == ChartKind::Bubble {
                let sv = size.max(0.0);
                let rad = ((sv / max_s).sqrt() * 18.0).clamp(4.0, 22.0);
                out.push_str(&format!(
                    "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{rad:.2}\" fill=\"{}\" fill-opacity=\"0.65\" stroke=\"{}\" stroke-width=\"1.2\"/>\n",
                    clr.to_css(),
                    clr.to_css()
                ));
            } else {
                super::line_area::draw_marker(
                    s.marker.unwrap_or(MarkerStyle::Circle),
                    Point::new(cx, cy),
                    clr,
                    4.5,
                    out,
                );
            }
            horizontal_errors.axis_point(
                (s_idx, &s.name),
                s.x_error_bars.as_ref(),
                (i, xv),
                (cy, xv, 1.0),
                |v| px + x_axis.ratio(v) * pw,
            );
            vertical_errors.point((s_idx, s), i, cx, yv, 1.0, |v| {
                py + (1.0 - y_axis.ratio(v)) * ph
            });
            if super::common::label_visible(spec, s, i) {
                scatter_label(spec, s, (Point::new(cx, cy), yv, py), frame, text, out);
            }
            super::common::close_mark(out, frame.addressable);
        }
    }
    horizontal_errors.append(out);
    vertical_errors.append(out);
    super::common::draw_trendlines(
        spec,
        super::common::TrendScale {
            plot,
            cats: 0,
            axes: [y_axis; 2],
        },
        Some(x_axis),
        theme,
        out,
    );
    if spec.kind == ChartKind::Scatter {
        scatter_references(spec, plot, x_axis, y_axis, outer, text, out);
    }
}

fn scatter_label(
    spec: &ChartSpec,
    series: &ChartSeries,
    (point, value, plot_top): (Point, f64, f32),
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let color = series
        .label_color
        .as_deref()
        .or(spec.data_labels.color.as_deref())
        .and_then(|value| text.theme.resolve_color(value))
        .unwrap_or(Color::DEFAULT_TEXT);
    let format = super::common::label_format(spec, series);
    match series.point_label_position(spec) {
        None | Some(presentlib_ir::LineLabelPosition::Above) => {
            super::common::value_label(
                Point::new(point.x, (point.y - 7.0).max(plot_top + 4.0)),
                value,
                format,
                color,
                frame,
                text,
                out,
            );
        }
        position => super::line_area::draw_point_label(
            &super::common::fmt_label(value, format),
            point,
            position,
            frame,
            color,
            text,
            out,
        ),
    }
}

fn draw_scatter_line(
    points: impl Iterator<Item = Option<Point>>,
    smooth: bool,
    color: Color,
    out: &mut String,
) {
    use std::fmt::Write;

    let mut path = String::new();
    let mut run = Vec::new();
    for point in points.chain(std::iter::once(None)) {
        if let Some(point) = point {
            run.push(point);
        } else {
            if smooth {
                super::common::append_smoothed_path(&mut path, &run);
            } else {
                for (index, at) in run.iter().enumerate() {
                    let cmd = if index == 0 { 'M' } else { 'L' };
                    let _ = write!(path, "{cmd}{:.2},{:.2} ", at.x, at.y);
                }
            }
            run.clear();
        }
    }
    out.push_str(&format!(
        "  <path d=\"{path}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"/>\n",
        color.to_css()
    ));
}

fn scatter_references(
    spec: &ChartSpec,
    plot: PlotArea,
    x_axis: ValueAxis,
    y_axis: ValueAxis,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = plot;
    super::common::draw_ref_lines_svg(spec, plot, y_axis, frame, text, out);
    for line in spec
        .ref_lines
        .iter()
        .filter(|line| line.axis == AxisPos::Bottom)
    {
        let Some(ratio) = crate::axis::horizontal_reference_ratio(line, x_axis) else {
            continue;
        };
        let x = px + pw * ratio;
        let color = line
            .color
            .as_deref()
            .and_then(|value| theme.resolve_color(value))
            .unwrap_or(Color::DEFAULT_MUTED)
            .to_css();
        let dash = if line.dashed {
            " stroke-dasharray=\"4,3\""
        } else {
            ""
        };
        out.push_str(&format!("  <line x1=\"{x:.2}\" x2=\"{x:.2}\" y1=\"{py:.2}\" y2=\"{:.2}\" stroke=\"{color}\"{dash}/>\n", py + ph));
        if let Some(label) = &line.label {
            let size = line.label_size();
            out.push_str(&format!("  <text x=\"{:.2}\" y=\"{:.2}\" font-family=\"{}\" font-size=\"{size}\" fill=\"{color}\">{}</text>\n",
                    x + 2.0, py + size, presentlib_ir::text::xml_escape(&theme.body_font), presentlib_ir::text::xml_escape(label)));
        }
    }
}
