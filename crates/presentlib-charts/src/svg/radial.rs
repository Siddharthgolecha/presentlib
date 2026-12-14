use std::f32::consts::PI;

use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Theme};

use super::common::Frame;
use super::common::{fmt_num, label_visible};
use crate::{contrasting_text, resolve_palette};

pub(super) fn render_radial(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let Frame {
        x,
        y,
        width,
        height,
    } = frame;
    let s = spec.series.first();
    let values: &[f32] = s.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
    if values.is_empty() {
        return;
    }
    let (px, py, pw, ph) = if let Some(pa) = spec.plot_area
        && pa.x.is_finite()
        && pa.y.is_finite()
        && pa.w.is_finite()
        && pa.h.is_finite()
    {
        (
            x + width * pa.x.clamp(0.0, 0.9),
            y + height * pa.y.clamp(0.0, 0.9),
            (width * pa.w.clamp(0.05, 1.0)).max(24.0),
            (height * pa.h.clamp(0.05, 1.0)).max(24.0),
        )
    } else {
        (x, y, width, height)
    };
    let cx = px + pw * 0.5;
    let cy = py + ph * 0.5;
    let radius_factor = if spec.legend.visible && !spec.categories.is_empty() {
        0.42
    } else {
        0.46
    };
    let outer_r = (pw.min(ph) * radius_factor).max(12.0);
    let inner_r = if spec.kind == ChartKind::Doughnut {
        outer_r * (spec.hole_pct.clamp(10, 90) as f32 / 100.0)
    } else {
        0.0
    };
    let total: f32 = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .sum::<f32>()
        .max(0.0001);
    let mut angle = (spec.first_angle as f32 - 90.0).to_radians();
    for (i, &val) in values.iter().enumerate() {
        if !val.is_finite() || val <= 0.0 {
            continue;
        }
        let sweep = (val / total) * 2.0 * PI;
        let end = angle + sweep;
        let large = if sweep > PI { 1 } else { 0 };
        let x1 = cx + outer_r * angle.cos();
        let y1 = cy + outer_r * angle.sin();
        let x2 = cx + outer_r * end.cos();
        let y2 = cy + outer_r * end.sin();
        let clr = resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i);

        if inner_r > 0.5 {
            let ix1 = cx + inner_r * end.cos();
            let iy1 = cy + inner_r * end.sin();
            let ix2 = cx + inner_r * angle.cos();
            let iy2 = cy + inner_r * angle.sin();
            out.push_str(&format!(
                "  <path d=\"M {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} L {ix1:.2} {iy1:.2} A {inner_r:.2} {inner_r:.2} 0 {large} 0 {ix2:.2} {iy2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
        } else {
            out.push_str(&format!(
                "  <path d=\"M {cx:.2} {cy:.2} L {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
        }

        if s.is_some_and(|sr| label_visible(spec, sr, i)) {
            let mid_ang = angle + sweep * 0.5;
            let mid_r = (outer_r + inner_r) * 0.5;
            let lx = cx + mid_r * mid_ang.cos();
            let ly = cy + mid_r * mid_ang.sin();
            out.push_str(&format!(
                "  <text x=\"{lx:.2}\" y=\"{ly:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.5\" fill=\"{}\">{}</text>\n",
                xml_escape(&theme.body_font),
                contrasting_text(clr).to_css(),
                fmt_num(val)
            ));
        }
        angle = end;
    }
}
