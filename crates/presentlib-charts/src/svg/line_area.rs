use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color, Theme};

use super::common::{
    Frame, PlotArea, SideMaxes, TickAxis, TickSide, category_count, draw_axis_titles,
    draw_grid_and_baseline, draw_ref_lines_svg, draw_trendlines_svg, draw_value_ticks,
    error_amount, fmt_num, label_visible, plot_rect,
};
use crate::math::map_axis_ratio;
use crate::series_color;

/// Plot geometry and value scale shared by every series of a line/area chart.
struct LineScale<'a> {
    plot: PlotArea,
    cats: usize,
    max_val: f32,
    y_axis: Option<&'a ChartAxis>,
}

impl LineScale<'_> {
    /// Horizontal centre of category `i`.
    fn x(&self, i: usize) -> f32 {
        self.plot.x + ((i as f32 + 0.5) / self.cats as f32) * self.plot.w
    }

    /// Vertical position of value `v`.
    fn y(&self, v: f32) -> f32 {
        self.plot.y + self.plot.h - map_axis_ratio(v, self.max_val, self.y_axis) * self.plot.h
    }
}

pub(super) fn render_line_area(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let (px, py, pw, ph) = plot_rect(frame, spec, true);
    let plot = PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    };
    let scale = LineScale {
        plot,
        cats: category_count(spec),
        max_val: spec
            .series
            .iter()
            .flat_map(|s| {
                s.values.iter().enumerate().map(|(i, v)| {
                    let (plus, _) = error_amount(s, i);
                    *v + plus
                })
            })
            .fold(0.0f32, f32::max)
            .max(1.0),
        y_axis: spec.axes.iter().find(|a| a.pos == AxisPos::Left),
    };

    draw_grid_and_baseline(plot, theme, out);
    draw_value_ticks(
        plot,
        TickAxis {
            max_val: scale.max_val,
            axis: scale.y_axis,
            side: TickSide::Left,
        },
        false,
        theme,
        out,
    );
    draw_axis_titles(spec, frame, plot, theme, out);
    for (s_idx, s) in spec.series.iter().enumerate() {
        draw_series(
            spec,
            &scale,
            s,
            series_color(spec, theme, s, s_idx),
            theme,
            out,
        );
    }
    draw_trendlines_svg(
        spec,
        plot,
        scale.cats,
        SideMaxes::shared(scale.max_val),
        theme,
        out,
    );
    draw_ref_lines_svg(spec, plot, scale.max_val, theme, out);
    draw_category_labels(spec, &scale, theme, out);
}

/// One series: optional area fill, the line, point markers and value labels.
fn draw_series(
    spec: &ChartSpec,
    scale: &LineScale<'_>,
    s: &ChartSeries,
    clr: Color,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        h: ph,
    } = scale.plot;
    let mut pts = String::new();
    for (i, &v) in s.values.iter().enumerate() {
        pts.push_str(&format!("{:.2},{:.2} ", scale.x(i), scale.y(v)));
    }
    if matches!(spec.kind, ChartKind::Area | ChartKind::StackedArea) && !s.values.is_empty() {
        let cats = scale.cats as f32;
        let first_x = px + (0.5 / cats) * pw;
        let last_x = px + ((s.values.len() as f32 - 0.5) / cats) * pw;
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
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    for (i, &v) in s.values.iter().enumerate() {
        let (cx, cy) = (scale.x(i), scale.y(v));
        out.push_str(&format!(
            "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
            clr.to_css()
        ));
        if label_visible(spec, s, i) {
            out.push_str(&format!(
                "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"8.5\" fill=\"{}\">{}</text>\n",
                (cy - 6.0).max(py + 8.0),
                xml_escape(&theme.body_font),
                text_clr.to_css(),
                fmt_num(v)
            ));
        }
    }
}

fn draw_category_labels(spec: &ChartSpec, scale: &LineScale<'_>, theme: &Theme, out: &mut String) {
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    for (i, cat) in spec.categories.iter().enumerate() {
        out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
            scale.x(i),
            scale.plot.y + scale.plot.h + 14.0,
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(cat)
        ));
    }
}
