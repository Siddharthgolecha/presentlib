//! Vector SVG renderer for the native `<table>` primitive.

use presentlib_ir::highlight::{CodePalette, TokenKind, highlight_code};
use presentlib_ir::{Color, HAlign, RichSpan, TableBorder, TableCell, Theme, VAlign};
use presentlib_layout::{LayoutNode, fit_table_row_heights, table_cell_rectangles_with_heights};

use crate::escape::{FontCss, svg_escape};
use crate::paint::svg_fill;

/// A table node's content and presentation.
pub(crate) struct TableParams<'a> {
    pub rows: &'a [Vec<TableCell>],
    pub col_widths: &'a [f32],
    pub borders: TableBorder,
    pub header_fill: Option<&'a str>,
    pub zebra: bool,
}

/// Table text is capped at this size (pt) regardless of the node font size.
const MAX_TABLE_FONT_PT: f32 = 13.0;
/// Horizontal padding between a cell edge and its text.
const CELL_PAD_X_PT: f32 = 8.0;
/// Sub/superscript size relative to the cell font size.
const SCRIPT_FONT_RATIO: f32 = 0.72;
const BORDER_WIDTH_PT: f32 = 0.75;

/// Resolved colours and geometry shared by every cell of one table.
struct TableStyle<'a> {
    theme: &'a Theme,
    font: FontCss<'a>,
    border: Color,
    header_bg: Color,
    zebra_bg: Color,
    zebra: bool,
    font_size: f32,
}

/// Position of a (possibly spanning) cell in SVG space.
struct CellBox {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn resolve_table_style<'a>(
    ln: &LayoutNode,
    params: &TableParams<'a>,
    theme: &'a Theme,
    font: FontCss<'a>,
) -> TableStyle<'a> {
    TableStyle {
        theme,
        font,
        border: theme
            .resolve_color("border")
            .unwrap_or(Color::DEFAULT_BORDER),
        header_bg: params
            .header_fill
            .and_then(|c| theme.resolve_color(c))
            .or_else(|| theme.resolve_color("surface"))
            .unwrap_or(Color::rgb(244, 244, 244)),
        zebra_bg: theme
            .resolve_color("surface")
            .unwrap_or(Color::rgb(248, 248, 248)),
        zebra: params.zebra,
        font_size: ln.style.font_size.min(MAX_TABLE_FONT_PT),
    }
}

fn emit_table_row(
    row: &[TableCell],
    cell_boxes: &[Option<presentlib_layout::Rect>],
    r_idx: usize,
    ln: &LayoutNode,
    borders: TableBorder,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    for (cell, rect) in row.iter().zip(cell_boxes) {
        if let Some(rect) = rect {
            let cell_box = CellBox {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            };
            emit_cell_background(cell, r_idx, &cell_box, style, out);
            emit_cell_overlays(cell, &cell_box, style, out);
            emit_cell_text(cell, &cell_box, ln, style, out);
            emit_cell_border(cell, &cell_box, borders, style, out);
        }
    }
}

pub(crate) fn emit_table_svg(
    ln: &LayoutNode,
    params: &TableParams<'_>,
    theme: &Theme,
    font: FontCss<'_>,
    out: &mut String,
) {
    let rows = params.rows;
    if rows.is_empty() {
        return;
    }
    let r = ln.rect;
    let boxes =
        table_cell_rectangles_with_heights(rows, params.col_widths, r, &ln.table_row_heights_pt);
    let style = resolve_table_style(ln, params, theme, font);

    let heights = fit_table_row_heights(rows.len(), r.height, &ln.table_row_heights_pt);
    let mut ry = r.y;
    for (r_idx, (row, cell_boxes)) in rows.iter().zip(&boxes).enumerate() {
        let row_h = heights[r_idx];
        emit_table_row(row, cell_boxes, r_idx, ln, params.borders, &style, out);
        if params.borders == TableBorder::Horizontal {
            out.push_str(&format!(
                "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{BORDER_WIDTH_PT}\"/>\n",
                r.x,
                ry + row_h,
                r.x + r.width,
                ry + row_h,
                style.border.to_css()
            ));
        }
        ry += row_h;
    }
}

/// Resolves an overlay's colour token, falling back to the theme's primary colour.
fn overlay_color(style: &TableStyle<'_>, color: Option<&str>) -> Color {
    color
        .and_then(|v| style.theme.resolve_color(v))
        .unwrap_or_else(|| {
            style
                .theme
                .resolve_color("primary")
                .unwrap_or(Color::rgb(15, 98, 254))
        })
}

struct DataBar<'a> {
    value: f32,
    min: f32,
    max: f32,
    color: Option<&'a str>,
    track: Option<&'a str>,
}

