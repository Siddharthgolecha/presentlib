//! Vector SVG renderer for the native `<table>` primitive.

mod cell_text;
mod overlays;

use presentlib_ir::theme::TablePalette;
use presentlib_ir::{TableBorder, TableCell, Theme};
use presentlib_layout::{LayoutNode, Rect, fit_table_row_heights};

use crate::renderer::SvgRenderer;

/// A table node's content and presentation.
pub(crate) struct TableParams<'a> {
    pub rows: &'a [Vec<TableCell>],
    pub borders: TableBorder,
    pub header_fill: Option<&'a str>,
    pub zebra: bool,
}

const BORDER_WIDTH_PT: f32 = 0.75;

/// Resolved colours and geometry shared by every cell of one table.
struct TableStyle<'a> {
    ln: &'a LayoutNode,
    theme: &'a Theme,
    borders: TableBorder,
    palette: TablePalette,
    zebra: bool,
}

fn resolve_table_style<'a>(
    ln: &'a LayoutNode,
    params: &TableParams<'a>,
    theme: &'a Theme,
) -> TableStyle<'a> {
    TableStyle {
        ln,
        theme,
        borders: params.borders,
        palette: TablePalette::resolve(theme, params.header_fill),
        zebra: params.zebra,
    }
}

fn emit_table_row(
    row: &[TableCell],
    cell_boxes: &[Option<Rect>],
    r_idx: usize,
    style: &TableStyle<'_>,
    renderer: &mut SvgRenderer<'_>,
) {
    for (cell, rect) in row.iter().zip(cell_boxes) {
        if let Some(rect) = rect {
            emit_cell_background(cell, r_idx, rect, style, &mut renderer.out);
            overlays::emit_cell_overlays(cell, rect, style, &mut renderer.out);
            cell_text::emit_cell_text(cell, *rect, style, renderer);
            emit_cell_border(cell, rect, style, &mut renderer.out);
        }
    }
}

pub(crate) fn emit_table_svg(
    ln: &LayoutNode,
    params: &TableParams<'_>,
    cell_frames: &[Vec<Option<Rect>>],
    renderer: &mut SvgRenderer<'_>,
) {
    let rows = params.rows;
    if rows.is_empty() {
        return;
    }
    let r = ln.rect;
    let style = resolve_table_style(ln, params, renderer.theme);

    let heights = fit_table_row_heights(rows.len(), r.height, &ln.table_row_heights_pt);
    let mut ry = r.y;
    for (r_idx, (row, cell_boxes)) in rows.iter().zip(cell_frames).enumerate() {
        let row_h = heights[r_idx];
        emit_table_row(row, cell_boxes, r_idx, &style, renderer);
        if params.borders == TableBorder::Horizontal {
            renderer.out.push_str(&format!(
                "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{BORDER_WIDTH_PT}\"/>\n",
                r.x,
                ry + row_h,
                r.x + r.width,
                ry + row_h,
                style.palette.border.to_css()
            ));
        }
        ry += row_h;
    }
}

fn emit_cell_background(
    cell: &TableCell,
    row_idx: usize,
    b: &Rect,
    style: &TableStyle<'_>,
    out: &mut String,
) {
    let default_bg = if cell.header && !cell.row_header {
        Some(style.palette.header_fill)
    } else if style.zebra && row_idx % 2 == 1 {
        Some(style.palette.zebra_fill)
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

fn emit_cell_border(cell: &TableCell, b: &Rect, style: &TableStyle<'_>, out: &mut String) {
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
        if let Some(color) = color.or(enabled.then_some(style.palette.border)) {
            out.push_str(&format!("  <line data-side=\"{side}\" x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{BORDER_WIDTH_PT}\"/>\n", color.to_css()));
        }
    }
}
