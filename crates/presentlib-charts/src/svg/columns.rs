use presentlib_ir::{AxisPos, ChartKind, ChartSpec};

use super::common::{
    Frame, PlotArea, Point, Stacking, TickSide, TrendScale, category_axis_visible, category_count,
    category_totals, draw_axis_titles, draw_category_axis, draw_ref_lines_svg, draw_trendlines_svg,
    draw_value_axis, label_format, label_visible, plot_rect, stack_segment, value_label,
};
use super::error_bars::ErrorBars;
use super::text::ChartText;
use crate::axis::ValueAxis;
use crate::{category_point_color, contrasting_text, series_color};

/// Geometry and mode shared by every category group of a column chart.
struct ColumnLayout {
    plot: PlotArea,
    group_w: f32,
    cats: usize,
    axis: ValueAxis,
    stacking: Stacking,
    frame: Frame,
}

pub(super) fn render_columns(
    spec: &ChartSpec,
    frame: Frame,
    outer: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let (px, py, pw, ph) = plot_rect(frame, outer, spec, true);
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
    let axis_pos = crate::axis::primary_vertical_axis(spec);
    let layout = ColumnLayout {
        plot,
        group_w: pw / cats as f32,
        cats,
        axis: ValueAxis::resolve_with_theme(spec, axis_pos, Some(theme)),
        stacking,
        frame: outer,
    };

    draw_value_axis(
        spec,
        plot,
        layout.axis,
        TickSide::vertical(axis_pos),
        theme,
        out,
    );
    let show_categories = category_axis_visible(spec, AxisPos::Bottom);
    if show_categories {
        draw_category_axis(plot, AxisPos::Bottom, layout.axis, theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    let mut errors = ErrorBars::new(theme, frame.addressable, false);
    for c_idx in 0..cats {
        if stacking.is_stacked() {
            draw_stacked_group(spec, &layout, c_idx, text, out, &mut errors);
        } else {
            draw_clustered_group(spec, &layout, c_idx, text, out, &mut errors);
        }
    }
    if show_categories {
        draw_category_labels(spec, &layout, frame, text, out);
    }
    let trend_scale = TrendScale {
        plot,
        cats,
        axes: [layout.axis; 2],
    };
    draw_trendlines_svg(spec, trend_scale, theme, out);
    draw_ref_lines_svg(spec, plot, layout.axis, outer, text, out);
    errors.append(out);
}

/// One category's stacked segments, growing upwards from the baseline.
fn draw_stacked_group(
    spec: &ChartSpec,
    layout: &ColumnLayout,
    c_idx: usize,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    let theme = text.theme;
    let PlotArea {
        x: px,
        y: py,
        h: ph,
        ..
    } = layout.plot;
    let group_w = layout.group_w;
    let bw = super::common::bar_thickness(group_w, 1, spec.gap_width);
    let bx = px + category_slot(spec, layout, c_idx) * group_w + (group_w - bw) * 0.5;
    let totals = category_totals(spec, c_idx);
    let mut ends = [0.0; 2];
    for (s_idx, s) in spec.series.iter().enumerate() {
        open_mark(layout, s_idx, c_idx, out);
        let Some(v) = s.values.get(c_idx).copied().filter(|v| v.is_finite()) else {
            super::common::close_mark(out, layout.frame.addressable);
            continue;
        };
        let (start, end) = stack_segment(v, &mut ends, totals, layout.stacking.is_percent());
        let divisor = if layout.stacking.is_percent() {
            totals[usize::from(v >= 0.0)]
        } else {
            1.0
        };
        errors.point((s_idx, s), c_idx, bx + bw * 0.5, end, divisor, |value| {
            py + (1.0 - layout.axis.ratio(value)) * ph
        });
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
                super::common::series_label_color(spec, s, theme)
                    .unwrap_or_else(|| contrasting_text(clr)),
                layout.frame,
                text,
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
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars<'_>,
) {
    let theme = text.theme;
    let PlotArea {
        x: px,
        y: py,
        h: ph,
        ..
    } = layout.plot;
    let group_w = layout.group_w;
    let count = spec.series.len();
    let bw = super::common::bar_thickness(group_w, count, spec.gap_width);
    let center = px + (category_slot(spec, layout, c_idx) + 0.5) * group_w;
    let gx = center - bw * count as f32 / 2.0;
    for (s_idx, s) in spec.series.iter().enumerate() {
        open_mark(layout, s_idx, c_idx, out);
        let Some(v) = s.values.get(c_idx).copied().filter(|v| v.is_finite()) else {
            super::common::close_mark(out, layout.frame.addressable);
            continue;
        };
        let start = layout.axis.ratio(0.0);
        let end = layout.axis.ratio(v);
        let top = py + (1.0 - end.max(start)) * ph;
        let bh = (end - start).abs() * ph;
        let clr = category_point_color(spec, theme, c_idx)
            .unwrap_or_else(|| series_color(spec, theme, s, s_idx));
        let rect_x = gx + s_idx as f32 * bw;
        errors.set_column_color(Some(clr));
        errors.point((s_idx, s), c_idx, rect_x + bw * 0.5, v, 1.0, |value| {
            py + (1.0 - layout.axis.ratio(value)) * ph
        });
        out.push_str(&format!(
            "  <rect x=\"{rect_x:.2}\" y=\"{top:.2}\" width=\"{bw:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, c_idx) {
            let (label_y, color) =
                super::common::clustered_column_label(spec, s, theme, clr, (top, bh), py, v);
            value_label(
                Point::new(rect_x + bw * 0.5, label_y),
                v,
                label_format(spec, s),
                color,
                layout.frame,
                text,
                out,
            );
        }
        close_mark(layout, out);
    }
}

fn open_mark(layout: &ColumnLayout, series: usize, category: usize, out: &mut String) {
    if layout.frame.addressable {
        out.push_str(&format!(
            "<g data-pl-series=\"{series}\" data-pl-category=\"{category}\">"
        ));
    }
}

fn close_mark(layout: &ColumnLayout, out: &mut String) {
    if layout.frame.addressable {
        out.push_str("</g>");
    }
}

fn draw_category_labels(
    spec: &ChartSpec,
    layout: &ColumnLayout,
    frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let interval = super::common::category_label_interval(spec, AxisPos::Bottom).unwrap_or(1);
    let ticks: Vec<_> = spec
        .categories
        .iter()
        .enumerate()
        .map(|(index, label)| {
            (
                layout.plot.x + (category_slot(spec, layout, index) + 0.5) * layout.group_w,
                label.as_str(),
            )
        })
        .collect();
    text.draw_horizontal_ticks(
        &ticks,
        (frame.x, frame.x + frame.width),
        (layout.plot.y + layout.plot.h + 14.0 + super::common::category_label_extra_room(spec))
            .min(layout.frame.y + layout.frame.height - 2.0),
        Some(interval),
        false,
        out,
    );
}

fn category_slot(spec: &ChartSpec, layout: &ColumnLayout, index: usize) -> f32 {
    if spec.rtl {
        (layout.cats - 1 - index) as f32
    } else {
        index as f32
    }
}
