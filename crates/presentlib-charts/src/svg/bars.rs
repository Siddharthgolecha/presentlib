use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, Point, Stacking, TickSide, bar_thickness, category_axis_visible,
    category_count, category_totals, draw_axis_titles, draw_category_axis, draw_value_axis,
    fmt_label, label_format, label_visible, stack_segment, title_rooms,
};
use super::error_bars::ErrorBars;
use super::text::{ChartText, LabelAnchor, SMALL_FONT};
use crate::axis::{ValueAxis, error_amount, horizontal_reference_ratio};

const REFERENCE_LABEL_GAP: f32 = 3.0;
use crate::{category_point_color, contrasting_text, series_color};

/// Geometry and mode shared by every row of a horizontal bar chart.
struct BarLayout {
    /// Right edge of the category-label column.
    label_right: f32,
    label_width: f32,
    /// Left edge and width of the plot.
    px: f32,
    pw: f32,
    /// Top edge of the first row.
    py: f32,
    row_slot: f32,
    frame: Frame,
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
    if let Some(rect) = super::common::authored_plot_rect(frame, spec) {
        return rect;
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
    outer_frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let (left_room, bottom_room) = title_rooms(spec);
    let inner = Frame {
        x: frame.x + left_room,
        width: frame.width - left_room,
        ..frame
    };
    let cats = category_count(spec);
    let (px, mut py, pw, mut ph) = if let Some(plot) = crate::axis::reference_plot(spec) {
        (
            outer_frame.x + outer_frame.width * plot.x,
            outer_frame.y + outer_frame.height * plot.y,
            outer_frame.width * plot.w,
            outer_frame.height * plot.h,
        )
    } else {
        bar_plot_rect(spec, outer_frame, inner, bottom_room)
    };
    let axis = ValueAxis::resolve_with_theme(spec, AxisPos::Bottom, Some(theme));
    if spec.ref_lines.iter().any(|reference| {
        reference
            .label
            .as_deref()
            .is_some_and(|label| !label.trim().is_empty())
            && horizontal_reference_ratio(reference, axis).is_some()
    }) {
        // Use the existing top margin first. On shorter charts, reserve room above the plot.
        let top = frame.y + SMALL_FONT + REFERENCE_LABEL_GAP;
        let inset = if spec.plot_area.is_some() {
            0.0
        } else {
            (top - py).clamp(0.0, ph * 0.5)
        };
        py += inset;
        ph -= inset;
    }
    let stacking = match spec.kind {
        ChartKind::StackedBar100 => Stacking::Percent100,
        ChartKind::StackedBar => Stacking::Stacked,
        _ => Stacking::Clustered,
    };
    let layout = BarLayout {
        frame: outer_frame,
        label_right: (px - 6.0).max(inner.x),
        label_width: (px - 6.0 - inner.x).max(1.0),
        px,
        pw,
        py,
        row_slot: ph / cats as f32,
        categories: cats,
        axis,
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
    let mut errors = ErrorBars::new(theme, frame.addressable, true);
    for c_idx in 0..cats {
        if show_categories
            && super::common::category_label_interval(spec, AxisPos::Left)
                .is_none_or(|n| c_idx.is_multiple_of(n))
        {
            draw_row_label(spec, &layout, c_idx, text, out);
        }
        draw_row_segments(spec, &layout, c_idx, text, out, &mut errors);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    draw_references(spec, plot, axis, outer_frame, theme, out);
    errors.append(out);
}

fn draw_references(
    spec: &ChartSpec,
    plot: PlotArea,
    axis: ValueAxis,
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = plot;
    for reference in &spec.ref_lines {
        let Some(ratio) = horizontal_reference_ratio(reference, axis) else {
            continue;
        };
        let x = px + pw * ratio;
        let bottom = py + ph;
        let color = reference
            .color
            .as_deref()
            .and_then(|c| theme.resolve_color(c))
            .unwrap_or(Color::DEFAULT_MUTED)
            .to_css();
        let dash = if reference.dashed {
            " stroke-dasharray=\"4,3\""
        } else {
            ""
        };
        out.push_str(&format!("  <line class=\"chart-reference-line\" x1=\"{x:.2}\" x2=\"{x:.2}\" y1=\"{py:.2}\" y2=\"{bottom:.2}\" stroke=\"{color}\" stroke-width=\"1.2\"{dash}/>\n"));
        if let Some(label) = &reference.label {
            let right = ratio <= 0.85;
            let x = x + if right { 2.0 } else { -2.0 };
            let anchor = if right { "start" } else { "end" };
            out.push_str(&format!("  <text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" font-family=\"{}\" font-size=\"{SMALL_FONT}\" fill=\"{color}\">{}</text>\n",
                (py - REFERENCE_LABEL_GAP).max(frame.y + SMALL_FONT), xml_escape(&theme.body_font), xml_escape(label)));
        }
    }
}

fn draw_row_label(
    spec: &ChartSpec,
    layout: &BarLayout,
    c_idx: usize,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let Some(cat) = spec.categories.get(c_idx) else {
        return;
    };
    let theme = text.theme;
    let size = (crate::HORIZONTAL_CATEGORY_FONT_SZ as f32 / 100.0).min(layout.row_slot);
    let width = text.natural_width(cat, size);
    // Small font-metric differences at the width limit should not lose a word.
    let (cat, size) = if width <= layout.label_width + 0.05 {
        (std::borrow::Cow::Borrowed(cat.as_str()), size.to_string())
    } else if layout.label_width >= width * 0.95 {
        let fitted = size * layout.label_width / width;
        (
            std::borrow::Cow::Borrowed(cat.as_str()),
            format!("{fitted:.2}"),
        )
    } else {
        (
            text.abbreviate_tick(cat, size, layout.label_width),
            size.to_string(),
        )
    };
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let ry = layout.row_top(c_idx);
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">{}</text>\n",
        layout.label_right,
        ry + layout.row_slot * 0.5,
        xml_escape(&theme.body_font),
        size,
        text_clr.to_css(),
        xml_escape(&cat)
    ));
}

/// The bars (and optional value labels) of one category row.
fn draw_row_segments(
    spec: &ChartSpec,
    layout: &BarLayout,
    c_idx: usize,
    text: &mut ChartText<'_>,
    out: &mut String,
    errors: &mut ErrorBars,
) {
    let theme = text.theme;
    let ry = layout.row_top(c_idx);
    let bars = if layout.stacking.is_stacked() {
        1
    } else {
        spec.series.len()
    };
    let thickness = bar_thickness(layout.row_slot, bars, spec.gap_width);
    let by = ry + (layout.row_slot - thickness * bars as f32) * 0.5;
    let totals = category_totals(spec, c_idx);
    let mut ends = [0.0; 2];
    for (s_idx, s) in spec.series.iter().enumerate() {
        super::common::open_mark(out, layout.frame.addressable, s_idx, Some(c_idx));
        let Some(v) = s.values.get(c_idx).copied().filter(|v| v.is_finite()) else {
            super::common::close_mark(out, layout.frame.addressable);
            continue;
        };
        let (start, end, seg_y) = if layout.stacking.is_stacked() {
            let (start, end) = stack_segment(v, &mut ends, totals, layout.stacking.is_percent());
            (start, end, by)
        } else {
            (0.0, v, by + (bars - 1 - s_idx) as f32 * thickness)
        };
        let seg_h = thickness;
        let divisor = if layout.stacking.is_percent() {
            totals[usize::from(v >= 0.0)]
        } else {
            1.0
        };
        errors.point(
            (s_idx, s),
            c_idx,
            seg_y + seg_h * 0.5,
            end,
            divisor,
            |value| layout.px + layout.axis.ratio_f64(value) * layout.pw,
        );
        let start = layout.axis.ratio(start);
        let end = layout.axis.ratio(end);
        let sx = layout.px + start.min(end) * layout.pw;
        let bw = (end - start).abs() * layout.pw;
        let clr = category_point_color(spec, theme, c_idx)
            .unwrap_or_else(|| series_color(spec, theme, s, s_idx));
        out.push_str(&format!(
            "  <rect x=\"{sx:.2}\" y=\"{seg_y:.2}\" width=\"{bw:.2}\" height=\"{seg_h:.2}\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, c_idx) {
            let label_color = s
                .label_color
                .as_deref()
                .or(spec.data_labels.color.as_deref())
                .and_then(|c| theme.resolve_color(c));
            if layout.stacking.is_stacked() {
                super::common::value_label(
                    Point::new(sx + bw * 0.5, seg_y + seg_h * 0.5),
                    v,
                    label_format(spec, s),
                    label_color.unwrap_or_else(|| contrasting_text(clr)),
                    layout.frame,
                    text,
                    out,
                );
            } else {
                // Match PowerPoint clustered horizontal bar data labels (`outEnd`): outside the bar end.
                let text_clr = label_color
                    .unwrap_or_else(|| theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT));
                let (plus, minus) = error_amount(s, c_idx);
                let center = f64::from(v);
                let label_at = if v >= 0.0 {
                    center + plus
                } else if s
                    .error_bars
                    .as_ref()
                    .is_some_and(|bars| bars.both_directions)
                {
                    center - minus
                } else {
                    center
                };
                let edge = layout.px + layout.axis.ratio_f64(label_at) * layout.pw;
                let (lx, anchor) = if v < 0.0 {
                    (edge - 4.0, LabelAnchor::Right)
                } else {
                    (edge + 4.0, LabelAnchor::Left)
                };
                text.draw_data_label(
                    &fmt_label(v, label_format(spec, s)),
                    Point::new(lx, seg_y + seg_h * 0.5),
                    anchor,
                    layout.frame,
                    text_clr,
                    out,
                );
            }
        }
        super::common::close_mark(out, layout.frame.addressable);
    }
}
