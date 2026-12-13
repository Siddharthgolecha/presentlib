use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Theme};

use super::common::{
    Frame, PlotArea, Point, draw_grid_and_baseline, fmt_num, plot_rect, tick_text,
};
use crate::series_color;

/// Numbers along the x (bottom) and y (left) axes, placed where the points are plotted.
fn draw_xy_ticks(
    spec: &ChartSpec,
    plot: (f32, f32, f32, f32),
    max: (f32, f32),
    theme: &Theme,
    out: &mut String,
) {
    let (px, py, pw, ph) = plot;
    let shown = |pos| {
        spec.axes
            .iter()
            .find(|a| a.pos == pos)
            .is_none_or(|a| a.visible)
    };
    for ratio in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        if shown(AxisPos::Bottom) {
            let x = px + pw * 0.04 + ratio * pw * 0.92;
            tick_text(
                Point::new(x, py + ph + 9.0),
                "middle",
                &fmt_num(max.0 * ratio),
                theme,
                out,
            );
        }
        if shown(AxisPos::Left) {
            let y = py + ph - ph * 0.05 - ratio * ph * 0.9;
            tick_text(
                Point::new(px - 4.0, y),
                "end",
                &fmt_num(max.1 * ratio),
                theme,
                out,
            );
        }
    }
}

pub(super) fn render_xy(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    // The `.pptx` scatter/bubble axes carry no titles, so none are reserved or drawn here.
    let (px, py, pw, ph) = plot_rect(frame, spec, false);
    draw_grid_and_baseline(
        PlotArea {
            x: px,
            y: py,
            w: pw,
            h: ph,
        },
        theme,
        out,
    );

    let max_x = spec
        .series
        .iter()
        .flat_map(|s| {
            if s.x_values.is_empty() {
                (1..=s.values.len()).map(|i| i as f32).collect::<Vec<_>>()
            } else {
                s.x_values.clone()
            }
        })
        .fold(0.0f32, f32::max)
        .max(1.0);
    let max_y = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0f32, f32::max)
        .max(1.0);
    let max_s = spec
        .series
        .iter()
        .flat_map(|s| s.sizes.iter().copied())
        .fold(0.0f32, f32::max)
        .max(1.0);

    draw_xy_ticks(spec, (px, py, pw, ph), (max_x, max_y), theme, out);
    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = series_color(spec, theme, s, s_idx);
        for (i, &yv) in s.values.iter().enumerate() {
            let xv = s.x_values.get(i).copied().unwrap_or((i + 1) as f32);
            let cx = px + (xv / max_x) * pw * 0.92 + pw * 0.04;
            let cy = py + ph - (yv / max_y) * ph * 0.9 - ph * 0.05;
            if spec.kind == ChartKind::Bubble {
                let sv = s.sizes.get(i).copied().unwrap_or(10.0);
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
        }
    }
}
