use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Color, Theme};

use super::common::fmt_num;
use crate::{contrasting_text, resolve_palette};

pub(super) fn render_horizontal_bars(
    spec: &ChartSpec,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    theme: &Theme,
    out: &mut String,
) {
    let cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let lbl_w = if spec.categories.is_empty() {
        8.0
    } else {
        (width * 0.25).clamp(64.0, 110.0)
    };
    let px = x + lbl_w + 6.0;
    let pw = (width - lbl_w - 14.0).max(30.0);
    let py = y + 8.0;
    let ph = (height - 16.0).max(20.0);

    let stacked = matches!(spec.kind, ChartKind::StackedBar | ChartKind::StackedBar100);
    let pct100 = spec.kind == ChartKind::StackedBar100;
    let max_val = if pct100 {
        1.0
    } else if stacked {
        (0..cats)
            .map(|c| {
                spec.series
                    .iter()
                    .map(|s| s.values.get(c).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f32>()
            })
            .fold(0.0f32, f32::max)
            .max(1.0)
    } else {
        spec.series
            .iter()
            .flat_map(|s| s.values.iter().copied())
            .fold(0.0f32, f32::max)
            .max(1.0)
    };

    let row_slot = ph / cats as f32;
    let text_clr = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);

    for c_idx in 0..cats {
        let ry = py + c_idx as f32 * row_slot;
        let bh = (row_slot * 0.68).max(8.0);
        let by = ry + (row_slot - bh) * 0.5;
        if let Some(cat) = spec.categories.get(c_idx) {
            out.push_str(&format!(
                "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.5\" fill=\"{}\">{}</text>\n",
                x + lbl_w,
                ry + row_slot * 0.5,
                xml_escape(&theme.body_font),
                text_clr.to_css(),
                xml_escape(cat)
            ));
        }

        let row_sum: f32 = spec
            .series
            .iter()
            .map(|s| s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0))
            .sum::<f32>()
            .max(0.0001);
        let mut cur_x = px;
        for (s_idx, s) in spec.series.iter().enumerate() {
            let v = s.values.get(c_idx).copied().unwrap_or(0.0).max(0.0);
            if v <= 0.0 {
                continue;
            }
            let bw = if pct100 {
                (v / row_sum) * pw
            } else {
                (v / max_val) * pw
            };
            let clr = resolve_palette(
                theme,
                s.color
                    .as_deref()
                    .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
                s_idx,
            );
            let seg_y = if stacked {
                by
            } else {
                by + (s_idx as f32) * (bh / spec.series.len().max(1) as f32)
            };
            let seg_h = if stacked {
                bh
            } else {
                (bh / spec.series.len().max(1) as f32 - 1.5).max(3.0)
            };
            let sx = if stacked { cur_x } else { px };
            out.push_str(&format!(
                "  <rect x=\"{sx:.2}\" y=\"{seg_y:.2}\" width=\"{bw:.2}\" height=\"{seg_h:.2}\" fill=\"{}\"/>\n",
                clr.to_css()
            ));
            let show_v = s.show_values.unwrap_or(spec.data_labels.visible);
            if show_v && bw >= 20.0 {
                out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"9.5\" fill=\"{}\">{}</text>\n",
                    sx + bw * 0.5,
                    seg_y + seg_h * 0.5,
                    xml_escape(&theme.body_font),
                    contrasting_text(clr).to_css(),
                    fmt_num(v)
                ));
            }
            if stacked {
                cur_x += bw;
            }
        }
    }
}
