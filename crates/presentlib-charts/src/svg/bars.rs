use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, Stacking, TickSide, category_count, category_totals, draw_axis_titles,
    draw_category_axis, draw_value_axis, fmt_num, label_visible, stack_segment, title_rooms,
    value_at,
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

pub(super) fn render_horizontal_bars(
    spec: &ChartSpec,
    frame: Frame,
    theme: &Theme,
    out: &mut String,
) {
    let (left_room, bottom_room) = title_rooms(spec);
    let Frame {
        x,
        y,
        width,
        height,
    } = Frame {
        x: frame.x + left_room,
        width: frame.width - left_room,
        ..frame
    };
    let cats = category_count(spec);
    let lbl_w = if spec.categories.is_empty() {
        8.0
    } else {
        (width * 0.25).clamp(64.0, 110.0)
    };
    // Room under the rows for the value numbers (14) and the value-axis title.
    let ph = (height - 30.0 - bottom_room).max(20.0);
    let stacking = match spec.kind {
        ChartKind::StackedBar100 => Stacking::Percent100,
        ChartKind::StackedBar => Stacking::Stacked,
        _ => Stacking::Clustered,
    };
    let layout = BarLayout {
        label_right: x + lbl_w,
        px: x + lbl_w + 6.0,
        pw: (width - lbl_w - 14.0).max(30.0),
        py: y + 8.0,
        row_slot: ph / cats as f32,
        categories: cats,
        axis: ValueAxis::resolve(spec, AxisPos::Bottom),
        stacking,
    };

    let plot = PlotArea {
        x: layout.px,
        y: layout.py,
        w: layout.pw,
        h: ph,
    };
    draw_value_axis(plot, layout.axis, TickSide::Bottom, theme, out);
    let show_categories = draw_category_axis(spec, plot, AxisPos::Left, layout.axis, theme, out);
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
        if label_visible(spec, s, c_idx) && bw >= 20.0 {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                sx + bw * 0.5,
                seg_y + seg_h * 0.5,
                xml_escape(&theme.body_font),
                contrasting_text(clr).to_css(),
                fmt_num(v)
            ));
        }
    }
}
