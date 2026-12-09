use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Color, Theme};

use super::common::{
    PlotArea, draw_grid_and_baseline, draw_ref_lines_svg, draw_trendlines_svg, plot_rect,
};
use crate::resolve_palette;

pub(super) fn render_columns(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let (px, py, pw, ph) = plot_rect(spec, x, y, width, height);
    let cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let stacked = matches!(
        spec.kind,
        ChartKind::StackedColumn | ChartKind::StackedColumn100
    );
    let pct100 = spec.kind == ChartKind::StackedColumn100;

    let max_val = if pct100 {
        1.0
    } else if stacked {
        (0..cats)
            .map(|c| {
                spec.series
                    .iter()
                    .map(|s| s.values.get(c).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f32>()
            })
            .fold(0.0f32, f32::max)
            .max(1.0)
    } else {
        spec.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    };

    draw_grid_and_baseline(px, py, pw, ph, theme, out);
    let group_w = pw / cats as f32;
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);

    for c_idx in 0..cats {
        let cat = spec.categories.get(c_idx).map(|s| s.as_str()).unwrap_or("");
        if stacked {
            let bw = group_w * 0.62;
            let bx = px + c_idx as f32 * group_w + (group_w - bw) * 0.5;
            let col_sum: f32 = spec
                .series
                .iter()
                .map(|s| s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0))
                .sum::<f32>()
                .max(0.0001);
            let mut cur_y = py + ph;
            for (s_idx, s) in spec.series.iter().enumerate() {
                let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
                if v <= 0.0 {
                    continue;
                }
                let bh = if pct100 {
                    (v / col_sum) * ph
                } else {
                    (v / max_val) * ph
                };
                cur_y -= bh;
                let clr = resolve_palette(
                    theme,
                    s.color
                        .as_deref()
                        .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                    s_idx,
                );
                out.push_str(&format!(
                    "  <rect x=\"{bx:.2}\" y=\"{cur_y:.2}\" width=\"{bw:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                    clr.to_css()
                ));
            }
        } else {
            let gx = px + c_idx as f32 * group_w + group_w * 0.14;
            let bw = (group_w * 0.72) / spec.series.len().max(1) as f32;
            for (s_idx, s) in spec.series.iter().enumerate() {
                let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
                let bh = (v / max_val) * ph;
                let clr = resolve_palette(
                    theme,
                    s.color
                        .as_deref()
                        .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                    s_idx,
                );
                out.push_str(&format!(
                    "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                    gx + s_idx as f32 * bw,
                    py + ph - bh,
                    (bw - 2.0).max(2.0),
                    clr.to_css()
                ));
            }
        }
        if !cat.is_empty() {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
                px + (c_idx as f32 + 0.5) * group_w,
                py + ph + 14.0,
                xml_escape(&theme.body_font),
                muted.to_css(),
                xml_escape(cat)
            ));
        }
    }
    draw_trendlines_svg(
        spec,
        PlotArea {
            x: px,
            y: py,
            w: pw,
            h: ph,
        },
        cats,
        max_val,
        max_val,
        theme,
        out,
    );
    draw_ref_lines_svg(
        spec,
        PlotArea {
            x: px,
            y: py,
            w: pw,
            h: ph,
        },
        max_val,
        theme,
        out,
    );
}
