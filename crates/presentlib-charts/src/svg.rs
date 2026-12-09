//! Matching vector SVG renderer for all 14 standard PowerPoint chart kinds.

use std::f32::consts::PI;

use presentlib_ir::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color, SeriesKind, Theme,
    TrendlineKind,
};

use presentlib_ir::text::xml_escape;

use crate::{contrasting_text, resolve_palette};

/// Render a `ChartSpec` inside `(x, y, width, height)` into SVG elements.
pub fn render_chart_svg(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let is_combo = matches!(
        spec.kind,
        ChartKind::Combo | ChartKind::Column | ChartKind::Line | ChartKind::Area
    ) && (spec.kind == ChartKind::Combo
        || spec
            .series
            .iter()
            .any(|s| s.kind.is_some() || s.secondary_axis));
    if is_combo {
        render_combo(spec, x, y, width, height, theme, out);
        return;
    }
    match spec.kind {
        ChartKind::Pie | ChartKind::Doughnut => {
            render_radial(spec, x, y, width, height, theme, out)
        }
        ChartKind::Scatter | ChartKind::Bubble => render_xy(spec, x, y, width, height, theme, out),
        ChartKind::Radar => render_radar(spec, x, y, width, height, theme, out),
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100 => {
            render_horizontal_bars(spec, x, y, width, height, theme, out)
        }
        ChartKind::Line | ChartKind::Area | ChartKind::StackedArea => {
            render_line_area(spec, x, y, width, height, theme, out)
        }
        ChartKind::Column
        | ChartKind::StackedColumn
        | ChartKind::StackedColumn100
        | ChartKind::Combo => render_columns(spec, x, y, width, height, theme, out),
    }
}

fn render_radial(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let s = spec.series.first();
    let values: &[f32] = s.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
    if values.is_empty() {
        return;
    }
    let cx = x + width * 0.5;
    let cy = y + height * 0.5;
    let outer_r = (width.min(height) * 0.46).max(12.0);
    let inner_r = if spec.kind == ChartKind::Doughnut {
        outer_r * (spec.hole_pct.clamp(10, 90) as f32 / 100.0)
    } else {
        0.0
    };
    let total: f32 = values.iter().sum::<f32>().max(0.0001);
    let show_values = s
        .and_then(|sr| sr.show_values)
        .unwrap_or(spec.data_labels.visible);

    let mut angle = (spec.first_angle as f32 - 90.0).to_radians();
    for (i, &val) in values.iter().enumerate() {
        if val <= 0.0 {
            continue;
        }
        let sweep = (val / total) * 2.0 * PI;
        let end = angle + sweep;
        let large = if sweep > PI { 1 } else { 0 };
        let x1 = cx + outer_r * angle.cos();
        let y1 = cy + outer_r * angle.sin();
        let x2 = cx + outer_r * end.cos();
        let y2 = cy + outer_r * end.sin();
        let clr = resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i);

        if inner_r > 0.5 {
            let ix1 = cx + inner_r * end.cos();
            let iy1 = cy + inner_r * end.sin();
            let ix2 = cx + inner_r * angle.cos();
            let iy2 = cy + inner_r * angle.sin();
            out.push_str(&format!(
                "  <path d=\"M {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} L {ix1:.2} {iy1:.2} A {inner_r:.2} {inner_r:.2} 0 {large} 0 {ix2:.2} {iy2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
        } else {
            out.push_str(&format!(
                "  <path d=\"M {cx:.2} {cy:.2} L {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
        }

        if show_values {
            let mid_ang = angle + sweep * 0.5;
            let mid_r = (outer_r + inner_r) * 0.5;
            let lx = cx + mid_r * mid_ang.cos();
            let ly = cy + mid_r * mid_ang.sin();
            out.push_str(&format!(
                "  <text x=\"{lx:.2}\" y=\"{ly:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.5\" fill=\"{}\">{}</text>\n",
                xml_escape(&theme.body_font),
                contrasting_text(clr).to_css(),
                fmt_num(val)
            ));
        }
        angle = end;
    }
}

fn render_columns(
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

fn render_horizontal_bars(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let lbl_w = if spec.categories.is_empty() {
        8.0
    } else {
        (width * 0.25).clamp(64.0, 110.0)
    };
    let px = x + lbl_w + 6.0;
    let pw = (width - lbl_w - 14.0).max(30.0);
    let py = y + 8.0;
    let ph = (height - 16.0).max(20.0);

    let stacked = matches!(spec.kind, ChartKind::StackedBar | ChartKind::StackedBar100);
    let pct100 = spec.kind == ChartKind::StackedBar100;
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

    let row_slot = ph / cats as f32;
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);

    for c_idx in 0..cats {
        let ry = py + c_idx as f32 * row_slot;
        let bh = (row_slot * 0.68).max(8.0);
        let by = ry + (row_slot - bh) * 0.5;
        if let Some(cat) = spec.categories.get(c_idx) {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.5\" fill=\"{}\">{}</text>\n",
                x + lbl_w,
                ry + row_slot * 0.5,
                xml_escape(&theme.body_font),
                text_clr.to_css(),
                xml_escape(cat)
            ));
        }

        let row_sum: f32 = spec
            .series
            .iter()
            .map(|s| s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0))
            .sum::<f32>()
            .max(0.0001);
        let mut cur_x = px;
        for (s_idx, s) in spec.series.iter().enumerate() {
            let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
            if v <= 0.0 {
                continue;
            }
            let bw = if pct100 {
                (v / row_sum) * pw
            } else {
                (v / max_val) * pw
            };
            let clr = resolve_palette(
                theme,
                s.color
                    .as_deref()
                    .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                s_idx,
            );
            let seg_y = if stacked {
                by
            } else {
                by + (s_idx as f32) * (bh / spec.series.len().max(1) as f32)
            };
            let seg_h = if stacked {
                bh
            } else {
                (bh / spec.series.len().max(1) as f32 - 1.5).max(3.0)
            };
            let sx = if stacked { cur_x } else { px };
            out.push_str(&format!(
                "  <rect x=\"{sx:.2}\" y=\"{seg_y:.2}\" width=\"{bw:.2}\" height=\"{seg_h:.2}\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            let show_v = s.show_values.unwrap_or(spec.data_labels.visible);
            if show_v && bw >= 20.0 {
                out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                    sx + bw * 0.5,
                    seg_y + seg_h * 0.5,
                    xml_escape(&theme.body_font),
                    contrasting_text(clr).to_css(),
                    fmt_num(v)
                ));
            }
            if stacked {
                cur_x += bw;
            }
        }
    }
}

