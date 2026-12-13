use presentlib_ir::text::xml_escape;
use presentlib_ir::{
    AxisPos, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color, SeriesKind, Theme,
};

use super::common::{
    Frame, PlotArea, Point, SideMaxes, TickAxis, TickSide, category_count, draw_axis_titles,
    draw_grid_and_baseline, draw_ref_lines_svg, draw_trendlines_svg, draw_value_ticks,
    label_visible, plot_rect, value_label,
};
use crate::math::map_axis_ratio;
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
struct ComboScale<'a> {
    plot: PlotArea,
    cats: usize,
    has_secondary: bool,
    max_left: f32,
    max_right: f32,
    y_left: Option<&'a ChartAxis>,
    y_right: Option<&'a ChartAxis>,
}

impl<'a> ComboScale<'a> {
    fn new(spec: &'a ChartSpec, frame: Frame) -> Self {
        let has_secondary = spec.series.iter().any(|s| s.secondary_axis);
        let (x, y, w, h) = plot_rect(frame, spec, true);
        let plot = PlotArea { x, y, w, h };
        let cats = category_count(spec);
        let y_left = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
        let y_right = spec.axes.iter().find(|a| a.pos == AxisPos::Right);
        Self {
            plot,
            cats,
            has_secondary,
            max_left: axis_max(spec, y_left, false),
            max_right: axis_max(spec, y_right, true),
            y_left,
            y_right,
        }
    }

    /// Maximum value and axis definition that apply to series `s`.
    fn axis_for(&self, s: &ChartSeries) -> (f32, Option<&'a ChartAxis>) {
        if s.secondary_axis {
            (self.max_right, self.y_right)
        } else {
            (self.max_left, self.y_left)
        }
    }

    /// Horizontal centre of category `i`.
    fn category_x(&self, i: usize) -> f32 {
        self.plot.x + ((i as f32 + 0.5) / self.cats as f32) * self.plot.w
    }

    /// Vertical position of value `v` on the axis that applies to series `s`.
    fn value_y(&self, v: f32, s: &ChartSeries) -> f32 {
        let (max_val, axis) = self.axis_for(s);
        self.plot.y + self.plot.h - map_axis_ratio(v, max_val, axis) * self.plot.h
    }
}

/// Axis maximum: the explicit axis setting, else the largest value on that axis (at least 1).
fn axis_max(spec: &ChartSpec, axis: Option<&ChartAxis>, secondary: bool) -> f32 {
    axis.and_then(|a| a.max).unwrap_or_else(|| {
        spec.series
            .iter()
            .filter(|s| s.secondary_axis == secondary)
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    })
}

pub(super) fn render_combo(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let scale = ComboScale::new(spec, frame);
    let plot = scale.plot;

    draw_grid_and_baseline(plot, theme, out);
    draw_axis_tick_labels(&scale, theme, out);
    draw_axis_titles(spec, frame, plot, theme, out);
    draw_columns(spec, &scale, theme, out);
    draw_areas_and_lines(spec, &scale, theme, out);
    draw_trendlines_svg(
        spec,
        plot,
        scale.cats,
        SideMaxes {
            left: scale.max_left,
            right: scale.max_right,
        },
        theme,
        out,
    );
    draw_ref_lines_svg(spec, plot, scale.max_left, theme, out);
    draw_category_labels(spec, &scale, theme, out);
}

/// Left (and, when present, right) axis numbers.
fn draw_axis_tick_labels(scale: &ComboScale<'_>, theme: &Theme, out: &mut String) {
    let left = TickAxis {
        max_val: scale.max_left,
        axis: scale.y_left,
        side: TickSide::Left,
    };
    let right = TickAxis {
        max_val: scale.max_right,
        axis: scale.y_right,
        side: TickSide::Right,
    };
    let sides = if scale.has_secondary {
        vec![left, right]
    } else {
        vec![left]
    };
    for ticks in sides {
        draw_value_ticks(scale.plot, ticks, false, theme, out);
    }
}

/// Clustered columns for every series that renders as a column.
fn draw_columns(spec: &ChartSpec, scale: &ComboScale<'_>, theme: &Theme, out: &mut String) {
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
            let s = &spec.series[s_idx];
            let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
            let (max_val, axis) = scale.axis_for(s);
            let bh = map_axis_ratio(v, max_val, axis) * ph;
            let clr = series_color(spec, theme, s, s_idx);
            let rect_w = (bw - 2.0).max(2.0);
            let rect_x = gx + slot as f32 * bw;
            out.push_str(&format!(
                "  <rect x=\"{rect_x:.2}\" y=\"{:.2}\" width=\"{rect_w:.2}\" height=\"{bh:.2}\" fill=\"{}\"/>\n",
                py + ph - bh,
                clr.to_css()
            ));
            if label_visible(spec, s, c_idx) {
                let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
                let ly = (py + ph - bh - 7.0).max(py + 4.0);
                value_label(Point::new(rect_x + rect_w * 0.5, ly), v, text, theme, out);
            }
        }
    }
}

/// Area series first, then line series, so lines draw on top of fills.
fn draw_areas_and_lines(spec: &ChartSpec, scale: &ComboScale<'_>, theme: &Theme, out: &mut String) {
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
    scale: &ComboScale<'_>,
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
        h: ph,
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
    if filled && !s.values.is_empty() {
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
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    for (i, &v) in s.values.iter().enumerate() {
        let (cx, cy) = (scale.category_x(i), scale.value_y(v, s));
        out.push_str(&format!(
            "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, i) {
            value_label(
                Point::new(cx, (cy - 8.0).max(py + 4.0)),
                v,
                text,
                theme,
                out,
            );
        }
    }
}

/// Category names under the x axis.
fn draw_category_labels(spec: &ChartSpec, scale: &ComboScale<'_>, theme: &Theme, out: &mut String) {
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
