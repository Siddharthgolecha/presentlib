use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartSeries, ChartSpec, Color, Theme};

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

/// Plot rectangle `(x, y, width, height)` inside `frame`, leaving room for axis labels.
pub(super) fn plot_rect(frame: Frame) -> (f32, f32, f32, f32) {
    let pad_l = 24.0;
    let pad_r = 12.0;
    let pad_t = 12.0;
    let pad_b = 22.0;
    (
        frame.x + pad_l,
        frame.y + pad_t,
        (frame.width - pad_l - pad_r).max(20.0),
        (frame.height - pad_t - pad_b).max(20.0),
    )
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

/// Sum of all series values at category `idx`.
pub(super) fn category_sum(spec: &ChartSpec, idx: usize) -> f32 {
    spec.series.iter().map(|s| value_at(s, idx)).sum::<f32>()
}

/// Axis maximum shared by the bar and column renderers.
///
/// 100%-stacked charts always span `0..1`; stacked charts use the tallest stack; clustered charts
/// use the largest single value. The result is at least 1.
pub(super) fn bar_axis_max(spec: &ChartSpec, cats: usize, stacked: bool, pct100: bool) -> f32 {
    if pct100 {
        1.0
    } else if stacked {
        (0..cats)
            .map(|c| category_sum(spec, c))
            .fold(0.0f32, f32::max)
            .max(1.0)
    } else {
        spec.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    }
}

pub(super) fn draw_grid_and_baseline(
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
    theme: &Theme,
    out: &mut String,
) {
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

pub(super) fn draw_ref_lines_svg(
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

pub(super) fn fmt_num(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.1}", v)
    }
}

pub(super) fn draw_trendlines_svg(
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