fn render_line_area(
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
    let y_ax = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0f32, f32::max)
        .max(1.0);
    draw_grid_and_baseline(px, py, pw, ph, theme, out);

    for (s_idx, s) in spec.series.iter().enumerate() {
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
            let cy = py + ph - map_axis_ratio(v, max_val, y_ax) * ph;
            pts.push_str(&format!("{cx:.2},{cy:.2} "));
        }
        if matches!(spec.kind, ChartKind::Area | ChartKind::StackedArea) && !s.values.is_empty() {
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
        let show_all = s.show_values.unwrap_or(spec.data_labels.visible);
        let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
        for (i, &v) in s.values.iter().enumerate() {
            let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
            let cy = py + ph - map_axis_ratio(v, max_val, y_ax) * ph;
            out.push_str(&format!(
                "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            if show_all || s.label_points.contains(&i) {
                out.push_str(&format!(
                    "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
                    (cy - 6.0).max(py + 8.0),
                    xml_escape(&theme.body_font),
                    text_clr.to_css(),
                    fmt_num(v)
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

    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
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

fn render_combo(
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

fn render_xy(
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

fn render_radar(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let n = spec
        .categories
        .len()
        .max(
            spec.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(3),
        )
        .max(3);
    let cx = x + width * 0.5;
    let cy = y + height * 0.5;
    let radius = (width.min(height) * 0.38).max(20.0);
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);

    // Concentric web rings
    for ring in 1..=4 {
        let r = radius * (ring as f32 / 4.0);
        let mut pts = String::new();
        for i in 0..n {
            let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                cx + r * ang.cos(),
                cy + r * ang.sin()
            ));
        }
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            border.to_css()
        ));
    }

    // Spokes & category labels
    for i in 0..n {
        let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
        let sx = cx + radius * ang.cos();
        let sy = cy + radius * ang.sin();
        out.push_str(&format!(
            "  <line x1=\"{cx:.2}\" y1=\"{cy:.2}\" x2=\"{sx:.2}\" y2=\"{sy:.2}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            border.to_css()
        ));
        if let Some(cat) = spec.categories.get(i) {
            let lx = cx + (radius + 14.0) * ang.cos();
            let ly = cy + (radius + 14.0) * ang.sin();
            out.push_str(&format!(
                "  <text x=\"{lx:.2}\" y=\"{ly:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                xml_escape(&theme.body_font),
                muted.to_css(),
                xml_escape(cat)
            ));
        }
    }

    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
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
        let mut pts = String::new();
        for i in 0..n {
            let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let r = (v / max_val) * radius;
            let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                cx + r * ang.cos(),
                cy + r * ang.sin()
            ));
        }
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"{}\" fill-opacity=\"0.22\" stroke=\"{}\" stroke-width=\"2\"/>\n",
            clr.to_css(),
            clr.to_css()
        ));
    }
}

