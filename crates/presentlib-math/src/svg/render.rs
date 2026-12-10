//! Vector SVG rendering of `MathNode` trees.

use presentlib_ir::text::xml_escape;

use super::measure::{MathBox, MatrixMetrics, aligned_row_height, measure_node, nary_core_width};
use super::{AXIS_DEPTH_RATIO, COLUMN_GAP_RATIO, ROW_GAP_RATIO, SCRIPT_SCALE};
use crate::parser::{MathNode, is_spaced_operator};

const FONT_FAMILY: &str = "Georgia, 'Cambria Math', serif";
const NORMAL_WEIGHT: &str = "400";
const BOLD_WEIGHT: &str = "700";
const SPACED_OPERATOR_SHIFT_RATIO: f32 = 0.25;
const FRAC_CONTENT_SCALE: f32 = 0.85;
const FRAC_BAR_RISE_RATIO: f32 = 0.3;
const FRAC_BAR_INSET_PT: f32 = 2.0;
const FRAC_NUM_GAP_PT: f32 = 2.0;
const FRAC_DEN_GAP_PT: f32 = 2.5;
const SQRT_BAR_GAP_PT: f32 = 2.0;
const SQRT_TICK_START_PT: f32 = 1.0;
const SQRT_RADICAND_X_RATIO: f32 = 0.65;
const SQRT_RADICAND_PAD_PT: f32 = 1.5;
const SQRT_BAR_OVERHANG_PT: f32 = 2.0;
const SQRT_STROKE_PT: f32 = 1.1;
const SCRIPT_GAP_PT: f32 = 0.5;
const SUPERSCRIPT_LIFT_RATIO: f32 = 0.42;
const NARY_LIMIT_SCALE: f32 = 0.65;
const NARY_GLYPH_SCALE: f32 = 1.45;
const NARY_GLYPH_DROP_RATIO: f32 = 0.12;
const NARY_SUP_LIFT_RATIO: f32 = 0.95;
const NARY_SUB_DROP_RATIO: f32 = 0.78;
const NARY_BODY_GAP_RATIO: f32 = 0.15;
const GROUP_LABEL_SCALE: f32 = 0.72;
const GROUP_PAD_PT: f32 = 2.0;
const GROUP_GAP_PT: f32 = 1.5;
const GROUP_BRACE_HEIGHT_RATIO: f32 = 0.35;
const GROUP_BRACE_CORNER_PT: f32 = 4.0;
const GROUP_BRACE_TIP_PT: f32 = 2.5;
const GROUP_LABEL_GAP_PT: f32 = 3.0;
const GROUP_STROKE_PT: f32 = 0.9;
const DELIM_GLYPH_SCALE: f32 = 1.15;
const DELIM_ADVANCE_RATIO: f32 = 0.45;
const CASES_BRACE_X_RATIO: f32 = 0.5;
const CASES_TEXT_X_RATIO: f32 = 0.8;
const CASES_COLUMN_GAP_RATIO: f32 = 1.2;
const CASES_STROKE_PT: f32 = 1.2;
const ALIGNED_INSET_PT: f32 = 2.0;
const ALIGNED_DEFAULT_ASCENT_RATIO: f32 = 0.75;
const MATRIX_CELL_X_RATIO: f32 = 0.5;
const MATRIX_LEFT_BAR_PT: f32 = 3.0;
const MATRIX_RIGHT_BAR_GAP_PT: f32 = 4.0;
const MATRIX_STROKE_PT: f32 = 1.2;

/// Style inherited down the tree while rendering.
#[derive(Clone, Copy)]
struct Paint<'a> {
    color: &'a str,
    bold: bool,
}

impl Paint<'_> {
    fn weight(&self) -> &'static str {
        if self.bold {
            BOLD_WEIGHT
        } else {
            NORMAL_WEIGHT
        }
    }
}

/// Cursor/styling context passed down while emitting SVG nodes.
#[derive(Clone, Copy)]
struct DrawCursor<'a> {
    x: f32,
    baseline_y: f32,
    fs: f32,
    paint: Paint<'a>,
}

/// Parameters for centering and rendering a `MathNode` into SVG.
#[derive(Debug, Clone, Copy)]
pub struct MathBoxParams<'a> {
    pub node: &'a MathNode,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub fs: f32,
    pub color_css: &'a str,
}

