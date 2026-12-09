use presentlib_ir::{ChartKind, ChartSpec, Theme};

use super::common::{draw_grid_and_baseline, plot_rect};
use crate::resolve_palette;

pub(super) fn render_xy(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let (px, py, pw, ph) = plot_rect(spec, x, y, width, height);
    draw_grid_and_baseline(px, py, pw, ph, theme, out);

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

    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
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
