//! Intrinsic box measurement of `MathNode` trees.

use super::{AXIS_DEPTH_RATIO, COLUMN_GAP_RATIO, ROW_GAP_RATIO, SCRIPT_SCALE};
use crate::parser::{MathNode, is_spaced_operator};

/// Ascent of ordinary glyphs above the baseline, as a fraction of the font size.
const GLYPH_ASCENT_RATIO: f32 = 0.78;
/// Default row ascent/descent split of the font size.
const ROW_ASCENT_RATIO: f32 = 0.75;
const IDENT_ADVANCE_RATIO: f32 = 0.54;
const NUMBER_ADVANCE_RATIO: f32 = 0.52;
const OPERATOR_ADVANCE_RATIO: f32 = 0.56;
const SPACED_OPERATOR_PAD_RATIO: f32 = 0.5;
const PLAIN_OPERATOR_PAD_PT: f32 = 0.5;
const FRAC_CONTENT_SCALE: f32 = 0.85;
const FRAC_NUM_LIFT_RATIO: f32 = 0.35;
const FRAC_DEN_DROP_RATIO: f32 = 0.1;
const FRAC_PAD_PT: f32 = 6.0;
const SQRT_SIGN_WIDTH_RATIO: f32 = 0.75;
const SQRT_PAD_PT: f32 = 3.0;
const SQRT_BAR_RISE_PT: f32 = 3.5;
const SUPERSCRIPT_RAISE_RATIO: f32 = 0.45;
const SCRIPT_GAP_PT: f32 = 1.0;
const SUBSUP_GAP_PT: f32 = 1.5;
const NARY_LIMIT_SCALE: f32 = 0.65;
const NARY_OPERATOR_WIDTH_RATIO: f32 = 1.1;
const NARY_PAD_PT: f32 = 4.0;
const NARY_BODY_GAP_RATIO: f32 = 0.15;
const NARY_ASCENT_RATIO: f32 = 0.95;
const NARY_DESCENT_RATIO: f32 = 0.45;
const NARY_LIMIT_HEIGHT_RATIO: f32 = 0.55;
const GROUP_LABEL_SCALE: f32 = 0.72;
const GROUP_BRACE_HEIGHT_RATIO: f32 = 0.45;
const GROUP_PAD_PT: f32 = 4.0;
const GROUP_LABEL_GAP_PT: f32 = 2.0;
const DELIM_WIDTH_RATIO: f32 = 0.9;
const DELIM_EXTENT_PT: f32 = 2.0;
const CASES_BRACE_RATIO: f32 = 0.8;
const CASES_COLUMN_GAP_RATIO: f32 = 1.2;
const BLOCK_PAD_PT: f32 = 4.0;
const MATRIX_BRACKET_RATIO: f32 = 1.0;

/// Box around a laid-out math fragment.
#[derive(Debug, Clone, Copy)]
pub struct MathBox {
    pub width: f32,
    /// Height above the mathematical baseline.
    pub ascent: f32,
    /// Depth below the mathematical baseline.
    pub descent: f32,
}

impl MathBox {
    pub const EMPTY: Self = Self {
        width: 0.0,
        ascent: 0.0,
        descent: 0.0,
    };

    pub fn height(self) -> f32 {
        self.ascent + self.descent
    }

    /// A box with the usual glyph ascent/descent and the given width.
    fn glyphs(width: f32, fs: f32) -> Self {
        Self {
            width,
            ascent: fs * GLYPH_ASCENT_RATIO,
            descent: fs * AXIS_DEPTH_RATIO,
        }
    }

    /// A vertically centred block (on the math axis) of the given width and total height.
    pub(super) fn centred_block(width: f32, total_h: f32, fs: f32) -> Self {
        let half = total_h * 0.5;
        Self {
            width,
            ascent: half + fs * AXIS_DEPTH_RATIO,
            descent: (half - fs * AXIS_DEPTH_RATIO).max(fs * AXIS_DEPTH_RATIO),
        }
    }
}