/// Render a `MathNode` centered inside `(x, y, width, height)` into SVG elements.
pub fn render_svg_box(params: &MathBoxParams<'_>, out: &mut String) {
    let b = measure_node(params.node, params.fs);
    let start_x = params.x + ((params.width - b.width) * 0.5).max(0.0);
    let baseline_y = params.y + ((params.height - b.height()) * 0.5).max(0.0) + b.ascent;
    let paint = Paint {
        color: params.color_css,
        bold: false,
    };
    emit_svg(params.node, start_x, baseline_y, params.fs, paint, out);
}

/// `<text>` element; `extra_attrs` is inserted between `font-size` and `fill`.
fn text_el(x: f32, baseline_y: f32, fs: f32, attrs: &str, color: &str, text: &str) -> String {
    format!(
        "  <text x=\"{x:.2}\" y=\"{baseline_y:.2}\" font-family=\"{FONT_FAMILY}\" font-size=\"{fs:.2}\"{attrs} fill=\"{color}\">{}</text>\n",
        xml_escape(text)
    )
}

fn stroke_line(x1: f32, y1: f32, x2: f32, y2: f32, color: &str, width: f32) -> String {
    format!(
        "  <line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{color}\" stroke-width=\"{width}\"/>\n"
    )
}

fn emit_svg(node: &MathNode, x: f32, baseline_y: f32, fs: f32, paint: Paint<'_>, out: &mut String) {
    match node {
        MathNode::Row(items) => {
            let mut cx = x;
            for item in items {
                emit_svg(item, cx, baseline_y, fs, paint, out);
                cx += measure_node(item, fs).width;
            }
        }
        MathNode::Ident(s) => {
            let attrs = format!(" font-weight=\"{}\" font-style=\"italic\"", paint.weight());
            out.push_str(&text_el(x, baseline_y, fs, &attrs, paint.color, s));
        }
        MathNode::Number(s) | MathNode::Text(s) => {
            let attrs = format!(" font-weight=\"{}\"", paint.weight());
            out.push_str(&text_el(x, baseline_y, fs, &attrs, paint.color, s));
        }
        MathNode::Operator(s) => {
            let ox = if is_spaced_operator(s) {
                x + fs * SPACED_OPERATOR_SHIFT_RATIO
            } else {
                x
            };
            let attrs = format!(" font-weight=\"{}\"", paint.weight());
            out.push_str(&text_el(ox, baseline_y, fs, &attrs, paint.color, s));
        }
        MathNode::Bold(inner) => emit_svg(
            inner,
            x,
            baseline_y,
            fs,
            Paint {
                bold: true,
                ..paint
            },
            out,
        ),
        MathNode::Frac(num, den) => {
            let cur = DrawCursor {
                x,
                baseline_y,
                fs,
                paint,
            };
            emit_frac(node, num, den, cur, out);
        }
        MathNode::Sqrt(rad) => emit_sqrt(rad, x, baseline_y, fs, paint, out),
        MathNode::Sup(base, sup) => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, paint, out);
            emit_superscript(sup, x + bb.width, baseline_y, fs, paint, out);
        }
        MathNode::Sub(base, sub) => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, paint, out);
            emit_subscript(sub, x + bb.width, baseline_y, fs, paint, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, paint, out);
            emit_superscript(sup, x + bb.width, baseline_y, fs, paint, out);
            emit_subscript(sub, x + bb.width, baseline_y, fs, paint, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            let cur = DrawCursor {
                x,
                baseline_y,
                fs,
                paint,
            };
            emit_nary(op, sub, sup, body, cur, out);
        }
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => {
            let cur = DrawCursor {
                x,
                baseline_y,
                fs,
                paint,
            };
            emit_group(node, *pos_bottom, expr, label.as_deref(), cur, out);
        }
        MathNode::Delim { left, right, inner } => {
            let cur = DrawCursor {
                x,
                baseline_y,
                fs,
                paint,
            };
            emit_delim(left, right, inner, cur, out);
        }
        MathNode::Cases(rows) => emit_cases(rows, x, baseline_y, fs, paint, out),
        MathNode::Aligned(rows) => emit_aligned(rows, x, baseline_y, fs, paint, out),
        MathNode::Matrix { left, right, rows } => {
            let cur = DrawCursor {
                x,
                baseline_y,
                fs,
                paint,
            };
            emit_matrix(!left.is_empty(), !right.is_empty(), rows, cur, out);
        }
    }
}

