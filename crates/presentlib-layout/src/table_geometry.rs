//! Geometry of native tables: cell rectangles and measured row heights fitted to a frame.

use crate::Rect;

/// Resolved geometry of a visible native table cell. Covered merge placeholders are `None`.
pub fn table_cell_rectangles(
    rows: &[Vec<presentlib_ir::TableCell>],
    weights: &[f32],
    rect: Rect,
) -> Vec<Vec<Option<Rect>>> {
    table_cell_rectangles_with_heights(rows, weights, rect, &[])
}

/// Cell geometry using measured row heights, rescaled to the rendered frame.
/// Empty or mismatched heights retain the legacy uniform geometry.
pub fn table_cell_rectangles_with_heights(
    rows: &[Vec<presentlib_ir::TableCell>],
    weights: &[f32],
    rect: Rect,
    heights: &[f32],
) -> Vec<Vec<Option<Rect>>> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let fractions = presentlib_ir::table_column_fractions(weights, cols);
    let grid = TableGrid {
        origin: rect,
        widths: fractions.iter().map(|f| rect.width * *f).collect(),
        heights: fit_table_row_heights(rows.len(), rect.height, heights),
        cols,
        row_count: rows.len(),
    };
    rows.iter()
        .enumerate()
        .map(|(ri, row)| {
            (0..cols)
                .map(|ci| grid.cell_rect(row.get(ci)?, ri, ci))
                .collect()
        })
        .collect()
}

/// Normalize the measured heights to a concrete frame. Surplus is spread evenly;
/// if the table was explicitly constrained too tightly, preserve proportions and
/// let the layout diagnostic report the unsatisfied minimum.
pub fn fit_table_row_heights(count: usize, height: f32, required: &[f32]) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    let total: f32 = required.iter().sum();
    if required.len() != count || total <= 0.0 || !total.is_finite() {
        return vec![height / count as f32; count];
    }
    if total > height {
        return required.iter().map(|h| h * height / total).collect();
    }
    let extra = (height - total) / count as f32;
    required.iter().map(|h| h + extra).collect()
}

/// Column widths and measured row heights of a table laid out inside `origin`.
struct TableGrid {
    origin: Rect,
    widths: Vec<f32>,
    heights: Vec<f32>,
    cols: usize,
    row_count: usize,
}

impl TableGrid {
    /// Rectangle of the cell at (`ri`, `ci`), spanning its clamped colspan and rowspan.
    /// Merge placeholders have no rectangle of their own.
    fn cell_rect(&self, cell: &presentlib_ir::TableCell, ri: usize, ci: usize) -> Option<Rect> {
        if cell.merged_h || cell.merged_v {
            return None;
        }
        let cs = cell.colspan.max(1).min(self.cols.saturating_sub(ci));
        let rs = cell.rowspan.max(1).min(self.row_count.saturating_sub(ri));
        Some(Rect {
            x: self.origin.x + self.widths[..ci].iter().sum::<f32>(),
            y: self.origin.y + self.heights[..ri].iter().sum::<f32>(),
            width: self.widths[ci..ci + cs].iter().sum(),
            height: self.heights[ri..ri + rs].iter().sum(),
        })
    }
}

pub fn mirror_table_cells(cells: &mut [Vec<Option<Rect>>], frame: Rect) {
    for cell in cells.iter_mut().flatten().flatten() {
        cell.x = frame.x + frame.width - (cell.x - frame.x) - cell.width;
    }
}