fn emit_databar_overlay(b: &CellBox, style: &TableStyle<'_>, bar: &DataBar<'_>, out: &mut String) {
    let pad = 3.0;
    let ratio = if bar.max > bar.min {
        ((bar.value - bar.min) / (bar.max - bar.min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if let Some(bg) = bar.track.and_then(|v| style.theme.resolve_color(v)) {
        out.push_str(&format!(
            "  <rect data-overlay=\"data-bar-track\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + pad,
            b.y + b.height * 0.35,
            b.width - pad * 2.0,
            b.height * 0.3,
            bg.to_css()
        ));
    }
    let fill = overlay_color(style, bar.color);
    out.push_str(&format!(
        "  <rect data-overlay=\"data-bar\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
        b.x + pad,
        b.y + b.height * 0.35,
        (b.width - pad * 2.0) * ratio,
        b.height * 0.3,
        fill.to_css()
    ));
}

fn emit_sparkline_overlay(
    b: &CellBox,
    style: &TableStyle<'_>,
    values: &[f32],
    color: Option<&str>,
    width: f32,
    out: &mut String,
) {
    if values.len() < 2 {
        return;
    }
    let min = values.iter().copied().fold(f32::INFINITY, f32::min);
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(0.0001);
    let pts = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            format!(
                "{:.2},{:.2}",
                b.x + 3.0 + i as f32 * (b.width - 6.0) / (values.len() - 1) as f32,
                b.y + b.height - 3.0 - (*v - min) / span * (b.height - 6.0)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let stroke = overlay_color(style, color);
    out.push_str(&format!(
        "  <polyline data-overlay=\"sparkline\" points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width:.2}\"/>\n",
        stroke.to_css()
    ));
}

fn emit_nested_shape_overlay(
    b: &CellBox,
    style: &TableStyle<'_>,
    shape: presentlib_ir::ShapeKind,
    color: Option<&str>,
    out: &mut String,
) {
    let fill = overlay_color(style, color);
    if shape == presentlib_ir::ShapeKind::Ellipse || shape == presentlib_ir::ShapeKind::Circle {
        out.push_str(&format!(
            "  <ellipse data-overlay=\"nested-shape\" cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + b.width / 2.0,
            b.y + b.height / 2.0,
            b.width * 0.4,
            b.height * 0.4,
            fill.to_css()
        ));
    } else {
        out.push_str(&format!(
            "  <rect data-overlay=\"nested-shape\" x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            b.x + b.width * 0.2,
            b.y + b.height * 0.2,
            b.width * 0.6,
            b.height * 0.6,
            fill.to_css()
        ));
    }
}

fn emit_cell_overlays(cell: &TableCell, b: &CellBox, style: &TableStyle<'_>, out: &mut String) {
    for overlay in &cell.overlays {
        match overlay {
            presentlib_ir::TableCellOverlay::Visual { .. } => {}
            presentlib_ir::TableCellOverlay::DataBar {
                value,
                min,
                max,
                color,
                track,
            } => {
                let bar = DataBar {
                    value: *value,
                    min: *min,
                    max: *max,
                    color: color.as_deref(),
                    track: track.as_deref(),
                };
                emit_databar_overlay(b, style, &bar, out);
            }
            presentlib_ir::TableCellOverlay::Sparkline {
                values,
                color,
                width,
            } => emit_sparkline_overlay(b, style, values, color.as_deref(), *width, out),
            presentlib_ir::TableCellOverlay::Shape { shape, color } => {
                emit_nested_shape_overlay(b, style, *shape, color.as_deref(), out);
            }
        }
    }
}

fn emit_cell_background(
    cell: &TableCell,
    row_idx: usize,
    b: &CellBox,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    let default_bg = if cell.header {
        Some(style.header_bg)
    } else if style.zebra && row_idx % 2 == 1 {
        Some(style.zebra_bg)
    } else {
        None
    };
    let cell_bg = cell
        .fill
        .as_deref()
        .and_then(|t| style.theme.resolve_color(t))
        .or(default_bg);
    if let Some(bg) = cell_bg {
        out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
            b.x,
            b.y,
            b.width,
            b.height,
            bg.to_css()
        ));
    }
}

fn emit_cell_border(
    cell: &TableCell,
    b: &CellBox,
    borders: TableBorder,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    for (side, authored, enabled, x1, y1, x2, y2) in [
        (
            "top",
            cell.border_top.as_deref(),
            borders == TableBorder::All,
            b.x,
            b.y,
            b.x + b.width,
            b.y,
        ),
        (
            "right",
            cell.border_right.as_deref(),
            borders == TableBorder::All,
            b.x + b.width,
            b.y,
            b.x + b.width,
            b.y + b.height,
        ),
        (
            "bottom",
            cell.border_bottom.as_deref(),
            borders != TableBorder::None,
            b.x,
            b.y + b.height,
            b.x + b.width,
            b.y + b.height,
        ),
        (
            "left",
            cell.border_left.as_deref(),
            borders == TableBorder::All,
            b.x,
            b.y,
            b.x,
            b.y + b.height,
        ),
    ] {
        let color = authored
            .or(cell.border_color.as_deref())
            .and_then(|t| style.theme.resolve_color(t));
        if let Some(color) = color.or(enabled.then_some(style.border)) {
            out.push_str(&format!("  <line data-side=\"{side}\" x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{BORDER_WIDTH_PT}\"/>\n", color.to_css()));
        }
    }
}

fn emit_cell_text(
    cell: &TableCell,
    b: &CellBox,
    ln: &LayoutNode,
    style: &TableStyle<'_>,
    out: &mut String,
) {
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

pub(crate) struct CodeBlockParams<'a> {
    pub code: &'a str,
    pub lang: Option<&'a str>,
    pub line_numbers: bool,
    pub highlight_lines: &'a [usize],
    pub title: Option<&'a str>,
    pub code_theme: Option<&'a str>,
}

const CODEBLOCK_TITLE_H_PT: f32 = 24.0;

fn emit_codeblock_frame(
    r: presentlib_layout::Rect,
    ln: &LayoutNode,
    palette: &CodePalette,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    let fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| svg_fill(bg, defs, def_counter))
        .unwrap_or_else(|| palette.bg.to_css());
    let (stroke_clr, stroke_w) = if ln.style.border_width > 0.0
        && let Some(c) = ln.style.border_color
    {
        (c.to_css(), ln.style.border_width)
    } else {
        (palette.border.to_css(), 0.75)
    };
    let rx = ln.style.border_radius.max(0.0);
    out.push_str(&format!(
        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\" stroke=\"{stroke_clr}\" stroke-width=\"{stroke_w:.2}\"/>\n",
        r.x, r.y, r.width, r.height, rx
    ));
}

fn emit_codeblock_title(
    r: presentlib_layout::Rect,
    ln: &LayoutNode,
    title: &str,
    palette: &CodePalette,
    font: FontCss<'_>,
    out: &mut String,
) -> f32 {
    let h = CODEBLOCK_TITLE_H_PT.min(r.height);
    out.push_str(&format!(
        "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n",
        r.x, r.y, r.width, h, palette.title_bg.to_css(), palette.border.to_css()
    ));
    out.push_str(&format!(
        "  <text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.0\" font-weight=\"700\" fill=\"{}\">{}</text>\n",
        r.x + ln.style.padding.left,
        r.y + h * 0.5,
        font.family(&ln.style.font_family),
        palette.title_text.to_css(),
        svg_escape(title)
    ));
    h
}

fn format_code_line_tokens(
    tokens: &[presentlib_ir::highlight::CodeToken<'_>],
    palette: &CodePalette,
) -> String {
    let mut markup = String::new();
    for tok in tokens {
        let clr = palette.color_for(tok.kind).to_css();
        let extra = match tok.kind {
            TokenKind::Keyword => " font-weight=\"700\"",
            TokenKind::Comment => " font-style=\"italic\"",
            _ => "",
        };
        markup.push_str(&format!(
            "<tspan fill=\"{clr}\"{extra}>{}</tspan>",
            svg_escape(tok.text)
        ));
    }
    markup
}

pub(crate) fn emit_codeblock_svg(
    ln: &LayoutNode,
    params: &CodeBlockParams<'_>,
    theme: &Theme,
    font: FontCss<'_>,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    let palette = CodePalette::for_theme(theme, params.code_theme);
    let r = ln.rect;
    emit_codeblock_frame(r, ln, &palette, defs, def_counter, out);

    let title_h = if let Some(title) = params.title {
        emit_codeblock_title(r, ln, title, &palette, font, out)
    } else {
        0.0
    };

    let lines = highlight_code(params.code, params.lang);
    let line_h = ln.effective_font_size * ln.style.line_height;
    let code_top = r.y + title_h + ln.style.padding.top;
    let code_x = r.x + ln.style.padding.left;
    let num_digits = lines.len().max(1).to_string().len().max(2);

    for (idx, tokens) in lines.iter().enumerate() {
        let line_no = idx + 1;
        let line_y = code_top + (idx as f32) * line_h;
        if params.highlight_lines.contains(&line_no) && line_y + line_h <= r.y + r.height + 1.0 {
            out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                r.x + 2.0,
                line_y,
                (r.width - 4.0).max(1.0),
                line_h,
                palette.highlight_bg.to_css()
            ));
        }

        let mut line_markup = String::new();
        if params.line_numbers {
            let num_str = format!("{line_no:>num_digits$}  ");
            line_markup.push_str(&format!(
                "<tspan fill=\"{}\">{}</tspan>",
                palette.line_num.to_css(),
                svg_escape(&num_str)
            ));
        }
        line_markup.push_str(&format_code_line_tokens(tokens, &palette));
        let baseline_y = line_y + ln.effective_font_size * 0.85;
        out.push_str(&format!(
            "  <text x=\"{code_x:.2}\" y=\"{baseline_y:.2}\" xml:space=\"preserve\" font-family=\"{}\" font-size=\"{:.2}\">{line_markup}</text>\n",
            font.family(&ln.style.font_family),
            ln.effective_font_size,
        ));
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