fn plot_rect(_spec: &ChartSpec, x: f32, y: f32, width: f32, height: f32) -> (f32, f32, f32, f32) {
    let pad_l = 24.0;
    let pad_r = 12.0;
    let pad_t = 12.0;
    let pad_b = 22.0;
    (
        x + pad_l,
        y + pad_t,
        (width - pad_l - pad_r).max(20.0),
        (height - pad_t - pad_b).max(20.0),
    )
}

fn draw_grid_and_baseline(px: f32, py: f32, pw: f32, ph: f32, theme: &Theme, out: &mut String) {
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

fn map_axis_ratio(v: f32, max_val: f32, axis: Option<&ChartAxis>) -> f32 {
    if let Some(ax) = axis
        && ax.scale == AxisScale::Log
    {
        let base = ax.log_base.unwrap_or(10.0).max(1.01);
        let min_v = ax.min.unwrap_or(1.0).max(1e-4);
        let max_v = ax.max.unwrap_or(max_val).max(min_v * base);
        let lv = v.max(min_v).log(base);
        let lmin = min_v.log(base);
        let lmax = max_v.log(base);
        return ((lv - lmin) / (lmax - lmin).max(1e-4)).clamp(0.0, 1.0);
    }
    (v / max_val.max(1e-4)).clamp(0.0, 1.0)
}

/// Plot rectangle (x, y, width, height) in SVG user units.
struct PlotArea {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn draw_ref_lines_svg(
    spec: &ChartSpec,
    plot: PlotArea,
    max_val: f32,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = plot;
    let y_ax = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    for rl in &spec.ref_lines {
        if rl.axis != AxisPos::Left {
            continue;
        }
        let ry = py + ph - map_axis_ratio(rl.value, max_val, y_ax) * ph;
        let clr = rl
            .color
            .as_deref()
            .and_then(|c| theme.resolve_color(c))
            .unwrap_or(Color::DEFAULT_MUTED);
        let dash = if rl.dashed {
            " stroke-dasharray=\"4,3\""
        } else {
            ""
        };
        out.push_str(&format!(
            "  <line x1=\"{px:.2}\" y1=\"{ry:.2}\" x2=\"{:.2}\" y2=\"{ry:.2}\" stroke=\"{}\" stroke-width=\"1.2\"{dash}/>\n",
            px + pw,
            clr.to_css()
        ));
        if let Some(lbl) = &rl.label {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
                px + pw - 2.0,
                (ry - 3.0).max(py + 8.0),
                xml_escape(&theme.body_font),
                clr.to_css(),
                xml_escape(lbl)
            ));
        }
    }
}

fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

fn ols_line(xs: &[f64], ys: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    if n < 2.0 {
        return (0.0, ys.first().copied().unwrap_or(0.0));
    }
    let sx: f64 = xs.iter().sum();
    let sy: f64 = ys.iter().sum();
    let sxx: f64 = xs.iter().map(|x| x * x).sum();
    let sxy: f64 = xs.iter().zip(ys).map(|(x, y)| x * y).sum();
    let denom = n * sxx - sx * sx;
    if denom.abs() < 1e-12 {
        return (0.0, sy / n);
    }
    let m = (n * sxy - sx * sy) / denom;
    let b = (sy - m * sx) / n;
    (m, b)
}

fn solve_poly(xs: &[f64], ys: &[f64], deg: usize) -> Vec<f64> {
    let k = (deg + 1).min(xs.len().max(1));
    let mut mat = vec![vec![0.0f64; k + 1]; k];
    for (r, row) in mat.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().take(k).enumerate() {
            *cell = xs.iter().map(|x| x.powi((r + c) as i32)).sum();
        }
        row[k] = xs.iter().zip(ys).map(|(x, y)| y * x.powi(r as i32)).sum();
    }
    for col in 0..k {
        let mut pivot = col;
        for r in (col + 1)..k {
            if mat[r][col].abs() > mat[pivot][col].abs() {
                pivot = r;
            }
        }
        mat.swap(col, pivot);
        let div = mat[col][col];
        if div.abs() < 1e-12 {
            continue;
        }
        for cell in &mut mat[col][col..=k] {
            *cell /= div;
        }
        for r in 0..k {
            if r != col {
                let factor = mat[r][col];
                let pivot_row = mat[col][col..=k].to_vec();
                for (dst, src) in mat[r][col..=k].iter_mut().zip(pivot_row) {
                    *dst -= factor * src;
                }
            }
        }
    }
    mat.into_iter().map(|row| row[k]).collect()
}

