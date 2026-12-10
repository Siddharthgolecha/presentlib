use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, bar_axis_max, category_count, category_sum, draw_grid_and_baseline,
    draw_ref_lines_svg, draw_trendlines_svg, plot_rect, value_at,
};
use crate::series_color;

/// Geometry and mode shared by every category group of a column chart.
struct ColumnLayout {
    plot: PlotArea,
    group_w: f32,
    max_val: f32,
    stacked: bool,
    pct100: bool,
}

pub(super) fn render_columns(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let (px, py, pw, ph) = plot_rect(frame);
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let cats = category_count(spec);
    let stacked = matches!(
        spec.kind,
        ChartKind::StackedColumn | ChartKind::StackedColumn100
    );
    let pct100 = spec.kind == ChartKind::StackedColumn100;
    let layout = ColumnLayout {
        plot,
        group_w: pw / cats as f32,
        max_val: bar_axis_max(spec, cats, stacked, pct100),
        stacked,
        pct100,
    };

    draw_grid_and_baseline(px, py, pw, ph, theme, out);
    for c_idx in 0..cats {
        if layout.stacked {
            draw_stacked_group(spec, &layout, c_idx, theme, out);
        } else {
            draw_clustered_group(spec, &layout, c_idx, theme, out);
        }
        draw_category_label(spec, &layout, c_idx, theme, out);
    }
    draw_trendlines_svg(spec, plot, cats, layout.max_val, layout.max_val, theme, out);
    draw_ref_lines_svg(spec, plot, layout.max_val, theme, out);
}

/// One category's stacked segments, growing upwards from the baseline.
fn draw_stacked_group(
    spec: &ChartSpec,
    layout: &ColumnLayout,
    c_idx: usize,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        h: ph,
        ..
    } = layout.plot;
    let group_w = layout.group_w;
    let bw = group_w * 0.62;
    let bx = px + c_idx as f32 * group_w + (group_w - bw) * 0.5;
    let col_sum = category_sum(spec, c_idx).max(0.0001);
    let mut cur_y = py + ph;
    for (s_idx, s) in spec.series.iter().enumerate() {
        let v = value_at(s, c_idx);
        if v <= 0.0 {
            continue;
        }
        let bh = if layout.pct100 {
            (v / col_sum) * ph
        } else {
            (v / layout.max_val) * ph
        };
        cur_y -= bh;
        let clr = series_color(spec, theme, s, s_idx);
        out.push_str(&format!(
            "  <rect x=\"{bx:.2}\" y=\"{cur_y:.2}\" width=\"{bw:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
    }
}

/// One category's side-by-side series columns.
fn draw_clustered_group(
    spec: &ChartSpec,
    layout: &ColumnLayout,
    c_idx: usize,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        h: ph,
        ..
    } = layout.plot;
    let group_w = layout.group_w;
    let gx = px + c_idx as f32 * group_w + group_w * 0.14;
    let bw = (group_w * 0.72) / spec.series.len().max(1) as f32;
    for (s_idx, s) in spec.series.iter().enumerate() {
        let bh = (value_at(s, c_idx) / layout.max_val) * ph;
        let clr = series_color(spec, theme, s, s_idx);
        out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
            gx + s_idx as f32 * bw,
            py + ph - bh,
            (bw - 2.0).max(2.0),
            clr.to_css()
        ));
    }
}

fn draw_category_label(
    spec: &ChartSpec,
    layout: &ColumnLayout,
    c_idx: usize,
    theme: &Theme,
    out: &mut String,
) {
    let cat = spec.categories.get(c_idx).map(|s| s.as_str()).unwrap_or("");
    if cat.is_empty() {
        return;
    }
    let PlotArea {
        x: px,
        y: py,
        h: ph,
        ..
    } = layout.plot;
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
        px + (c_idx as f32 + 0.5) * layout.group_w,
        py + ph + 14.0,
        xml_escape(&theme.body_font),
        muted.to_css(),
        xml_escape(cat)
    ));
}