/// Measure a `MathNode` at `font_size_pt`.
pub fn measure_node(node: &MathNode, fs: f32) -> MathBox {
    match node {
        MathNode::Row(items) => measure_row(items, fs),
        MathNode::Ident(s) => MathBox::glyphs(fs * text_em(s, IDENT_ADVANCE_RATIO) + 1.0, fs),
        MathNode::Text(s) if s == "\u{200b}" => MathBox {
            width: -fs / 6.0,
            ..MathBox::EMPTY
        },
        MathNode::Text(s) if s.chars().all(char::is_whitespace) => MathBox {
            width: fs * text_em(s, NUMBER_ADVANCE_RATIO),
            ..MathBox::EMPTY
        },
        MathNode::Number(s) | MathNode::Text(s) => {
            MathBox::glyphs(fs * text_em(s, NUMBER_ADVANCE_RATIO) + 1.0, fs)
        }
        MathNode::Operator(s) => measure_operator(s, fs),
        MathNode::Bold(inner) | MathNode::Upright(inner) | MathNode::Phantom(inner) => {
            measure_node(inner, fs)
        }
        MathNode::Frac(num, den) => measure_frac(num, den, fs),
        MathNode::Sqrt(rad) => measure_sqrt(rad, fs),
        MathNode::Sup(base, sup) => measure_sup(base, sup, fs),
        MathNode::Sub(base, sub) => measure_sub(base, sub, fs),
        MathNode::SubSup { base, sub, sup } => measure_subsup(base, sub, sup, fs),
        MathNode::Nary { sub, sup, body, .. } => measure_nary(sub, sup, body, fs),
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => measure_group(*pos_bottom, expr, label.as_deref(), fs),
        MathNode::Delim { left, right, inner } => {
            measure_delim(inner, fs, !left.is_empty(), !right.is_empty())
        }
        MathNode::Cases(rows) => measure_cases(rows, fs),
        MathNode::Aligned(rows) => measure_aligned(rows, fs),
        MathNode::Matrix { rows, .. } => measure_matrix(rows, fs),
    }
}

fn text_em(text: &str, default_advance: f32) -> f32 {
    text.chars()
        .map(|c| match c {
            'm' | 'M' | 'W' => 0.93,
            'w' | 'G' => 0.77,
            'X' | 'Z' => 0.71,
            'H' => 0.82,
            '1' => 0.41,
            '0' | '2'..='9' => 0.58,
            '.' | ' ' => 0.27,
            's' => 0.45,
            'i' | 'l' => 0.31,
            '/' => 0.48,
            '\u{2009}' => 1.0 / 6.0,
            _ => default_advance,
        })
        .sum()
}

fn measure_operator(s: &str, fs: f32) -> MathBox {
    let extra = if is_spaced_operator(s) {
        fs * SPACED_OPERATOR_PAD_RATIO
    } else {
        PLAIN_OPERATOR_PAD_PT
    };
    let ratio = match s {
        "⊗" | "⊕" => 0.83,
        "⟨" | "⟩" => 0.48,
        "|" | "′" => 0.3,
        _ => OPERATOR_ADVANCE_RATIO,
    };
    MathBox::glyphs(char_count(s) * fs * ratio + extra, fs)
}

fn measure_sqrt(rad: &MathNode, fs: f32) -> MathBox {
    let rb = measure_node(rad, fs);
    MathBox {
        width: rb.width + fs * SQRT_SIGN_WIDTH_RATIO + SQRT_PAD_PT,
        ascent: rb.ascent + SQRT_BAR_RISE_PT,
        descent: rb.descent,
    }
}

fn measure_sup(base: &MathNode, sup: &MathNode, fs: f32) -> MathBox {
    let bb = measure_node(base, fs);
    let sb = measure_node(sup, fs * SCRIPT_SCALE);
    MathBox {
        width: bb.width + sb.width + SCRIPT_GAP_PT,
        ascent: bb.ascent.max(fs * SUPERSCRIPT_RAISE_RATIO + sb.ascent),
        descent: bb.descent,
    }
}

fn measure_sub(base: &MathNode, sub: &MathNode, fs: f32) -> MathBox {
    let bb = measure_node(base, fs);
    let sb = measure_node(sub, fs * SCRIPT_SCALE);
    MathBox {
        width: bb.width + sb.width + SCRIPT_GAP_PT,
        ascent: bb.ascent,
        descent: bb.descent.max(fs * AXIS_DEPTH_RATIO + sb.descent),
    }
}