fn trendline_points(values: &[f32], kind: TrendlineKind) -> Vec<(f32, f32)> {
    let n = values.len();
    if n < 2 {
        return Vec::new();
    }
    let xs: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    let ys: Vec<f64> = values.iter().map(|&v| v as f64).collect();
    match kind {
        TrendlineKind::MovingAverage(period) => {
            let p = (period as usize).max(2);
            (0..n)
                .map(|i| {
                    let start = (i + 1).saturating_sub(p);
                    let slice = &values[start..=i];
                    let avg = slice.iter().sum::<f32>() / slice.len() as f32;
                    (i as f32, avg)
                })
                .collect()
        }
        TrendlineKind::Linear => {
            let (m, b) = ols_line(&xs, &ys);
            vec![
                (0.0, (m + b) as f32),
                ((n - 1) as f32, (m * n as f64 + b) as f32),
            ]
        }
        TrendlineKind::Exponential => {
            let pairs: Vec<(f64, f64)> = xs
                .iter()
                .zip(&ys)
                .filter(|(_, y)| **y > 0.0)
                .map(|(x, y)| (*x, y.ln()))
                .collect();
            let px: Vec<f64> = pairs.iter().map(|p| p.0).collect();
            let py: Vec<f64> = pairs.iter().map(|p| p.1).collect();
            let (m, b) = ols_line(&px, &py);
            (0..n * 2)
                .map(|step| {
                    let idx = (step as f64) * (n - 1) as f64 / ((n * 2 - 1) as f64);
                    let x = idx + 1.0;
                    (idx as f32, (b.exp() * (m * x).exp()) as f32)
                })
                .collect()
        }
        TrendlineKind::Logarithmic => {
            let lxs: Vec<f64> = xs.iter().map(|x| x.ln()).collect();
            let (m, b) = ols_line(&lxs, &ys);
            (0..n * 2)
                .map(|step| {
                    let idx = (step as f64) * (n - 1) as f64 / ((n * 2 - 1) as f64);
                    let x = idx + 1.0;
                    (idx as f32, (m * x.ln() + b) as f32)
                })
                .collect()
        }
        TrendlineKind::Power => {
            let pairs: Vec<(f64, f64)> = xs
                .iter()
                .zip(&ys)
                .filter(|(_, y)| **y > 0.0)
                .map(|(x, y)| (x.ln(), y.ln()))
                .collect();
            let px: Vec<f64> = pairs.iter().map(|p| p.0).collect();
            let py: Vec<f64> = pairs.iter().map(|p| p.1).collect();
            let (m, b) = ols_line(&px, &py);
            (0..n * 2)
                .map(|step| {
                    let idx = (step as f64) * (n - 1) as f64 / ((n * 2 - 1) as f64);
                    let x = idx + 1.0;
                    (idx as f32, (b.exp() * x.powf(m)) as f32)
                })
                .collect()
        }
        TrendlineKind::Polynomial(deg) => {
            let coeffs = solve_poly(&xs, &ys, deg.clamp(2, 6) as usize);
            (0..n * 2)
                .map(|step| {
                    let idx = (step as f64) * (n - 1) as f64 / ((n * 2 - 1) as f64);
                    let x = idx + 1.0;
                    let y: f64 = coeffs
                        .iter()
                        .enumerate()
                        .map(|(p, c)| c * x.powi(p as i32))
                        .sum();
                    (idx as f32, y as f32)
                })
                .collect()
        }
    }
}

fn draw_trendlines_svg(
    spec: &ChartSpec,
    plot: PlotArea,
    cats: usize,
    max_left: f32,
    max_right: f32,
    theme: &Theme,
    out: &mut String,
) {
    let y_left = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    let y_right = spec.axes.iter().find(|a| a.pos == AxisPos::Right);
    for (s_idx, s) in spec.series.iter().enumerate() {
        if s.trendlines.is_empty() {
            continue;
        }
        let s_clr = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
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
