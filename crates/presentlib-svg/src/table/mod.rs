//! Vector SVG renderer for the native `<table>` primitive.

mod cell_text;
mod overlays;

use presentlib_ir::{Color, TableBorder, TableCell, Theme};
use presentlib_layout::{
    LayoutNode, Rect, fit_table_row_heights, table_cell_rectangles_with_heights,
};

use crate::escape::FontCss;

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
const BORDER_WIDTH_PT: f32 = 0.75;

/// Resolved colours and geometry shared by every cell of one table.
struct TableStyle<'a> {
    ln: &'a LayoutNode,
    theme: &'a Theme,
    font: FontCss<'a>,
    borders: TableBorder,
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

impl From<Rect> for CellBox {
    fn from(rect: Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

fn resolve_table_style<'a>(
    ln: &'a LayoutNode,
    params: &TableParams<'a>,
    theme: &'a Theme,
    font: FontCss<'a>,
) -> TableStyle<'a> {
    TableStyle {
        ln,
        theme,
        font,
        borders: params.borders,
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
    cell_boxes: &[Option<Rect>],
    r_idx: usize,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    for (cell, rect) in row.iter().zip(cell_boxes) {
        if let Some(rect) = rect {
            let cell_box = CellBox::from(*rect);
            emit_cell_background(cell, r_idx, &cell_box, style, out);
            overlays::emit_cell_overlays(cell, &cell_box, style, out);
            cell_text::emit_cell_text(cell, &cell_box, style, out);
            emit_cell_border(cell, &cell_box, style, out);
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
        emit_table_row(row, cell_boxes, r_idx, &style, out);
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

fn emit_cell_border(cell: &TableCell, b: &CellBox, style: &TableStyle<'_>, out: &mut String) {
    let borders = style.borders;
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
