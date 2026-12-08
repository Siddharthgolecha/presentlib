//! Vector SVG renderer for the native `<table>` primitive.

use presentlib_ir::{Color, HAlign, TableBorder, TableCell, Theme};
use presentlib_layout::LayoutNode;

use crate::svg_escape;

#[allow(clippy::too_many_arguments)]
pub fn emit_table_svg(
    ln: &LayoutNode,
    rows: &[Vec<TableCell>],
    col_widths: &[f32],
    borders: TableBorder,
    header_fill: Option<&str>,
    zebra: bool,
    theme: &Theme,
    out: &mut String,
) {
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

    let border_clr = theme.resolve_color("border").unwrap_or(Color::rgb(224, 224, 224));
    let hdr_bg = header_fill
        .and_then(|c| theme.resolve_color(c))
        .or_else(|| theme.resolve_color("surface"))
        .unwrap_or(Color::rgb(244, 244, 244));
    let zebra_bg = theme.resolve_color("surface").unwrap_or(Color::rgb(248, 248, 248));
    let fs = ln.style.font_size.min(13.0);

    for (r_idx, row) in rows.iter().enumerate() {
        let ry = r.y + r_idx as f32 * row_h;
        let is_hdr = row.first().is_some_and(|c| c.header);
        if is_hdr {
            out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                r.x, ry, r.width, row_h, hdr_bg.to_css()
            ));
        } else if zebra && r_idx % 2 == 1 {
            out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                r.x, ry, r.width, row_h, zebra_bg.to_css()
            ));
        }

        let mut cx = r.x;
        for c_idx in 0..cols {
            let cw = col_px[c_idx];
            if let Some(cell) = row.get(c_idx) {
                let txt: String = cell.spans.iter().map(|s| s.text.as_str()).collect();
                let (anchor, tx) = match cell.align {
                    Some(HAlign::Center) => ("middle", cx + cw * 0.5),
                    Some(HAlign::Right) => ("end", cx + cw - 8.0),
                    _ => ("start", cx + 8.0),
                };
                out.push_str(&format!(
                    "  <text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{}</text>\n",
                    tx,
                    ry + row_h * 0.5,
                    svg_escape(&ln.style.font_family),
                    fs,
                    if cell.header { 700 } else { 400 },
                    ln.style.color.to_css(),
                    svg_escape(&txt)
                ));
            }
            if borders == TableBorder::All {
                out.push_str(&format!(
                    "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
                    cx, ry, cw, row_h, border_clr.to_css()
                ));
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
