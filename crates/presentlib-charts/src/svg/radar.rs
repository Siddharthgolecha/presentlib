use std::f32::consts::PI;

use crate::axis::{ValueAxis, axis_grid_color};
use crate::series_color;
use presentlib_ir::text::xml_escape;
use presentlib_ir::{AxisPos, ChartSpec, Color, Theme};

use super::common::{Frame, category_count, value_at};

/// Centre, radius and spoke count of the radar web.
struct RadarWeb {
    cx: f32,
    cy: f32,
    radius: f32,
    spokes: usize,
}

impl RadarWeb {
    fn new(spec: &ChartSpec, frame: Frame) -> Self {
        let Frame {
            x,
            y,
            width,
            height,
            ..
        } = frame;
        Self {
            cx: x + width * 0.5,
            cy: y + height * 0.5,
            radius: (width.min(height) * 0.38).max(20.0),
            spokes: category_count(spec).max(3),
        }
    }

    /// Angle of spoke `i`, starting at 12 o'clock and running clockwise.
    fn angle(&self, i: usize) -> f32 {
        -PI / 2.0 + (i as f32 / self.spokes as f32) * 2.0 * PI
    }

    /// Point at distance `r` from the centre along spoke `i`.
    fn point(&self, i: usize, r: f32) -> (f32, f32) {
        let ang = self.angle(i);
        (self.cx + r * ang.cos(), self.cy + r * ang.sin())
    }

    /// SVG `points` attribute for a polygon whose vertex on each spoke is `radius_at(i)` out.
    fn polygon_points(&self, radius_at: impl Fn(usize) -> f32) -> String {
        let mut pts = String::new();
        for i in 0..self.spokes {
            let (px, py) = self.point(i, radius_at(i));
            pts.push_str(&format!("{px:.2},{py:.2} "));
        }
        pts
    }
}

pub(super) fn render_radar(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let web = RadarWeb::new(spec, frame);
    let axis = ValueAxis::resolve(spec, AxisPos::Left);
    if axis.gridlines {
        draw_rings(&web, axis, theme, out);
    }
    draw_spokes_and_labels(spec, &web, theme, out);
    draw_series(spec, &web, axis, theme, out, frame.addressable);
}

fn draw_rings(web: &RadarWeb, axis: ValueAxis, theme: &Theme, out: &mut String) {
    let border = axis_grid_color(theme);
    for value in axis.major_values().skip(1) {
        let r = web.radius * axis.ratio_f64(value);
        let pts = web.polygon_points(|_| r);
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            border.to_css()
        ));
    }
}

fn draw_spokes_and_labels(spec: &ChartSpec, web: &RadarWeb, theme: &Theme, out: &mut String) {
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);
    for i in 0..web.spokes {
        let (sx, sy) = web.point(i, web.radius);
        out.push_str(&format!(
            "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{sx:.2}\" y2=\"{sy:.2}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            web.cx,
            web.cy,
            border.to_css()
        ));
        if let Some(cat) = spec.categories.get(i) {
            let (lx, ly) = web.point(i, web.radius + 14.0);
            out.push_str(&format!(
                "  <text x=\"{lx:.2}\" y=\"{ly:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                xml_escape(&theme.body_font),
                muted.to_css(),
                xml_escape(cat)
            ));
        }
    }
}

fn draw_series(
    spec: &ChartSpec,
    web: &RadarWeb,
    axis: ValueAxis,
    theme: &Theme,
    out: &mut String,
    addressable: bool,
) {
    for (s_idx, s) in spec.series.iter().enumerate() {
        super::common::open_mark(out, addressable, s_idx, None);
        let clr = series_color(spec, theme, s, s_idx);
        let pts = web.polygon_points(|i| axis.ratio(value_at(s, i)) * web.radius);
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"{}\" fill-opacity=\"0.22\" stroke=\"{}\" stroke-width=\"2\"/>\n",
            clr.to_css(),
            clr.to_css()
        ));
        super::common::close_mark(out, addressable);
    }
}
