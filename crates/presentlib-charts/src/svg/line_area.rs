use super::common::{
    Frame, PlotArea, Point, TickSide, category_count, draw_axis_titles, draw_category_axis,
    draw_ref_lines_svg, draw_trendlines_svg, draw_value_axis, fmt_num, label_visible, plot_rect,
    value_at, value_label,
};
use crate::axis::ValueAxis;
use crate::{contrasting_text, series_color};
use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSeries, ChartSpec, Color, Theme};

/// Plot geometry and value scale shared by every series of a line/area chart.
struct LineScale {
    plot: PlotArea,
    cats: usize,
    stacked: bool,
    axis: ValueAxis,
}

impl LineScale {
    /// Horizontal centre of category `i`.
    fn x(&self, i: usize) -> f32 {
        let ratio = if self.stacked && self.cats > 1 {
            i as f32 / (self.cats - 1) as f32
        } else {
            (i as f32 + 0.5) / self.cats as f32
        };
        self.plot.x + ratio * self.plot.w
    }

    /// Vertical position of value `v`.
    fn y(&self, v: f32) -> f32 {
        self.plot.y + self.plot.h - self.axis.ratio(v) * self.plot.h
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
    let cats = category_count(spec);
    let stacked = spec.kind == ChartKind::StackedArea;
    let axis = ValueAxis::resolve_with_theme(spec, AxisPos::Left, Some(theme));
    let scale = LineScale {
        plot,
        cats,
        stacked,
        axis,
    };
    draw_value_axis(plot, axis, TickSide::Left, theme, out);
    let show_categories = draw_category_axis(spec, plot, AxisPos::Bottom, axis, theme, out);
    draw_axis_titles(spec, frame, plot, theme, out);
    if stacked {
        draw_stacked_areas(spec, &scale, theme, out);
    } else {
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
    }
    draw_trendlines_svg(spec, plot, scale.cats, [axis; 2], theme, out);
    draw_ref_lines_svg(spec, plot, axis, theme, out);
    if show_categories {
        draw_category_labels(spec, &scale, theme, out);
    }
}

fn draw_stacked_areas(spec: &ChartSpec, scale: &LineScale, theme: &Theme, out: &mut String) {
    use std::fmt::Write;

    let mut totals = vec![[0.0f32; 2]; scale.cats];
    for (s_idx, series) in spec.series.iter().enumerate() {
        let mut band = Vec::with_capacity(scale.cats);
        for (i, totals) in totals.iter_mut().enumerate() {
            let value = value_at(series, i);
            let total = &mut totals[usize::from(value >= 0.0)];
            let base = scale.y(*total);
            *total += value;
            band.push((scale.x(i), base, scale.y(*total)));
        }
        let color = series_color(spec, theme, series, s_idx);
        out.push_str("  <polygon points=\"");
        for &(x, _, top) in &band {
            let _ = write!(out, "{x:.2},{top:.2} ");
        }
        for &(x, base, _) in band.iter().rev() {
            let _ = write!(out, "{x:.2},{base:.2} ");
        }
        let _ = writeln!(out, "\" fill=\"{}\"/>", color.to_css());
        for (i, (&value, &(x, base, top))) in series.values.iter().zip(&band).enumerate() {
            if label_visible(spec, series, i) {
                value_label(
                    Point::new(x, (base + top) * 0.5),
                    value,
                    contrasting_text(color),
                    theme,
                    out,
                );
            }
        }
    }
}

/// One series: optional area fill, the line, point markers and value labels.
fn draw_series(
    spec: &ChartSpec,
    scale: &LineScale,
    s: &ChartSeries,
    clr: Color,
    theme: &Theme,
    out: &mut String,
) {
    let PlotArea {
        x: px,
        y: py,
        w: pw,
        ..
    } = scale.plot;
    let mut pts = String::new();
    for (i, &v) in s.values.iter().enumerate() {
        pts.push_str(&format!("{:.2},{:.2} ", scale.x(i), scale.y(v)));
    }
    if spec.kind == ChartKind::Area && !s.values.is_empty() {
        let cats = scale.cats as f32;
        let first_x = px + (0.5 / cats) * pw;
        let last_x = px + ((s.values.len() as f32 - 0.5) / cats) * pw;
        out.push_str(&format!(
            "  <polygon points=\"{first_x:.2},{:.2} {pts}{last_x:.2},{:.2}\" fill=\"{}\" opacity=\"0.24\"/>\n",
            scale.y(0.0),
            scale.y(0.0),
            clr.to_css()
        ));
    }
    out.push_str(&format!(
        "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.2\"/>\n",
        clr.to_css()
    ));
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let marker = s.marker.unwrap_or(presentlib_ir::MarkerStyle::Circle);
    for (i, &v) in s.values.iter().enumerate() {
        let (cx, cy) = (scale.x(i), scale.y(v));
        match marker {
            presentlib_ir::MarkerStyle::None => {}
            presentlib_ir::MarkerStyle::Square => {
                out.push_str(&format!(
                    "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"6\" height=\"6\" fill=\"{}\"/>\n",
                    cx - 3.0,
                    cy - 3.0,
                    clr.to_css()
                ));
            }
            presentlib_ir::MarkerStyle::Diamond => {
                out.push_str(&format!(
                    "  <polygon points=\"{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}\" fill=\"{}\"/>\n",
                    cy - 3.5,
                    cx + 3.5,
                    cy + 3.5,
                    cx - 3.5,
                    clr.to_css()
                ));
            }
            presentlib_ir::MarkerStyle::Triangle => {
                out.push_str(&format!(
                    "  <polygon points=\"{cx:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"{}\"/>\n",
                    cy - 3.5,
                    cx + 3.5,
                    cy + 3.0,
                    cx - 3.5,
                    cy + 3.0,
                    clr.to_css()
                ));
            }
            presentlib_ir::MarkerStyle::Circle | presentlib_ir::MarkerStyle::Auto => {
                out.push_str(&format!(
                    "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
                    clr.to_css()
                ));
            }
        }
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

fn draw_category_labels(spec: &ChartSpec, scale: &LineScale, theme: &Theme, out: &mut String) {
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
