use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, Point, Stacking, TickSide, TrendScale, category_axis_visible, category_count,
    category_totals, draw_axis_titles, draw_category_axis, draw_ref_lines_svg, draw_trendlines_svg,
    draw_value_axis, label_format, label_visible, plot_rect, stack_segment, value_at, value_label,
};
use crate::axis::ValueAxis;
use crate::{contrasting_text, series_color};

/// Geometry and mode shared by every category group of a column chart.
struct ColumnLayout {
    plot: PlotArea,
    group_w: f32,
    axis: ValueAxis,
    stacking: Stacking,
    addressable: bool,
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
        axis: ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme)),
        stacking,
        addressable: frame.addressable,
    };

    draw_value_axis(plot, layout.axis, TickSide::Left, theme, out);
    let show_categories = category_axis_visible(spec, AxisPos::Bottom);
    if show_categories {
        draw_category_axis(plot, AxisPos::Bottom, layout.axis, theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    for c_idx in 0..cats {
        if stacking.is_stacked() {
            draw_stacked_group(spec, &layout, c_idx, theme, out);
        } else {
            draw_clustered_group(spec, &layout, c_idx, theme, out);
        }
        if show_categories {
            draw_category_label(spec, &layout, c_idx, theme, out);
        }
    }
    let trend_scale = TrendScale {
        plot,
        cats,
        axes: [layout.axis; 2],
    };
    draw_trendlines_svg(spec, trend_scale, theme, out);
    draw_ref_lines_svg(spec, plot, layout.axis, theme, out);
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
    let totals = category_totals(spec, c_idx);
    let mut ends = [0.0; 2];
    for (s_idx, s) in spec.series.iter().enumerate() {
        open_mark(layout, s_idx, c_idx, out);
        let v = value_at(s, c_idx);
        let (start, end) = stack_segment(v, &mut ends, totals, layout.stacking.is_percent());
        let start = layout.axis.ratio(start);
        let end = layout.axis.ratio(end);
        let bh = (end - start).abs() * ph;
        let cur_y = py + (1.0 - end.max(start)) * ph;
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
                label_format(spec, s),
                contrasting_text(clr),
                theme,
                out,
            );
        }
        close_mark(layout, out);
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
        open_mark(layout, s_idx, c_idx, out);
        let v = value_at(s, c_idx);
        let start = layout.axis.ratio(0.0);
        let end = layout.axis.ratio(v);
        let top = py + (1.0 - end.max(start)) * ph;
        let bh = (end - start).abs() * ph;
        let clr = series_color(spec, theme, s, s_idx);
        let rect_w = (bw - 2.0).max(2.0);
        let rect_x = gx + s_idx as f32 * bw;
        out.push_str(&format!(
            "  <rect x=\"{rect_x:.2}\" y=\"{top:.2}\" width=\"{rect_w:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, c_idx) {
            let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
            value_label(
                Point::new(rect_x + rect_w * 0.5, (top - 7.0).max(py + 4.0)),
                v,
                label_format(spec, s),
                text,
                theme,
                out,
            );
        }
        close_mark(layout, out);
    }
}

fn open_mark(layout: &ColumnLayout, series: usize, category: usize, out: &mut String) {
    if layout.addressable {
        out.push_str(&format!(
            "<g data-pl-series=\"{series}\" data-pl-category=\"{category}\">"
        ));
    }
}

fn close_mark(layout: &ColumnLayout, out: &mut String) {
    if layout.addressable {
        out.push_str("</g>");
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
