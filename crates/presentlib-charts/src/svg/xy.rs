use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Theme};

use super::common::{Frame, PlotArea, TickSide, draw_axis_titles, draw_value_axis, plot_rect};
use crate::axis::{ValueAxis, xy_point_x};
use crate::series_color;

pub(super) fn render_xy(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let (px, py, pw, ph) = plot_rect(frame, spec, true);
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let x_axis = ValueAxis::resolve_with_theme(spec, AxisPos::Bottom, Some(theme));
    let y_axis = ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme));
    draw_value_axis(plot, x_axis, TickSide::Bottom, theme, out);
    draw_value_axis(plot, y_axis, TickSide::Left, theme, out);
    draw_axis_titles(spec, frame, plot, theme, out);
    let max_s = spec
        .series
        .iter()
        .flat_map(|s| s.sizes.iter().copied())
        .filter(|v| v.is_finite() && *v > 0.0)
        .fold(0.0f32, f32::max)
        .max(1.0);

    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = series_color(spec, theme, s, s_idx);
        for (i, &yv) in s.values.iter().enumerate() {
            super::common::open_mark(out, frame.addressable, s_idx, Some(i));
            let cx = px + x_axis.ratio(xy_point_x(s, i)) * pw;
            let cy = py + (1.0 - y_axis.ratio(yv)) * ph;
            if spec.kind == ChartKind::Bubble {
                let sv = s
                    .sizes
                    .get(i)
                    .copied()
                    .filter(|v| v.is_finite())
                    .unwrap_or(10.0)
                    .max(0.0);
                let rad = ((sv / max_s).sqrt() * 18.0).clamp(4.0, 22.0);
                out.push_str(&format!(
                    "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{rad:.2}\" fill=\"{}\" fill-opacity=\"0.65\" stroke=\"{}\" stroke-width=\"1.2\"/>\n",
                    clr.to_css(),
                    clr.to_css()
                ));
            } else {
                out.push_str(&format!(
                    "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"4.5\" fill=\"{}\"/>\n",
                    clr.to_css()
                ));
            }
            super::common::close_mark(out, frame.addressable);
        }
    }
}