fn emit_superscript(
    sup: &MathNode,
    x: f32,
    baseline_y: f32,
    fs: f32,
    paint: Paint<'_>,
    out: &mut String,
) {
    emit_svg(
        sup,
        x + SCRIPT_GAP_PT,
        baseline_y - fs * SUPERSCRIPT_LIFT_RATIO,
        fs * SCRIPT_SCALE,
        paint,
        out,
    );
}

fn emit_subscript(
    sub: &MathNode,
    x: f32,
    baseline_y: f32,
    fs: f32,
    paint: Paint<'_>,
    out: &mut String,
) {
    emit_svg(
        sub,
        x + SCRIPT_GAP_PT,
        baseline_y + fs * AXIS_DEPTH_RATIO,
        fs * SCRIPT_SCALE,
        paint,
        out,
    );
}

fn emit_frac(
    node: &MathNode,
    num: &MathNode,
    den: &MathNode,
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let whole = measure_node(node, cur.fs);
    let script_fs = cur.fs * FRAC_CONTENT_SCALE;
    let nb = measure_node(num, script_fs);
    let db = measure_node(den, script_fs);
    let bar_y = cur.baseline_y - cur.fs * FRAC_BAR_RISE_RATIO;
    out.push_str(&stroke_line(
        cur.x + FRAC_BAR_INSET_PT,
        bar_y,
        cur.x + whole.width - FRAC_BAR_INSET_PT,
        bar_y,
        cur.paint.color,
        1.0,
    ));
    let nx = cur.x + (whole.width - nb.width) * 0.5;
    let dx = cur.x + (whole.width - db.width) * 0.5;
    emit_svg(
        num,
        nx,
        bar_y - nb.descent - FRAC_NUM_GAP_PT,
        script_fs,
        cur.paint,
        out,
    );
    emit_svg(
        den,
        dx,
        bar_y + db.ascent + FRAC_DEN_GAP_PT,
        script_fs,
        cur.paint,
        out,
    );
}

fn emit_sqrt(rad: &MathNode, x: f32, baseline_y: f32, fs: f32, paint: Paint<'_>, out: &mut String) {
    let rb = measure_node(rad, fs);
    let top_y = baseline_y - rb.ascent - SQRT_BAR_GAP_PT;
    let bot_y = baseline_y + rb.descent * 0.5;
    let rx = x + fs * SQRT_RADICAND_X_RATIO;
    let tick_y = baseline_y - fs * 0.2;
    out.push_str(&format!(
        "  <polyline points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{SQRT_STROKE_PT}\"/>\n",
        x + SQRT_TICK_START_PT,
        tick_y,
        x + fs * 0.22,
        tick_y,
        x + fs * 0.38,
        bot_y,
        rx,
        top_y,
        rx + rb.width + SQRT_BAR_OVERHANG_PT,
        top_y,
        paint.color,
    ));
    emit_svg(rad, rx + SQRT_RADICAND_PAD_PT, baseline_y, fs, paint, out);
}

fn emit_nary(
    op: &str,
    sub: &Option<Box<MathNode>>,
    sup: &Option<Box<MathNode>>,
    body: &Option<Box<MathNode>>,
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let limit_fs = cur.fs * NARY_LIMIT_SCALE;
    let core_w = nary_core_width(sub, sup, cur.fs);
    let cx = cur.x + core_w * 0.5;
    out.push_str(&format!(
        "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{FONT_FAMILY}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
        cur.baseline_y + cur.fs * NARY_GLYPH_DROP_RATIO,
        cur.fs * NARY_GLYPH_SCALE,
        cur.paint.color,
        xml_escape(op)
    ));
    if let Some(upper) = sup {
        let ub = measure_node(upper, limit_fs);
        let ux = cx - ub.width * 0.5;
        emit_svg(
            upper,
            ux,
            cur.baseline_y - cur.fs * NARY_SUP_LIFT_RATIO,
            limit_fs,
            cur.paint,
            out,
        );
    }
    if let Some(lower) = sub {
        let lb = measure_node(lower, limit_fs);
        let lx = cx - lb.width * 0.5;
        emit_svg(
            lower,
            lx,
            cur.baseline_y + cur.fs * NARY_SUB_DROP_RATIO,
            limit_fs,
            cur.paint,
            out,
        );
    }
    if let Some(body) = body {
        let bx = cur.x + core_w + cur.fs * NARY_BODY_GAP_RATIO;
        emit_svg(body, bx, cur.baseline_y, cur.fs, cur.paint, out);
    }
}

/// Which side of the expression a group brace sits on.
#[derive(Clone, Copy)]
enum BraceSide {
    Above,
    Below,
}

