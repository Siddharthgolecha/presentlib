use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, Point, SideMaxes, Stacking, TickAxis, TickSide, bar_axis_max, category_count,
    category_sum, draw_axis_titles, draw_grid_and_baseline, draw_ref_lines_svg,
    draw_trendlines_svg, draw_value_ticks, label_visible, plot_rect, value_at, value_label,
};
use crate::{contrasting_text, series_color};

/// Geometry and mode shared by every category group of a column chart.
struct ColumnLayout {
    plot: PlotArea,
    group_w: f32,
    max_val: f32,
    stacking: Stacking,
}

pub(super) fn render_columns(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let (px, py, pw, ph) = plot_rect(frame, spec, true);
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let cats = category_count(spec);
    let stacking = match spec.kind {
        ChartKind::StackedColumn100 => Stacking::Percent100,
        ChartKind::StackedColumn => Stacking::Stacked,
        _ => Stacking::Clustered,
    };
    let layout = ColumnLayout {
        plot,
        group_w: pw / cats as f32,
        max_val: bar_axis_max(spec, cats, stacking),
        stacking,
    };

    draw_grid_and_baseline(plot, theme, out);
    draw_value_ticks(
        plot,
        TickAxis {
            max_val: layout.max_val,
            axis: spec.axes.iter().find(|a| a.pos == AxisPos::Left),
            side: TickSide::Left,
        },
        stacking.is_percent(),
        theme,
        out,
    );
    draw_axis_titles(spec, frame, plot, theme, out);
    for c_idx in 0..cats {
        if stacking.is_stacked() {
            draw_stacked_group(spec, &layout, c_idx, theme, out);
        } else {
            draw_clustered_group(spec, &layout, c_idx, theme, out);
        }
        draw_category_label(spec, &layout, c_idx, theme, out);
    }
    draw_trendlines_svg(
        spec,
        plot,
        cats,
        SideMaxes::shared(layout.max_val),
        theme,
        out,
    );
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
        let bh = if layout.stacking.is_percent() {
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
        if label_visible(spec, s, c_idx) {
            // As in the `.pptx`, labels show the raw value even on 100%-stacked charts.
            value_label(
                Point::new(bx + bw * 0.5, cur_y + bh * 0.5),
                v,
                contrasting_text(clr),
                theme,
                out,
            );
        }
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
        let v = value_at(s, c_idx);
        let bh = (v / layout.max_val) * ph;
        let clr = series_color(spec, theme, s, s_idx);
        let rect_w = (bw - 2.0).max(2.0);
        let rect_x = gx + s_idx as f32 * bw;
        out.push_str(&format!(
            "  <rect x=\"{rect_x:.2}\" y=\"{:.2}\" width=\"{rect_w:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
            py + ph - bh,
            clr.to_css()
        ));
        if label_visible(spec, s, c_idx) {
            let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
            value_label(
                Point::new(rect_x + rect_w * 0.5, (py + ph - bh - 7.0).max(py + 4.0)),
                v,
                text,
                theme,
                out,
            );
        }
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
