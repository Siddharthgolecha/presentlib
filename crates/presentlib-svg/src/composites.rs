//! Vector SVG renderer for the native `<table>` primitive.

use presentlib_ir::{Color, HAlign, TableBorder, TableCell, Theme};
use presentlib_layout::LayoutNode;

use crate::escape::svg_escape;

/// A table node's content and presentation.
pub(crate) struct TableParams<'a> {
    pub rows: &'a [Vec<TableCell>],
    pub col_widths: &'a [f32],
    pub borders: TableBorder,
    pub header_fill: Option<&'a str>,
    pub zebra: bool,
}

pub(crate) fn emit_table_svg(
    ln: &LayoutNode,
    params: &TableParams<'_>,
    theme: &Theme,
    out: &mut String,
) {
    let TableParams {
        rows,
        col_widths,
        borders,
        header_fill,
        zebra,
    } = *params;
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let r = ln.rect;
    let row_h = r.height / rows.len() as f32;
    let weights: Vec<f32> = if col_widths.len() == cols {
        col_widths.to_vec()
    } else {
        vec![1.0; cols]
    };
    let w_sum: f32 = weights.iter().sum::<f32>().max(0.001);
    let col_px: Vec<f32> = weights.iter().map(|w| r.width * (*w / w_sum)).collect();

    let border_clr = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let hdr_bg = header_fill
        .and_then(|c| theme.resolve_color(c))
        .or_else(|| theme.resolve_color("surface"))
        .unwrap_or(Color::rgb(244, 244, 244));
    let zebra_bg = theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(248, 248, 248));
    let fs = ln.style.font_size.min(13.0);

    for (r_idx, row) in rows.iter().enumerate() {
        let ry = r.y + r_idx as f32 * row_h;
        let mut cx = r.x;
        for c_idx in 0..cols {
            let cw = col_px[c_idx];
            if let Some(cell) = row.get(c_idx)
                && !cell.merged_h
                && !cell.merged_v
            {
                let span_c = cell.colspan.max(1).min(cols - c_idx);
                let span_r = cell.rowspan.max(1).min(rows.len() - r_idx);
                let span_w: f32 = col_px[c_idx..c_idx + span_c].iter().sum();
                let span_h = row_h * span_r as f32;

                let default_bg = if cell.header {
                    Some(hdr_bg)
                } else if zebra && r_idx % 2 == 1 {
                    Some(zebra_bg)
                } else {
                    None
                };
                let cell_bg = cell
                    .fill
                    .as_deref()
                    .and_then(|t| theme.resolve_color(t))
                    .or(default_bg);
                if let Some(bg) = cell_bg {
                    out.push_str(&format!(
                        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                        cx, ry, span_w, span_h, bg.to_css()
                    ));
                }

                let cell_clr = cell
                    .text_color
                    .as_deref()
                    .and_then(|t| theme.resolve_color(t))
                    .unwrap_or(ln.style.color);

                let mut inner = String::new();
                for sp in &cell.spans {
                    if let Some(latex) = &sp.math {
                        inner.push_str(&presentlib_math::latex_to_inline_svg_tspans(latex, fs));
                    } else {
                        let mut attrs = String::new();
                        if let Some(b) = sp.bold {
                            attrs.push_str(if b {
                                " font-weight=\"700\""
                            } else {
                                " font-weight=\"400\""
                            });
                        }
                        if sp.italic == Some(true) {
                            attrs.push_str(" font-style=\"italic\"");
                        }
                        if sp.underline == Some(true) || sp.href.is_some() {
                            attrs.push_str(" text-decoration=\"underline\"");
                        }
                        if let Some(c) = sp.color.as_deref().and_then(|t| theme.resolve_color(t)) {
                            attrs.push_str(&format!(" fill=\"{}\"", c.to_css()));
                        }
                        if sp.superscript {
                            attrs.push_str(&format!(
                                " baseline-shift=\"super\" font-size=\"{:.2}\"",
                                fs * 0.72
                            ));
                        } else if sp.subscript {
                            attrs.push_str(&format!(
                                " baseline-shift=\"sub\" font-size=\"{:.2}\"",
                                fs * 0.72
                            ));
                        }
                        if attrs.is_empty() {
                            inner.push_str(&svg_escape(&sp.text));
                        } else {
                            inner.push_str(&format!(
                                "<tspan{attrs}>{}</tspan>",
                                svg_escape(&sp.text)
                            ));
                        }
                    }
                }
                let (anchor, tx) = match cell.align {
                    Some(HAlign::Center) => ("middle", cx + span_w * 0.5),
                    Some(HAlign::Right) => ("end", cx + span_w - 8.0),
                    _ => ("start", cx + 8.0),
                };
                out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{inner}</text>\n",
                    tx,
                    ry + span_h * 0.5,
                    svg_escape(&ln.style.font_family),
                    fs,
                    if cell.header { 700 } else { 400 },
                    cell_clr.to_css(),
                ));

                let bclr = cell
                    .border_color
                    .as_deref()
                    .and_then(|t| theme.resolve_color(t))
                    .unwrap_or(border_clr);
                if borders == TableBorder::All {
                    out.push_str(&format!(
                        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
                        cx, ry, span_w, span_h, bclr.to_css()
                    ));
                }
            }
            cx += cw;
        }
        if borders == TableBorder::Horizontal {
            out.push_str(&format!(
                "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
                r.x, ry + row_h, r.x + r.width, ry + row_h, border_clr.to_css()
            ));
        }
    }
}