fn measure_subsup(base: &MathNode, sub: &MathNode, sup: &MathNode, fs: f32) -> MathBox {
    let bb = measure_node(base, fs);
    let sb = measure_node(sub, fs * SCRIPT_SCALE);
    let sp = measure_node(sup, fs * SCRIPT_SCALE);
    MathBox {
        width: bb.width + sb.width.max(sp.width) + SUBSUP_GAP_PT,
        ascent: bb.ascent.max(fs * SUPERSCRIPT_RAISE_RATIO + sp.ascent),
        descent: bb.descent.max(fs * AXIS_DEPTH_RATIO + sb.descent),
    }
}

fn measure_delim(inner: &MathNode, fs: f32, left: bool, right: bool) -> MathBox {
    let ib = measure_node(inner, fs);
    MathBox {
        width: ib.width
            + fs * DELIM_WIDTH_RATIO * 0.5 * f32::from(u8::from(left) + u8::from(right)),
        ascent: ib.ascent + DELIM_EXTENT_PT,
        descent: ib.descent + DELIM_EXTENT_PT,
    }
}

fn char_count(s: &str) -> f32 {
    s.chars().count() as f32
}

fn measure_row(items: &[MathNode], fs: f32) -> MathBox {
    let mut row = MathBox {
        width: 0.0,
        ascent: fs * ROW_ASCENT_RATIO,
        descent: fs * AXIS_DEPTH_RATIO,
    };
    for item in items {
        let b = measure_node(item, fs);
        row.width += b.width;
        row.ascent = row.ascent.max(b.ascent);
        row.descent = row.descent.max(b.descent);
    }
    row
}

fn measure_frac(num: &MathNode, den: &MathNode, fs: f32) -> MathBox {
    let nb = measure_node(num, fs * FRAC_CONTENT_SCALE);
    let db = measure_node(den, fs * FRAC_CONTENT_SCALE);
    MathBox {
        width: nb.width.max(db.width) + FRAC_PAD_PT,
        ascent: nb.height() + fs * FRAC_NUM_LIFT_RATIO,
        descent: db.height() + fs * FRAC_DEN_DROP_RATIO,
    }
}

/// Width of an n-ary operator column (operator glyph plus its limits).
pub(super) fn nary_core_width(
    sub: &Option<Box<MathNode>>,
    sup: &Option<Box<MathNode>>,
    fs: f32,
) -> f32 {
    let limit_width = |n: &Option<Box<MathNode>>| {
        n.as_deref()
            .map(|n| measure_node(n, fs * NARY_LIMIT_SCALE).width)
            .unwrap_or(0.0)
    };
    (fs * NARY_OPERATOR_WIDTH_RATIO)
        .max(limit_width(sub))
        .max(limit_width(sup))
        + NARY_PAD_PT
}

fn measure_nary(
    sub: &Option<Box<MathNode>>,
    sup: &Option<Box<MathNode>>,
    body: &Option<Box<MathNode>>,
    fs: f32,
) -> MathBox {
    let core_w = nary_core_width(sub, sup, fs);
    let body_box = body.as_deref().map(|n| measure_node(n, fs));
    let body_w = body_box
        .map(|b| b.width + fs * NARY_BODY_GAP_RATIO)
        .unwrap_or(0.0);
    let limit_height = if sup.is_some() {
        fs * NARY_LIMIT_HEIGHT_RATIO
    } else {
        0.0
    };
    let limit_depth = if sub.is_some() {
        fs * NARY_LIMIT_HEIGHT_RATIO
    } else {
        0.0
    };
    MathBox {
        width: core_w + body_w,
        ascent: (fs * NARY_ASCENT_RATIO + limit_height)
            .max(body_box.map(|b| b.ascent).unwrap_or(0.0)),
        descent: (fs * NARY_DESCENT_RATIO + limit_depth)
            .max(body_box.map(|b| b.descent).unwrap_or(0.0)),
    }
}