impl BraceSide {
    /// `+1` grows away from the expression downwards, `-1` upwards.
    fn direction(self) -> f32 {
        match self {
            Self::Below => 1.0,
            Self::Above => -1.0,
        }
    }
}

fn emit_group(
    node: &MathNode,
    pos_bottom: bool,
    expr: &MathNode,
    label: Option<&MathNode>,
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let whole = measure_node(node, cur.fs);
    let eb = measure_node(expr, cur.fs);
    let ex = cur.x + (whole.width - eb.width) * 0.5;
    emit_svg(expr, ex, cur.baseline_y, cur.fs, cur.paint, out);

    let brace_x1 = cur.x + GROUP_PAD_PT;
    let brace_x2 = cur.x + whole.width - GROUP_PAD_PT;
    let brace_mx = (brace_x1 + brace_x2) * 0.5;
    let side = if pos_bottom {
        BraceSide::Below
    } else {
        BraceSide::Above
    };
    let dir = side.direction();
    let by = match side {
        BraceSide::Below => cur.baseline_y + eb.descent + GROUP_GAP_PT,
        BraceSide::Above => cur.baseline_y - eb.ascent - GROUP_GAP_PT,
    };
    let tip_y = by + dir * cur.fs * GROUP_BRACE_HEIGHT_RATIO;
    let corner = GROUP_BRACE_CORNER_PT;
    out.push_str(&format!(
        "  <path d=\"M {brace_x1:.2} {by:.2} Q {brace_x1:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_mx:.2} {tip_y:.2} {brace_mx:.2} {:.2} Q {brace_mx:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_x2:.2} {tip_y:.2} {brace_x2:.2} {by:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{GROUP_STROKE_PT}\"/>\n",
        brace_x1 + corner,
        brace_mx - corner,
        tip_y + dir * GROUP_BRACE_TIP_PT,
        brace_mx + corner,
        brace_x2 - corner,
        cur.paint.color,
    ));

    if let Some(lbl) = label {
        let label_fs = cur.fs * GROUP_LABEL_SCALE;
        let lb = measure_node(lbl, label_fs);
        let label_y = match side {
            BraceSide::Below => tip_y + lb.ascent + GROUP_LABEL_GAP_PT,
            BraceSide::Above => tip_y - lb.descent - GROUP_LABEL_GAP_PT,
        };
        emit_svg(
            lbl,
            brace_mx - lb.width * 0.5,
            label_y,
            label_fs,
            cur.paint,
            out,
        );
    }
}

fn emit_delim(left: &str, right: &str, inner: &MathNode, cur: DrawCursor<'_>, out: &mut String) {
    let inner_box = measure_node(inner, cur.fs);
    let glyph_fs = cur.fs * DELIM_GLYPH_SCALE;
    let mut cx = cur.x;
    if !left.is_empty() {
        out.push_str(&text_el(
            cx,
            cur.baseline_y,
            glyph_fs,
            "",
            cur.paint.color,
            left,
        ));
        cx += cur.fs * DELIM_ADVANCE_RATIO;
    }
    emit_svg(inner, cx, cur.baseline_y, cur.fs, cur.paint, out);
    cx += inner_box.width;
    if !right.is_empty() {
        out.push_str(&text_el(
            cx,
            cur.baseline_y,
            glyph_fs,
            "",
            cur.paint.color,
            right,
        ));
    }
}

