//! Text of one table cell: placement, paragraphs and rich-span markup.

use presentlib_ir::{HAlign, RichSpan, TableCell, VAlign};

use super::{CellBox, TableStyle};
use crate::escape::svg_escape;

/// Horizontal padding between a cell edge and its text.
const CELL_PAD_X_PT: f32 = 8.0;
/// Sub/superscript size relative to the cell font size.
const SCRIPT_FONT_RATIO: f32 = 0.72;

pub(super) fn emit_cell_text(
    cell: &TableCell,
    b: &CellBox,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    let ln = style.ln;
    let color = cell
        .text_color
        .as_deref()
        .and_then(|t| style.theme.resolve_color(t))
        .unwrap_or(ln.style.color);
    let paragraphs = if cell.paragraphs.is_empty() {
        vec![cell.spans.clone()]
    } else {
        cell.paragraphs.clone()
    };
    let (anchor, tx) = match cell.align {
        Some(HAlign::Center) => ("middle", b.x + b.width * 0.5),
        Some(HAlign::Right) => ("end", b.x + b.width - CELL_PAD_X_PT),
        _ => ("start", b.x + CELL_PAD_X_PT),
    };
    let pad = cell
        .padding
        .unwrap_or([0.0, CELL_PAD_X_PT, 0.0, CELL_PAD_X_PT]);
    let y0 = match cell.valign {
        Some(VAlign::Top) => b.y + pad[0] + style.font_size,
        Some(VAlign::Bottom) => {
            b.y + b.height - pad[2] - style.font_size * (paragraphs.len() as f32 - 0.5)
        }
        _ => b.y + b.height * 0.5 - style.font_size * (paragraphs.len() as f32 - 1.0) * 0.6,
    };
    for (i, p) in paragraphs.iter().enumerate() {
        let inner: String = p.iter().map(|sp| span_markup(sp, style)).collect();
        out.push_str(&format!("  <text x=\"{tx:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{:.2}\" font-weight=\"{}\" fill=\"{}\">{inner}</text>\n", y0+i as f32*style.font_size*1.2, style.font.family(&ln.style.font_family), style.font_size, if cell.header {700} else {400}, color.to_css()));
    }
}

fn table_span_style_attrs(sp: &RichSpan, style: &TableStyle<'_>) -> String {
    let fs = sp.font_size.unwrap_or(style.font_size);
    let mut attrs = String::new();
    if let Some(b) = sp.bold {
        attrs.push_str(if b {
            " font-weight=\"700\""
        } else {
            " font-weight=\"400\""
        });
    }
    if let Some(italic) = sp.italic {
        attrs.push_str(if italic {
            " font-style=\"italic\""
        } else {
            " font-style=\"normal\""
        });
    }
    let has_ul = sp.underline == Some(true) || sp.href.is_some();
    let has_strike = sp.strikethrough == Some(true);
    match (has_ul, has_strike) {
        (true, true) => attrs.push_str(" text-decoration=\"underline line-through\""),
        (true, false) => attrs.push_str(" text-decoration=\"underline\""),
        (false, true) => attrs.push_str(" text-decoration=\"line-through\""),
        (false, false) => {}
    }
    if sp.code {
        attrs.push_str(&format!(
            " font-family=\"{}\" font-size=\"{:.2}\"",
            style.font.family(&style.theme.mono_font),
            (style.font_size * 0.92).max(6.0)
        ));
    }
    if !sp.code {
        if let Some(family) = &sp.font_family {
            attrs.push_str(&format!(" font-family=\"{}\"", svg_escape(family)));
        }
        if sp.font_size.is_some() && !sp.superscript && !sp.subscript {
            attrs.push_str(&format!(" font-size=\"{fs:.2}\""));
        }
    }
    if let Some(c) = sp
        .color
        .as_deref()
        .and_then(|t| style.theme.resolve_color(t))
    {
        attrs.push_str(&format!(" fill=\"{}\"", c.to_css()));
    }
    let shift = if sp.superscript {
        Some("super")
    } else if sp.subscript {
        Some("sub")
    } else {
        None
    };
    if let Some(shift) = shift {
        attrs.push_str(&format!(
            " baseline-shift=\"{shift}\" font-size=\"{:.2}\"",
            fs * SCRIPT_FONT_RATIO
        ));
    }
    attrs
}

/// One rich-text span as SVG: inline math tspans, or escaped text with styling attributes.
fn span_markup(sp: &RichSpan, style: &TableStyle<'_>) -> String {
    if let Some(latex) = &sp.math {
        return presentlib_math::latex_to_inline_svg_tspans(
            latex,
            sp.font_size.unwrap_or(style.font_size),
        );
    }
    let attrs = table_span_style_attrs(sp, style);
    if attrs.is_empty() {
        svg_escape(&sp.text)
    } else {
        format!("<tspan{attrs}>{}</tspan>", svg_escape(&sp.text))
    }
}
