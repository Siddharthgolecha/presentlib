//! Intrinsic box measurement of `MathNode` trees.

use super::{AXIS_DEPTH_RATIO, COLUMN_GAP_RATIO, ROW_GAP_RATIO, SCRIPT_SCALE};
use crate::{parser::MathNode, spacing};
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use std::cell::RefCell;

thread_local! {
    static SYSTEM_FONTS: RefCell<FontSystem> = RefCell::new(presentlib_fonts::preview_font_system());
    static BUNDLED_FONTS: RefCell<FontSystem> = RefCell::new(presentlib_fonts::bundled_font_system());
}

/// Ascent of ordinary glyphs above the baseline, as a fraction of the font size.
const GLYPH_ASCENT_RATIO: f32 = 0.78;
/// Default row ascent/descent split of the font size.
const ROW_ASCENT_RATIO: f32 = 0.75;
const IDENT_ADVANCE_RATIO: f32 = 0.54;
const NUMBER_ADVANCE_RATIO: f32 = 0.52;
const OPERATOR_ADVANCE_RATIO: f32 = 0.56;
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
pub(super) const CASES_TEXT_X_RATIO: f32 = 0.8;
pub(super) const CASES_COLUMN_GAP_RATIO: f32 = 1.2;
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
pub fn measure_node(node: &MathNode, fs: f32, text_font: &str) -> MathBox {
    match node {
        MathNode::Row(items) => measure_row(items, fs, text_font),
        MathNode::Ident(s) => MathBox::glyphs(fs * text_em(s, IDENT_ADVANCE_RATIO) + 1.0, fs),
        MathNode::Space(s) => MathBox {
            width: fs * s.chars().filter_map(spacing::space_em).sum::<f32>(),
            ..MathBox::EMPTY
        },
        MathNode::Text(s) => MathBox::glyphs(text_width(s, fs, text_font), fs),
        MathNode::Number(s) | MathNode::OperatorName(s) => {
            MathBox::glyphs(fs * text_em(s, NUMBER_ADVANCE_RATIO) + 1.0, fs)
        }
        MathNode::Operator(s) => measure_operator(s, fs),
        MathNode::Bold(inner) | MathNode::Upright(inner) | MathNode::Phantom(inner) => {
            measure_node(inner, fs, text_font)
        }
        MathNode::Frac(num, den) => measure_frac(num, den, fs, text_font),
        MathNode::Sqrt(rad) => measure_sqrt(rad, fs, text_font),
        MathNode::Sup(base, sup) => measure_sup(base, sup, fs, text_font),
        MathNode::Sub(base, sub) => measure_sub(base, sub, fs, text_font),
        MathNode::SubSup { base, sub, sup } => measure_subsup(base, sub, sup, fs, text_font),
        MathNode::Nary { sub, sup, body, .. } => measure_nary(sub, sup, body, fs, text_font),
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => measure_group(*pos_bottom, expr, label.as_deref(), fs, text_font),
        MathNode::Delim { left, right, inner } => {
            measure_delim(inner, fs, !left.is_empty(), !right.is_empty(), text_font)
        }
        MathNode::Cases(rows) => measure_cases(rows, fs, text_font),
        MathNode::Aligned(rows) => measure_aligned(rows, fs, text_font),
        MathNode::Matrix { rows, .. } => measure_matrix(rows, fs, text_font),
    }
}

fn text_width(text: &str, fs: f32, font: &str) -> f32 {
    let family = font
        .split(',')
        .next()
        .unwrap_or(font)
        .trim()
        .trim_matches(['\'', '"']);
    let family = match family {
        "sans-serif" => Family::SansSerif,
        "serif" => Family::Serif,
        "monospace" => Family::Monospace,
        family => Family::Name(family),
    };
    if !fs.is_finite() || fs <= 0.0 || text.is_empty() {
        return 0.0;
    }
    let fonts = if presentlib_ir::security::allows_filesystem_assets() {
        &SYSTEM_FONTS
    } else {
        &BUNDLED_FONTS
    };
    fonts.with(|fonts| {
        let mut fonts = fonts.borrow_mut();
        let mut buffer = Buffer::new(&mut fonts, Metrics::new(fs, fs));
        buffer.set_text(
            &mut fonts,
            text,
            Attrs::new().family(family),
            Shaping::Advanced,
        );
        buffer
            .layout_runs()
            .map(|run| run.line_w)
            .fold(0.0, f32::max)
    })
}

