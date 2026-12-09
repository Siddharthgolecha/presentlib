use std::f32::consts::PI;

use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartSpec, Color, Theme};

use crate::resolve_palette;

pub(super) fn render_radar(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let n = spec
        .categories
        .len()
        .max(
            spec.series
                .iter()
                .map(|s| s.values.len())
                .max()
                .unwrap_or(3),
        )
        .max(3);
    let cx = x + width * 0.5;
    let cy = y + height * 0.5;
    let radius = (width.min(height) * 0.38).max(20.0);
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);

    // Concentric web rings
    for ring in 1..=4 {
        let r = radius * (ring as f32 / 4.0);
        let mut pts = String::new();
        for i in 0..n {
            let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                cx + r * ang.cos(),
                cy + r * ang.sin()
            ));
        }
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            border.to_css()
        ));
    }

    // Spokes & category labels
    for i in 0..n {
        let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
        let sx = cx + radius * ang.cos();
        let sy = cy + radius * ang.sin();
        out.push_str(&format!(
            "  <line x1=\"{cx:.2}\" y1=\"{cy:.2}\" x2=\"{sx:.2}\" y2=\"{sy:.2}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
            border.to_css()
        ));
        if let Some(cat) = spec.categories.get(i) {
            let lx = cx + (radius + 14.0) * ang.cos();
            let ly = cy + (radius + 14.0) * ang.sin();
            out.push_str(&format!(
                "  <text x=\"{lx:.2}\" y=\"{ly:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                xml_escape(&theme.body_font),
                muted.to_css(),
                xml_escape(cat)
            ));
        }
    }

    let max_val = spec
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0f32, f32::max)
        .max(1.0);

    for (s_idx, s) in spec.series.iter().enumerate() {
        let clr = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
        let mut pts = String::new();
        for i in 0..n {
            let v = s.values.get(i).copied().unwrap_or(0.0).max(0.0);
            let r = (v / max_val) * radius;
            let ang = -PI / 2.0 + (i as f32 / n as f32) * 2.0 * PI;
            pts.push_str(&format!(
                "{:.2},{:.2} ",
                cx + r * ang.cos(),
                cy + r * ang.sin()
            ));
        }
        out.push_str(&format!(
            "  <polygon points=\"{pts}\" fill=\"{}\" fill-opacity=\"0.22\" stroke=\"{}\" stroke-width=\"2\"/>\n",
            clr.to_css(),
            clr.to_css()
        ));
    }
}
