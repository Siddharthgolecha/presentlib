use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, Stacking, TickSide, category_axis_visible, category_count, category_totals,
    draw_axis_titles, draw_category_axis, draw_value_axis, fmt_label, label_format, label_visible,
    stack_segment, title_rooms, value_at,
};
use crate::axis::ValueAxis;
use crate::{contrasting_text, series_color};

/// Geometry and mode shared by every row of a horizontal bar chart.
struct BarLayout {
    /// Right edge of the category-label column.
    label_right: f32,
    /// Left edge and width of the plot.
    px: f32,
    pw: f32,
    /// Top edge of the first row.
    py: f32,
    row_slot: f32,
    addressable: bool,
    categories: usize,
    axis: ValueAxis,
    stacking: Stacking,
}

impl BarLayout {
    fn row_top(&self, category: usize) -> f32 {
        // The native category axis starts with the first category at the bottom.
        self.py + (self.categories - 1 - category) as f32 * self.row_slot
    }
}

/// Whether value labels are drawn beyond the bar ends (clustered bars only).
fn has_outside_labels(spec: &ChartSpec) -> bool {
    !matches!(spec.kind, ChartKind::StackedBar | ChartKind::StackedBar100)
        && (spec.data_labels.visible
            || spec
                .series
                .iter()
                .any(|s| s.show_values == Some(true) || !s.label_points.is_empty()))
}

/// Plot rectangle `(x, y, width, height)`: authored when the spec has a plot area, otherwise
/// what is left of `inner` after the category-label column and the bottom axis room.
fn bar_plot_rect(
    spec: &ChartSpec,
    frame: Frame,
    inner: Frame,
    bottom_room: f32,
) -> (f32, f32, f32, f32) {
    if let Some(pa) = spec.plot_area
        && pa.x.is_finite()
        && pa.y.is_finite()
        && pa.w.is_finite()
        && pa.h.is_finite()
    {
        return (
            frame.x + frame.width * pa.x.clamp(0.0, 0.9),
            frame.y + frame.height * pa.y.clamp(0.0, 0.9),
            (frame.width * pa.w.clamp(0.05, 1.0)).max(30.0),
            (frame.height * pa.h.clamp(0.05, 1.0)).max(20.0),
        );
    }
    let lbl_w = if spec.categories.is_empty() {
        8.0
    } else {
        (inner.width * 0.25).clamp(64.0, 110.0)
    };
    let right_pad = if has_outside_labels(spec) { 28.0 } else { 14.0 };
    (
        inner.x + lbl_w + 6.0,
        inner.y + 8.0,
        (inner.width - lbl_w - right_pad).max(30.0),
        (inner.height - 30.0 - bottom_room).max(20.0),
    )
}

pub(super) fn render_horizontal_bars(
    spec: &ChartSpec,
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) {
    let (left_room, bottom_room) = title_rooms(spec);
    let inner = Frame {
        x: frame.x + left_room,
        width: frame.width - left_room,
        ..frame
    };
    let cats = category_count(spec);
    let (px, py, pw, ph) = bar_plot_rect(spec, frame, inner, bottom_room);
    let stacking = match spec.kind {
        ChartKind::StackedBar100 => Stacking::Percent100,
        ChartKind::StackedBar => Stacking::Stacked,
        _ => Stacking::Clustered,
    };
    let layout = BarLayout {
        addressable: frame.addressable,
        label_right: (px - 6.0).max(inner.x),
        px,
        pw,
        py,
        row_slot: ph / cats as f32,
        categories: cats,
        axis: ValueAxis::resolve_with_theme(spec, AxisPos::Bottom, Some(theme)),
        stacking,
    };

    let plot = PlotArea {
        x: layout.px,
        y: layout.py,
        w: layout.pw,
        h: ph,
    };
    draw_value_axis(plot, layout.axis, TickSide::Bottom, theme, out);
    let show_categories = category_axis_visible(spec, AxisPos::Left);
    if show_categories {
        draw_category_axis(plot, AxisPos::Left, layout.axis, theme, out);
    }
    for c_idx in 0..cats {
        if show_categories {
            draw_row_label(spec, &layout, c_idx, theme, out);
        }
        draw_row_segments(spec, &layout, c_idx, theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
}

fn draw_row_label(
    spec: &ChartSpec,
    layout: &BarLayout,
    c_idx: usize,
    theme: &Theme,
    out: &mut String,
) {
    let Some(cat) = spec.categories.get(c_idx) else {
        return;
    };
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let ry = layout.row_top(c_idx);
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.5\" fill=\"{}\">{}</text>\n",
        layout.label_right,
        ry + layout.row_slot * 0.5,
        xml_escape(&theme.body_font),
        text_clr.to_css(),
        xml_escape(cat)
    ));
}

/// The bars (and optional value labels) of one category row.
fn draw_row_segments(
    spec: &ChartSpec,
    layout: &BarLayout,
    c_idx: usize,
    theme: &Theme,
    out: &mut String,
) {
    let ry = layout.row_top(c_idx);
    let bh = (layout.row_slot * 0.68).max(8.0);
    let by = ry + (layout.row_slot - bh) * 0.5;
    let series_count = spec.series.len().max(1) as f32;
    let totals = category_totals(spec, c_idx);
    let mut ends = [0.0; 2];
    for (s_idx, s) in spec.series.iter().enumerate() {
        super::common::open_mark(out, layout.addressable, s_idx, Some(c_idx));
        let v = value_at(s, c_idx);
        let (start, end, seg_y, seg_h) = if layout.stacking.is_stacked() {
            let (start, end) = stack_segment(v, &mut ends, totals, layout.stacking.is_percent());
            (start, end, by, bh)
        } else {
            (
                0.0,
                v,
                by + s_idx as f32 * (bh / series_count),
                (bh / series_count - 1.5).max(3.0),
            )
        };
        let start = layout.axis.ratio(start);
        let end = layout.axis.ratio(end);
        let sx = layout.px + start.min(end) * layout.pw;
        let bw = (end - start).abs() * layout.pw;
        let clr = series_color(spec, theme, s, s_idx);
        out.push_str(&format!(
            "  <rect x=\"{sx:.2}\" y=\"{seg_y:.2}\" width=\"{bw:.2}\" height=\"{seg_h:.2}\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, c_idx) {
            if layout.stacking.is_stacked() {
                if bw >= 20.0 {
                    out.push_str(&format!(
                        "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                        sx + bw * 0.5,
                        seg_y + seg_h * 0.5,
                        xml_escape(&theme.body_font),
                        contrasting_text(clr).to_css(),
                        xml_escape(&fmt_label(v, label_format(spec, s)))
                    ));
                }
            } else {
                // Match PowerPoint clustered horizontal bar data labels (`outEnd`): outside the bar end.
                let text_clr = s
                    .label_color
                    .as_deref()
                    .or(spec.data_labels.color.as_deref())
                    .and_then(|c| theme.resolve_color(c))
                    .unwrap_or_else(|| theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT));
                let (lx, anchor) = if v < 0.0 {
                    (sx - 4.0, "end")
                } else {
                    (sx + bw + 4.0, "start")
                };
                out.push_str(&format!(
                    "  <text x=\"{lx:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                    seg_y + seg_h * 0.5,
                    xml_escape(&theme.body_font),
                    text_clr.to_css(),
                    xml_escape(&fmt_label(v, label_format(spec, s)))
                ));
            }
        }
        super::common::close_mark(out, layout.addressable);
    }
}