fn text_em(text: &str, default_advance: f32) -> f32 {
    text.chars()
        .map(|c| match c {
            'm' | 'M' | 'W' => 0.93,
            'w' => 0.75,
            'H' | 'N' => 0.73,
            'D' | 'K' | 'O' | 'Q' | 'U' => 0.69,
            'A' | 'B' | 'E' | 'G' | 'P' | 'R' | 'V' | 'X' => 0.64,
            'C' | 'F' | 'T' | 'Y' | 'Z' => 0.60,
            'I' | 'J' => 0.38,
            '0'..='9' => 0.55,
            ',' | '.' | ' ' => 0.27,
            's' => 0.45,
            'i' | 'l' => 0.31,
            '/' => 0.48,
            '\u{2009}' => 1.0 / 6.0,
            _ => default_advance,
        })
        .sum()
}

fn measure_operator(s: &str, fs: f32) -> MathBox {
    // Keep symbol advances stable across hosts. Wide arrows and circled operators
    // need more room than ordinary glyphs before adding inter-atom spacing.
    let ratio = match s {
        "⟶" | "⟵" => 1.55,
        "⊗" | "⊕" | "⇔" => 1.0,
        "↦" | "→" | "←" | "↔" | "⇒" => 0.95,
        "=" | "+" | "−" | "≤" | "≥" | "≠" | "≈" | "≡" | "∼" | "±" | "∓" | "×" | "÷" => {
            0.75
        }
        "∈" | "∉" | "⊂" | "⊆" | "⊊" | "⊃" | "⊇" => 0.72,
        "(" | ")" | "[" | "]" | "{" | "}" | "⟨" | "⟩" => 0.41,
        "|" | "′" | "·" | "∣" => 0.30,
        "," | ";" | ":" => 0.26,
        _ => OPERATOR_ADVANCE_RATIO,
    };
    MathBox::glyphs(char_count(s) * fs * ratio + PLAIN_OPERATOR_PAD_PT, fs)
}

fn measure_sqrt(rad: &MathNode, fs: f32, text_font: &str) -> MathBox {
    let rb = measure_node(rad, fs, text_font);
    MathBox {
        width: rb.width + fs * SQRT_SIGN_WIDTH_RATIO + SQRT_PAD_PT,
        ascent: rb.ascent + SQRT_BAR_RISE_PT,
        descent: rb.descent,
    }
}

fn measure_sup(base: &MathNode, sup: &MathNode, fs: f32, text_font: &str) -> MathBox {
    let bb = measure_node(base, fs, text_font);
    let sb = measure_node(sup, fs * SCRIPT_SCALE, text_font);
    MathBox {
        width: bb.width + sb.width + SCRIPT_GAP_PT,
        ascent: bb.ascent.max(fs * SUPERSCRIPT_RAISE_RATIO + sb.ascent),
        descent: bb.descent,
    }
}

fn measure_sub(base: &MathNode, sub: &MathNode, fs: f32, text_font: &str) -> MathBox {
    let bb = measure_node(base, fs, text_font);
    let sb = measure_node(sub, fs * SCRIPT_SCALE, text_font);
    MathBox {
        width: bb.width + sb.width + SCRIPT_GAP_PT,
        ascent: bb.ascent,
        descent: bb.descent.max(fs * AXIS_DEPTH_RATIO + sb.descent),
    }
}

