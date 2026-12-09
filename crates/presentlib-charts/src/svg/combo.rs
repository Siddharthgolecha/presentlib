use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSeries, ChartSpec, Color, SeriesKind, Theme};

use super::common::{
    PlotArea, draw_grid_and_baseline, draw_ref_lines_svg, draw_trendlines_svg, fmt_num,
};
use crate::math::map_axis_ratio;
use crate::resolve_palette;

fn effective_series_kind_svg(spec: &ChartSpec, s: &ChartSeries) -> SeriesKind {
    if let Some(k) = s.kind {
        return k;
    }
    match spec.kind {
        ChartKind::Line => SeriesKind::Line,
        ChartKind::Area => SeriesKind::Area,
        ChartKind::Combo if s.secondary_axis => SeriesKind::Line,
        _ => SeriesKind::Column,
    }
}

pub(super) fn render_combo(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
    let pad_l = 30.0;
    let pad_r = if has_secondary { 34.0 } else { 12.0 };
    let pad_t = 12.0;
    let pad_b = 22.0;
    let px = x + pad_l;
    let py = y + pad_t;
    let pw = (width - pad_l - pad_r).max(20.0);
    let ph = (height - pad_t - pad_b).max(20.0);

    let cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let y_left = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    let y_right = spec.axes.iter().find(|a| a.pos == AxisPos::Right);

    let max_left = y_left.and_then(|a| a.max).unwrap_or_else(|| {
        spec.series
            .iter()
            .filter(|s| !s.secondary_axis)
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    });
    let max_right = y_right.and_then(|a| a.max).unwrap_or_else(|| {
        spec.series
            .iter()
            .filter(|s| s.secondary_axis)
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    });

    draw_grid_and_baseline(px, py, pw, ph, theme, out);

    // Draw left/right axis tick labels
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    for step in [0.0f32, 0.5, 1.0] {
        let ty = py + ph - step * ph;
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
            px - 4.0,
            ty,
            xml_escape(&theme.body_font),
            muted.to_css(),
            fmt_num(max_left * step)
        ));
        if has_secondary {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"start\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
                px + pw + 4.0,
                ty,
                xml_escape(&theme.body_font),
                muted.to_css(),
                fmt_num(max_right * step)
            ));
        }
    }

    let group_w = pw / cats as f32;
    let col_indices: Vec<usize> = spec
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| effective_series_kind_svg(spec, s) == SeriesKind::Column)
        .map(|(i, _)| i)
        .collect();

    // 1. Columns
    if !col_indices.is_empty() {
        let bw = (group_w * 0.72) / col_indices.len() as f32;
        for c_idx in 0..cats {
            let gx = px + c_idx as f32 * group_w + group_w * 0.14;
            for (slot, &s_idx) in col_indices.iter().enumerate() {
                let s = &spec.series[s_idx];
                let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
                let (mval, yax) = if s.secondary_axis {
                    (max_right, y_right)
                } else {
                    (max_left, y_left)
                };
                let bh = map_axis_ratio(v, mval, yax) * ph;
                let clr = resolve_palette(
                    theme,
                    s.color
                        .as_deref()
                        .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                    s_idx,
                );
                out.push_str(&format!(
                    "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                    gx + slot as f32 * bw,
                    py + ph - bh,
                    (bw - 2.0).max(2.0),
                    clr.to_css()
                ));
            }
        }
    }

    // 2. Areas & Lines
    for pass_kind in [SeriesKind::Area, SeriesKind::Line] {
        for (s_idx, s) in spec.series.iter().enumerate() {
            if effective_series_kind_svg(spec, s) != pass_kind {
                continue;
            }
            let (mval, yax) = if s.secondary_axis {
                (max_right, y_right)
            } else {
                (max_left, y_left)
            };
            let clr = resolve_palette(
                theme,
                s.color
                    .as_deref()
                    .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                s_idx,
            );
            let mut pts = String::new();
            for (i, &v) in s.values.iter().enumerate() {
                let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
                let cy = py + ph - map_axis_ratio(v, mval, yax) * ph;
                pts.push_str(&format!("{cx:.2},{cy:.2} "));
            }
            if pass_kind == SeriesKind::Area && !s.values.is_empty() {
                let first_x = px + (0.5 / cats as f32) * pw;
                let last_x = px + ((s.values.len() as f32 - 0.5) / cats as f32) * pw;
                out.push_str(&format!(
                    "  <polygon points=\"{first_x:.2},{:.2} {pts}{last_x:.2},{:.2}\" fill=\"{}\" opacity=\"0.24\"/>\n",
                    py + ph,
                    py + ph,
                    clr.to_css()
                ));
            }
            out.push_str(&format!(
                "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>\n",
                clr.to_css()
            ));
            for (i, &v) in s.values.iter().enumerate() {
                let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
                let cy = py + ph - map_axis_ratio(v, mval, yax) * ph;
                out.push_str(&format!(
                    "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
                    clr.to_css()
                ));
            }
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
        max_left,
        max_right,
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
        max_left,
        theme,
        out,
    );

    for (i, cat) in spec.categories.iter().enumerate() {
        let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
        out.push_str(&format!(
            "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
            py + ph + 14.0,
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(cat)
        ));
    }
}