fn measure_group(pos_bottom: bool, expr: &MathNode, label: Option<&MathNode>, fs: f32) -> MathBox {
    let eb = measure_node(expr, fs);
    let lb = label.map(|l| measure_node(l, fs * GROUP_LABEL_SCALE));
    let width = eb.width.max(lb.map(|b| b.width).unwrap_or(0.0)) + GROUP_PAD_PT;
    let extra =
        fs * GROUP_BRACE_HEIGHT_RATIO + lb.map(|b| b.height() + GROUP_LABEL_GAP_PT).unwrap_or(0.0);
    MathBox {
        width,
        ascent: eb.ascent + if pos_bottom { 0.0 } else { extra },
        descent: eb.descent + if pos_bottom { extra } else { 0.0 },
    }
}

fn optional_box(node: &Option<MathNode>, fs: f32) -> MathBox {
    node.as_ref()
        .map(|n| measure_node(n, fs))
        .unwrap_or(MathBox::EMPTY)
}

fn row_gap(index: usize, count: usize, fs: f32) -> f32 {
    if index + 1 < count {
        fs * ROW_GAP_RATIO
    } else {
        0.0
    }
}

fn measure_cases(rows: &[(MathNode, Option<MathNode>)], fs: f32) -> MathBox {
    let mut col1_w = 0.0f32;
    let mut col2_w = 0.0f32;
    let mut total_h = 0.0f32;
    for (idx, (expr, cond)) in rows.iter().enumerate() {
        let eb = measure_node(expr, fs);
        let cb = optional_box(cond, fs);
        col1_w = col1_w.max(eb.width);
        col2_w = col2_w.max(cb.width);
        total_h += eb.height().max(cb.height()) + row_gap(idx, rows.len(), fs);
    }
    let gap = if col2_w > 0.0 {
        fs * CASES_COLUMN_GAP_RATIO
    } else {
        0.0
    };
    let width = fs * CASES_BRACE_RATIO + col1_w + gap + col2_w + BLOCK_PAD_PT;
    MathBox::centred_block(width, total_h, fs)
}

fn measure_aligned(rows: &[Vec<MathNode>], fs: f32) -> MathBox {
    let mut max_w = 0.0f32;
    let mut total_h = 0.0f32;
    for (idx, row) in rows.iter().enumerate() {
        let mut row_w = 0.0f32;
        let mut row_h = fs;
        for c in row {
            let b = measure_node(c, fs);
            row_w += b.width;
            row_h = row_h.max(b.height());
        }
        max_w = max_w.max(row_w);
        total_h += row_h + row_gap(idx, rows.len(), fs);
    }
    MathBox::centred_block(max_w + BLOCK_PAD_PT, total_h, fs)
}

/// Column widths, row heights and total height of a matrix.
pub(super) struct MatrixMetrics {
    pub col_widths: Vec<f32>,
    pub row_heights: Vec<f32>,
    pub cell_boxes: Vec<Vec<MathBox>>,
    pub total_height: f32,
}

impl MatrixMetrics {
    pub(super) fn of(rows: &[Vec<MathNode>], fs: f32) -> Self {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
        let mut col_widths = vec![0.0f32; cols];
        let mut row_heights = Vec::with_capacity(rows.len());
        let mut cell_boxes = Vec::with_capacity(rows.len());
        let mut total_height = 0.0f32;
        for (r_idx, row) in rows.iter().enumerate() {
            let mut row_h = fs;
            let mut row_boxes = Vec::with_capacity(row.len());
            for (c_idx, cell) in row.iter().enumerate() {
                let b = measure_node(cell, fs);
                col_widths[c_idx] = col_widths[c_idx].max(b.width);
                row_h = row_h.max(b.height());
                row_boxes.push(b);
            }
            row_heights.push(row_h);
            cell_boxes.push(row_boxes);
            total_height += row_h + row_gap(r_idx, rows.len(), fs);
        }
        Self {
            col_widths,
            row_heights,
            cell_boxes,
            total_height,
        }
    }

    /// Width of the cells and the gaps between columns, without brackets.
    pub(super) fn inner_width(&self, fs: f32) -> f32 {
        self.col_widths.iter().sum::<f32>()
            + (self.col_widths.len().saturating_sub(1) as f32) * fs * COLUMN_GAP_RATIO
    }
}

fn measure_matrix(rows: &[Vec<MathNode>], fs: f32) -> MathBox {
    let metrics = MatrixMetrics::of(rows, fs);
    let width = metrics.inner_width(fs) + fs * MATRIX_BRACKET_RATIO;
    MathBox::centred_block(width, metrics.total_height, fs)
}