fn emit_cases(
    rows: &[(MathNode, Option<MathNode>)],
    x: f32,
    baseline_y: f32,
    fs: f32,
    paint: Paint<'_>,
    out: &mut String,
) {
    let mut col1_w = 0.0f32;
    let mut row_boxes = Vec::with_capacity(rows.len());
    let mut total_h = 0.0f32;
    for (idx, (expr, cond)) in rows.iter().enumerate() {
        let eb = measure_node(expr, fs);
        let cb = cond
            .as_ref()
            .map(|c| measure_node(c, fs))
            .unwrap_or(MathBox::EMPTY);
        col1_w = col1_w.max(eb.width);
        let row_h = eb.height().max(cb.height());
        let gap = if idx + 1 < rows.len() {
            fs * ROW_GAP_RATIO
        } else {
            0.0
        };
        total_h += row_h + gap;
        row_boxes.push((expr, cond, eb, row_h));
    }
    let top_y = baseline_y - fs * AXIS_DEPTH_RATIO - total_h * 0.5;
    let bot_y = top_y + total_h;
    let mid_y = (top_y + bot_y) * 0.5;
    let bx = x + fs * CASES_BRACE_X_RATIO;
    out.push_str(&format!(
        "  <path d=\"M {bx:.2} {top_y:.2} Q {:.2} {top_y:.2} {:.2} {:.2} L {:.2} {:.2} Q {:.2} {mid_y:.2} {:.2} {mid_y:.2} Q {:.2} {mid_y:.2} {:.2} {:.2} L {:.2} {:.2} Q {:.2} {bot_y:.2} {bx:.2} {bot_y:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{CASES_STROKE_PT}\"/>\n",
        bx - 4.0, bx - 4.0, top_y + 6.0,
        bx - 4.0, mid_y - 5.0,
        bx - 4.0, bx - 8.5,
        bx - 4.0, bx - 4.0, mid_y + 5.0,
        bx - 4.0, bot_y - 6.0,
        bx - 4.0,
        paint.color,
    ));

    let mut cur_y = top_y;
    let c1_x = x + fs * CASES_TEXT_X_RATIO;
    let c2_x = c1_x + col1_w + fs * CASES_COLUMN_GAP_RATIO;
    for (expr, cond, eb, row_h) in row_boxes {
        let row_base = cur_y + eb.ascent;
        emit_svg(expr, c1_x, row_base, fs, paint, out);
        if let Some(c) = cond {
            emit_svg(c, c2_x, row_base, fs, paint, out);
        }
        cur_y += row_h + fs * ROW_GAP_RATIO;
    }
}

fn emit_aligned(
    rows: &[Vec<MathNode>],
    x: f32,
    baseline_y: f32,
    fs: f32,
    paint: Paint<'_>,
    out: &mut String,
) {
    let mut row_metrics = Vec::with_capacity(rows.len());
    let mut total_h = 0.0f32;
    for (idx, row) in rows.iter().enumerate() {
        let row_h = aligned_row_height(row, fs);
        let ascent = row
            .iter()
            .map(|c| measure_node(c, fs).ascent)
            .fold(fs * ALIGNED_DEFAULT_ASCENT_RATIO, f32::max);
        row_metrics.push((row_h, ascent));
        let gap = if idx + 1 < rows.len() {
            fs * ROW_GAP_RATIO
        } else {
            0.0
        };
        total_h += row_h + gap;
    }
    let mut cur_y = baseline_y - fs * AXIS_DEPTH_RATIO - total_h * 0.5;
    for (row, (row_h, ascent)) in rows.iter().zip(row_metrics) {
        let mut cx = x + ALIGNED_INSET_PT;
        for cell in row {
            emit_svg(cell, cx, cur_y + ascent, fs, paint, out);
            cx += measure_node(cell, fs).width;
        }
        cur_y += row_h + fs * ROW_GAP_RATIO;
    }
}

fn emit_matrix(
    has_left: bool,
    has_right: bool,
    rows: &[Vec<MathNode>],
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let metrics = MatrixMetrics::of(rows, cur.fs);
    let top_y = cur.baseline_y - cur.fs * AXIS_DEPTH_RATIO - metrics.total_height * 0.5;
    let bot_y = top_y + metrics.total_height;
    if has_left {
        let bar_x = cur.x + MATRIX_LEFT_BAR_PT;
        out.push_str(&stroke_line(
            bar_x,
            top_y,
            bar_x,
            bot_y,
            cur.paint.color,
            MATRIX_STROKE_PT,
        ));
    }
    let mut cur_y = top_y;
    for (row, row_h) in rows.iter().zip(&metrics.row_heights) {
        let mut cx = cur.x + cur.fs * MATRIX_CELL_X_RATIO;
        for (c_idx, cell) in row.iter().enumerate() {
            let cb = measure_node(cell, cur.fs);
            let cell_x = cx + (metrics.col_widths[c_idx] - cb.width) * 0.5;
            emit_svg(cell, cell_x, cur_y + cb.ascent, cur.fs, cur.paint, out);
            cx += metrics.col_widths[c_idx] + cur.fs * COLUMN_GAP_RATIO;
        }
        cur_y += row_h + cur.fs * ROW_GAP_RATIO;
    }
    if has_right {
        let rx = cur.x
            + cur.fs * MATRIX_CELL_X_RATIO
            + metrics.inner_width(cur.fs)
            + MATRIX_RIGHT_BAR_GAP_PT;
        out.push_str(&stroke_line(
            rx,
            top_y,
            rx,
            bot_y,
            cur.paint.color,
            MATRIX_STROKE_PT,
        ));
    }
}
