use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Color, Theme};

use super::common::{
    PlotArea, draw_grid_and_baseline, draw_ref_lines_svg, draw_trendlines_svg, fmt_num, plot_rect,
};
use crate::math::map_axis_ratio;
use crate::resolve_palette;

pub(super) fn render_line_area(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let (px, py, pw, ph) = plot_rect(spec, x, y, width, height);
    let cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let y_ax = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0f32, f32::max)
        .max(1.0);
    draw_grid_and_baseline(px, py, pw, ph, theme, out);

    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
        let mut pts = String::new();
        for (i, &v) in s.values.iter().enumerate() {
            let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
            let cy = py + ph - map_axis_ratio(v, max_val, y_ax) * ph;
            pts.push_str(&format!("{cx:.2},{cy:.2} "));
        }
        if matches!(spec.kind, ChartKind::Area | ChartKind::StackedArea) && !s.values.is_empty() {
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
        let show_all = s.show_values.unwrap_or(spec.data_labels.visible);
        let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
        for (i, &v) in s.values.iter().enumerate() {
            let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
            let cy = py + ph - map_axis_ratio(v, max_val, y_ax) * ph;
            out.push_str(&format!(
                "  <circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"3\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            if show_all || s.label_points.contains(&i) {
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
    draw_trendlines_svg(
        spec,
        PlotArea {
            x: px,
            y: py,
            w: pw,
            h: ph,
        },
        cats,
        max_val,
        max_val,
        theme,
        out,
    );
    draw_ref_lines_svg(
        spec,
        PlotArea {
            x: px,
            y: py,
            w: pw,
            h: ph,
        },
        max_val,
        theme,
        out,
    );

    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    for (i, cat) in spec.categories.iter().enumerate() {
        let cx = px + ((i as f32 + 0.5) / cats as f32) * pw;
        out.push_str(&format!(
            "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"10\" fill=\"{}\">{}</text>\n",
            py + ph + 14.0,
            xml_escape(&theme.body_font),
            muted.to_css(),
            xml_escape(cat)
        ));
    }
}