fn measure_subsup(
    base: &MathNode,
    sub: &MathNode,
    sup: &MathNode,
    fs: f32,
    text_font: &str,
) -> MathBox {
    let bb = measure_node(base, fs, text_font);
    let sb = measure_node(sub, fs * SCRIPT_SCALE, text_font);
    let sp = measure_node(sup, fs * SCRIPT_SCALE, text_font);
    MathBox {
        width: bb.width + sb.width.max(sp.width) + SUBSUP_GAP_PT,
        ascent: bb.ascent.max(fs * SUPERSCRIPT_RAISE_RATIO + sp.ascent),
        descent: bb.descent.max(fs * AXIS_DEPTH_RATIO + sb.descent),
    }
}

fn measure_delim(inner: &MathNode, fs: f32, left: bool, right: bool, text_font: &str) -> MathBox {
    let ib = measure_node(inner, fs, text_font);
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

fn measure_row(items: &[MathNode], fs: f32, text_font: &str) -> MathBox {
    let mut row = MathBox {
        width: 0.0,
        ascent: fs * ROW_ASCENT_RATIO,
        descent: fs * AXIS_DEPTH_RATIO,
    };
    for (item, gap, _) in spacing::row(items) {
        let b = measure_node(item, fs, text_font);
        row.width += b.width + gap.map_or(0.0, |gap| fs * gap.width());
        row.ascent = row.ascent.max(b.ascent);
        row.descent = row.descent.max(b.descent);
    }
    row
}

fn measure_frac(num: &MathNode, den: &MathNode, fs: f32, text_font: &str) -> MathBox {
    let nb = measure_node(num, fs * FRAC_CONTENT_SCALE, text_font);
    let db = measure_node(den, fs * FRAC_CONTENT_SCALE, text_font);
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
    text_font: &str,
) -> f32 {
    let limit_width = |n: &Option<Box<MathNode>>| {
        n.as_deref()
            .map(|n| measure_node(n, fs * NARY_LIMIT_SCALE, text_font).width)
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
    text_font: &str,
) -> MathBox {
    let core_w = nary_core_width(sub, sup, fs, text_font);
    let body_box = body.as_deref().map(|n| measure_node(n, fs, text_font));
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

fn measure_group(
    pos_bottom: bool,
    expr: &MathNode,
    label: Option<&MathNode>,
    fs: f32,
    text_font: &str,
) -> MathBox {
    let eb = measure_node(expr, fs, text_font);
    let lb = label.map(|l| measure_node(l, fs * GROUP_LABEL_SCALE, text_font));
    let width = eb.width.max(lb.map(|b| b.width).unwrap_or(0.0)) + GROUP_PAD_PT;
    let extra =
        fs * GROUP_BRACE_HEIGHT_RATIO + lb.map(|b| b.height() + GROUP_LABEL_GAP_PT).unwrap_or(0.0);
    MathBox {
        width,
        ascent: eb.ascent + if pos_bottom { 0.0 } else { extra },
        descent: eb.descent + if pos_bottom { extra } else { 0.0 },
    }
}

fn row_gap(index: usize, count: usize, fs: f32) -> f32 {
    if index + 1 < count {
        fs * ROW_GAP_RATIO
    } else {
        0.0
    }
}

fn measure_cases(rows: &[(MathNode, Option<MathNode>)], fs: f32, text_font: &str) -> MathBox {
    let metrics = CasesMetrics::of(rows, fs, text_font);
    MathBox::centred_block(metrics.width, metrics.total_height, fs)
}

pub(super) struct CasesMetrics {
    width: f32,
    pub expression_width: f32,
    pub total_height: f32,
    pub rows: Vec<CaseRow>,
}

pub(super) struct CaseRow {
    pub expression_ascent: f32,
    pub advance: f32,
}

impl CasesMetrics {
    pub(super) fn of(rows: &[(MathNode, Option<MathNode>)], fs: f32, text_font: &str) -> Self {
        let mut expression_width = 0.0f32;
        let mut condition_width = 0.0f32;
        let mut total_height = 0.0;
        let mut placement = Vec::with_capacity(rows.len());
        for (index, (expression, condition)) in rows.iter().enumerate() {
            let expression = measure_node(expression, fs, text_font);
            let condition = condition
                .as_ref()
                .map_or(MathBox::EMPTY, |node| measure_node(node, fs, text_font));
            expression_width = expression_width.max(expression.width);
            condition_width = condition_width.max(condition.width);
            let advance =
                expression.height().max(condition.height()) + row_gap(index, rows.len(), fs);
            total_height += advance;
            placement.push(CaseRow {
                expression_ascent: expression.ascent,
                advance,
            });
        }
        let column_gap = if condition_width > 0.0 {
            fs * CASES_COLUMN_GAP_RATIO
        } else {
            0.0
        };
        Self {
            width: fs * CASES_TEXT_X_RATIO
                + expression_width
                + column_gap
                + condition_width
                + BLOCK_PAD_PT,
            expression_width,
            total_height,
            rows: placement,
        }
    }
}

fn measure_aligned(rows: &[Vec<MathNode>], fs: f32, text_font: &str) -> MathBox {
    let grid = GridMetrics::of(rows, fs, text_font, GridKind::Aligned);
    MathBox::centred_block(grid.width + BLOCK_PAD_PT, grid.total_height, fs)
}

#[derive(Clone, Copy)]
pub(super) enum GridKind {
    Aligned,
    Matrix,
}

/// Shared column origins and row baselines for intrinsic sizing and SVG placement.
pub(super) struct GridMetrics {
    pub width: f32,
    pub total_height: f32,
    pub rows: Vec<GridRow>,
}

pub(super) struct GridRow {
    pub baseline: f32,
    pub offsets: Vec<f32>,
}

impl GridMetrics {
    pub(super) fn of(rows: &[Vec<MathNode>], fs: f32, text_font: &str, kind: GridKind) -> Self {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut col_widths = vec![0.0f32; cols];
        let mut measured = Vec::with_capacity(rows.len());
        let mut total_height = 0.0;
        for (r_idx, row) in rows.iter().enumerate() {
            let mut ascent = fs * ROW_ASCENT_RATIO;
            let mut descent = fs - ascent;
            let mut offsets = Vec::with_capacity(row.len());
            for (c_idx, cell) in row.iter().enumerate() {
                let b = measure_node(cell, fs, text_font);
                col_widths[c_idx] = col_widths[c_idx].max(b.width);
                ascent = ascent.max(b.ascent);
                descent = descent.max(b.descent);
                offsets.push(b.width);
            }
            measured.push(GridRow {
                baseline: total_height + ascent,
                offsets,
            });
            total_height += ascent + descent + row_gap(r_idx, rows.len(), fs);
        }

        // Aligned columns alternate right and left, with a gap only between
        // pairs. Matrices use left-aligned columns with a gap at every boundary.
        let mut width = 0.0;
        let mut starts = Vec::with_capacity(cols);
        for (index, column) in col_widths.into_iter().enumerate() {
            let right = matches!(kind, GridKind::Aligned) && index % 2 == 0;
            if index > 0 && (matches!(kind, GridKind::Matrix) || right) {
                width += fs * COLUMN_GAP_RATIO;
            }
            starts.push((width, column, right));
            width += column;
        }
        for row in &mut measured {
            for (x, &(start, column, right)) in row.offsets.iter_mut().zip(&starts) {
                *x = if right { start + column - *x } else { start };
            }
        }
        Self {
            width,
            total_height,
            rows: measured,
        }
    }
}

fn measure_matrix(rows: &[Vec<MathNode>], fs: f32, text_font: &str) -> MathBox {
    let metrics = GridMetrics::of(rows, fs, text_font, GridKind::Matrix);
    let width = metrics.width + fs * MATRIX_BRACKET_RATIO;
    MathBox::centred_block(width, metrics.total_height, fs)
}
