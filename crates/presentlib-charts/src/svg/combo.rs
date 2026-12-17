use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSeries, ChartSpec, Color, SeriesKind, Theme};

use super::common::{
    Frame, PlotArea, Point, TickSide, TrendScale, category_axis_visible, category_count,
    draw_axis_titles, draw_category_axis, draw_ref_lines_svg, draw_trendlines_svg, draw_value_axis,
    label_format, label_visible, plot_rect, value_label,
};
use crate::axis::ValueAxis;
use crate::series_color;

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

/// Shared geometry and value scales for a combo chart's plot area.
struct ComboScale {
    plot: PlotArea,
    cats: usize,
    has_secondary: bool,
    axes: [ValueAxis; 2],
    addressable: bool,
}

impl ComboScale {
    fn new(spec: &ChartSpec, frame: Frame, theme: &Theme) -> Self {
        let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
        let (x, y, w, h) = plot_rect(frame, spec, true);
        let plot = PlotArea { x, y, w, h };
        let cats = category_count(spec);
        Self {
            plot,
            cats,
            has_secondary,
            addressable: frame.addressable,
            axes: [
                ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme)),
                ValueAxis::resolve_with_theme(spec, AxisPos::Right, Some(theme)),
            ],
        }
    }

    fn axis_for(&self, series: &ChartSeries) -> ValueAxis {
        self.axes[usize::from(series.secondary_axis)]
    }

    /// Horizontal centre of category `i`.
    fn category_x(&self, i: usize) -> f32 {
        self.plot.x + ((i as f32 + 0.5) / self.cats as f32) * self.plot.w
    }

    /// Vertical position of value `v` on the axis that applies to series `s`.
    fn value_y(&self, v: f32, s: &ChartSeries) -> f32 {
        self.plot.y + self.plot.h - self.axis_for(s).ratio(v) * self.plot.h
    }
}

pub(super) fn render_combo(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let scale = ComboScale::new(spec, frame, theme);
    let plot = scale.plot;

    draw_value_axis(plot, scale.axes[0], TickSide::Left, theme, out);
    if scale.has_secondary {
        draw_value_axis(plot, scale.axes[1], TickSide::Right, theme, out);
    }
    let show_categories = category_axis_visible(spec, AxisPos::Bottom);
    if show_categories {
        draw_category_axis(plot, AxisPos::Bottom, scale.axes[0], theme, out);
    }
    draw_axis_titles(spec, frame, plot, theme, out);
    draw_columns(spec, &scale, theme, out);
    draw_areas_and_lines(spec, &scale, theme, out);
    let trend_scale = TrendScale {
        plot,
        cats: scale.cats,
        axes: scale.axes,
    };
    draw_trendlines_svg(spec, trend_scale, theme, out);
    draw_ref_lines_svg(spec, plot, scale.axes[0], theme, out);
    if show_categories {
        draw_category_labels(spec, &scale, theme, out);
    }
}

/// Clustered columns for every series that renders as a column.
fn draw_columns(spec: &ChartSpec, scale: &ComboScale, theme: &Theme, out: &mut String) {
    let col_indices: Vec<usize> = spec
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| effective_series_kind_svg(spec, s) == SeriesKind::Column)
        .map(|(i, _)| i)
        .collect();
    if col_indices.is_empty() {
        return;
    }
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = scale.plot;
    let group_w = pw / scale.cats as f32;
    let bw = (group_w * 0.72) / col_indices.len() as f32;
    for c_idx in 0..scale.cats {
        let gx = px + c_idx as f32 * group_w + group_w * 0.14;
        for (slot, &s_idx) in col_indices.iter().enumerate() {
            super::common::open_mark(out, scale.addressable, s_idx, Some(c_idx));
            let s = &spec.series[s_idx];
            let v = super::common::value_at(s, c_idx);
            let axis = scale.axis_for(s);
            let start = axis.ratio(0.0);
            let end = axis.ratio(v);
            let bh = (end - start).abs() * ph;
            let top = py + (1.0 - end.max(start)) * ph;
            let clr = series_color(spec, theme, s, s_idx);
            let rect_w = (bw - 2.0).max(2.0);
            let rect_x = gx + slot as f32 * bw;
            out.push_str(&format!(
                "  <rect x=\"{rect_x:.2}\" y=\"{top:.2}\" width=\"{rect_w:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            if label_visible(spec, s, c_idx) {
                let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
                let ly = (top - 7.0).max(py + 4.0);
                value_label(
                    Point::new(rect_x + rect_w * 0.5, ly),
                    v,
                    label_format(spec, s),
                    text,
                    theme,
                    out,
                );
            }
            super::common::close_mark(out, scale.addressable);
        }
    }
}

/// Area series first, then line series, so lines draw on top of fills.
fn draw_areas_and_lines(spec: &ChartSpec, scale: &ComboScale, theme: &Theme, out: &mut String) {
    for pass_kind in [SeriesKind::Area, SeriesKind::Line] {
        for (s_idx, s) in spec.series.iter().enumerate() {
            if effective_series_kind_svg(spec, s) == pass_kind {
                draw_line_series(spec, s_idx, scale, theme, out);
            }
        }
    }
}

/// One line series: translucent area fill for area series, the polyline and its point markers.
fn draw_line_series(
    spec: &ChartSpec,
    s_idx: usize,
    scale: &ComboScale,
    theme: &Theme,
    out: &mut String,
) {
    let s = &spec.series[s_idx];
    let clr = series_color(spec, theme, s, s_idx);
    let filled = effective_series_kind_svg(spec, s) == SeriesKind::Area;
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        ..
    } = scale.plot;
    let cats = scale.cats;
    let mut pts = String::new();
    for (i, &v) in s.values.iter().enumerate() {
        pts.push_str(&format!(
            "{:.2},{:.2} ",
            scale.category_x(i),
            scale.value_y(v, s)
        ));
    }
    super::common::open_mark(out, scale.addressable, s_idx, None);
    if filled && !s.values.is_empty() {
        let first_x = px + (0.5 / cats as f32) * pw;
        let last_x = px + ((s.values.len() as f32 - 0.5) / cats as f32) * pw;
        out.push_str(&format!(
            "  <polygon points=\"{first_x:.2},{:.2} {pts}{last_x:.2},{:.2}\" fill=\"{}\" opacity=\"0.24\"/>\n",
            scale.value_y(0.0, s),
            scale.value_y(0.0, s),
            clr.to_css()
        ));
    }
    out.push_str(&format!(
        "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>\n",
        clr.to_css()
    ));
    super::common::close_mark(out, scale.addressable);
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    for (i, &v) in s.values.iter().enumerate() {
        super::common::open_mark(out, scale.addressable, s_idx, Some(i));
        let (cx, cy) = (scale.category_x(i), scale.value_y(v, s));
        out.push_str(&format!(
            "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, i) {
            value_label(
                Point::new(cx, (cy - 8.0).max(py + 4.0)),
                v,
                label_format(spec, s),
                text,
                theme,
                out,
            );
        }
        super::common::close_mark(out, scale.addressable);
    }
}

/// Category names under the x axis.
fn draw_category_labels(spec: &ChartSpec, scale: &ComboScale, theme: &Theme, out: &mut String) {
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    let label_y = scale.plot.y + scale.plot.h + 14.0;
    for (i, cat) in spec.categories.iter().enumerate() {
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{label_y:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
            scale.category_x(i),
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(cat)
        ));
    }
}
