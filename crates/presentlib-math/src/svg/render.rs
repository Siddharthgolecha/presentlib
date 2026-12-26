//! Vector SVG rendering of `MathNode` trees.

use presentlib_ir::text::xml_escape;

use super::measure::{MathBox, MatrixMetrics, measure_node, nary_core_width};
use super::{AXIS_DEPTH_RATIO, COLUMN_GAP_RATIO, ROW_GAP_RATIO, SCRIPT_SCALE};
use crate::{parser::MathNode, spacing};

pub(super) const FONT_FAMILY: &str = "'Cambria Math', Georgia, serif";
const NORMAL_WEIGHT: &str = "400";
const BOLD_WEIGHT: &str = "700";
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
const SQRT_TICK_Y_RISE_RATIO: f32 = 0.2;
const SQRT_TICK_END_X_RATIO: f32 = 0.22;
const SQRT_VERTEX_X_RATIO: f32 = 0.38;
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
    text_font: &'a str,
    bold: bool,
    upright: bool,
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

impl DrawCursor<'_> {
    /// Same style and font size, moved to a new origin.
    fn at(self, x: f32, baseline_y: f32) -> Self {
        Self {
            x,
            baseline_y,
            ..self
        }
    }

    /// Same origin and paint, drawn at another font size.
    fn with_fs(self, fs: f32) -> Self {
        Self { fs, ..self }
    }

    fn bold(self) -> Self {
        Self {
            paint: Paint {
                bold: true,
                ..self.paint
            },
            ..self
        }
    }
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
    pub text_font: &'a str,
}

/// Render a `MathNode` centered inside `(x, y, width, height)` into SVG elements.
pub fn render_svg_box(params: &MathBoxParams<'_>, align: presentlib_ir::HAlign, out: &mut String) {
    use presentlib_ir::HAlign;
    let b = measure_node(params.node, params.fs, params.text_font);
    let extra = (params.width - b.width).max(0.0);
    let start_x = params.x
        + match align {
            HAlign::Center => extra * 0.5,
            HAlign::Right => extra,
            _ => 0.0,
        };
    let baseline_y = params.y + ((params.height - b.height()) * 0.5).max(0.0) + b.ascent;
    let paint = Paint {
        color: params.color_css,
        text_font: params.text_font,
        bold: false,
        upright: false,
    };
    let cur = DrawCursor {
        x: start_x,
        baseline_y,
        fs: params.fs,
        paint,
    };
    emit_svg(params.node, cur, out);
}

pub(crate) fn render_inline(
    node: &MathNode,
    (x, baseline_y): (f32, f32),
    advance: f32,
    fs: f32,
    color: &str,
    text_font: &str,
    out: &mut String,
) -> f32 {
    use std::fmt::Write;
    let width = measure_node(node, fs, text_font).width;
    if width <= 0.0 || advance <= 0.0 {
        return 0.0;
    }
    let scale = (advance / width).min(1.0);
    let _ = writeln!(
        out,
        "<g transform=\"translate({x:.2} {baseline_y:.2}) scale({scale:.4} 1)\">"
    );
    emit_svg(
        node,
        DrawCursor {
            x: 0.0,
            baseline_y: 0.0,
            fs,
            paint: Paint {
                color,
                text_font,
                bold: false,
                upright: false,
            },
        },
        out,
    );
    out.push_str("</g>\n");
    width * scale
}

/// `<text>` element; `extra_attrs` is inserted between `font-size` and `fill`.
fn text_el(
    (x, baseline_y): (f32, f32),
    fs: f32,
    (family, attrs): (&str, &str),
    (color, text): (&str, &str),
) -> String {
    format!(
        "  <text x=\"{x:.2}\" y=\"{baseline_y:.2}\" font-family=\"{}\" font-size=\"{fs:.2}\"{attrs} fill=\"{}\">{}</text>\n",
        xml_escape(family),
        xml_escape(color),
        xml_escape(text)
    )
}

fn stroke_line((x1, y1): (f32, f32), (x2, y2): (f32, f32), color: &str, width: f32) -> String {
    format!(
        "  <line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{}\" stroke-width=\"{width}\"/>\n",
        xml_escape(color)
    )
}

fn emit_svg(node: &MathNode, cur: DrawCursor<'_>, out: &mut String) {
    match node {
        MathNode::Row(items) => emit_row(items, cur, out),
        MathNode::Ident(s) if cur.paint.upright => emit_plain_text(s, cur, out),
        MathNode::Ident(s) => emit_ident(s, cur, out),
        MathNode::Phantom(_) => {}
        MathNode::Space(_) => {}
        MathNode::Text(s) => emit_run(s, cur.paint.text_font, cur, out),
        MathNode::Number(s) | MathNode::OperatorName(s) | MathNode::Operator(s) => {
            emit_plain_text(s, cur, out);
        }
        MathNode::Upright(inner) => emit_svg(
            inner,
            DrawCursor {
                paint: Paint {
                    upright: true,
                    ..cur.paint
                },
                ..cur
            },
            out,
        ),
        MathNode::Bold(inner) => emit_svg(inner, cur.bold(), out),
        MathNode::Frac(num, den) => emit_frac(node, (num, den), cur, out),
        MathNode::Sqrt(rad) => emit_sqrt(rad, cur, out),
        MathNode::Sup(base, sup) => emit_scripted(base, (None, Some(&**sup)), cur, out),
        MathNode::Sub(base, sub) => emit_scripted(base, (Some(&**sub), None), cur, out),
        MathNode::SubSup { base, sub, sup } => {
            emit_scripted(base, (Some(&**sub), Some(&**sup)), cur, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_nary(NaryNodes { op, sub, sup, body }, cur, out);
        }
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => emit_group(
            GroupNode {
                node,
                pos_bottom: *pos_bottom,
                expr,
                label: label.as_deref(),
            },
            cur,
            out,
        ),
        MathNode::Delim { left, right, inner } => emit_delim((left, right), inner, cur, out),
        MathNode::Cases(rows) => emit_cases(rows, cur, out),
        MathNode::Aligned(rows) => emit_aligned(rows, cur, out),
        MathNode::Matrix { left, right, rows } => {
            emit_matrix((!left.is_empty(), !right.is_empty()), rows, cur, out);
        }
    }
}

fn emit_row(items: &[MathNode], cur: DrawCursor<'_>, out: &mut String) {
    let mut cx = cur.x;
    for (item, gap, _) in spacing::row(items) {
        cx += gap.map_or(0.0, |gap| cur.fs * gap.width());
        emit_svg(item, cur.at(cx, cur.baseline_y), out);
        cx += measure_node(item, cur.fs, cur.paint.text_font).width;
    }
}

fn emit_ident(text: &str, cur: DrawCursor<'_>, out: &mut String) {
    let attrs = format!(
        " font-weight=\"{}\" font-style=\"italic\"",
        cur.paint.weight()
    );
    out.push_str(&text_el(
        (cur.x, cur.baseline_y),
        cur.fs,
        (FONT_FAMILY, &attrs),
        (cur.paint.color, text),
    ));
}

fn emit_plain_text(text: &str, cur: DrawCursor<'_>, out: &mut String) {
    emit_run(text, FONT_FAMILY, cur, out);
}

fn emit_run(text: &str, family: &str, cur: DrawCursor<'_>, out: &mut String) {
    let attrs = format!(" font-weight=\"{}\"", cur.paint.weight());
    out.push_str(&text_el(
        (cur.x, cur.baseline_y),
        cur.fs,
        (family, &attrs),
        (cur.paint.color, text),
    ));
}

/// Base followed by its optional superscript, then its optional subscript.
fn emit_scripted(
    base: &MathNode,
    (sub, sup): (Option<&MathNode>, Option<&MathNode>),
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let base_width = measure_node(base, cur.fs, cur.paint.text_font).width;
    emit_svg(base, cur, out);
    let script_cur = cur.at(cur.x + base_width, cur.baseline_y);
    if let Some(sup) = sup {
        emit_superscript(sup, script_cur, out);
    }
    if let Some(sub) = sub {
        emit_subscript(sub, script_cur, out);
    }
}

fn emit_superscript(sup: &MathNode, cur: DrawCursor<'_>, out: &mut String) {
    let script_cur = cur
        .at(
            cur.x + SCRIPT_GAP_PT,
            cur.baseline_y - cur.fs * SUPERSCRIPT_LIFT_RATIO,
        )
        .with_fs(cur.fs * SCRIPT_SCALE);
    emit_svg(sup, script_cur, out);
}

fn emit_subscript(sub: &MathNode, cur: DrawCursor<'_>, out: &mut String) {
    let script_cur = cur
        .at(
            cur.x + SCRIPT_GAP_PT,
            cur.baseline_y + cur.fs * AXIS_DEPTH_RATIO,
        )
        .with_fs(cur.fs * SCRIPT_SCALE);
    emit_svg(sub, script_cur, out);
}

fn emit_frac(
    node: &MathNode,
    (num, den): (&MathNode, &MathNode),
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let whole = measure_node(node, cur.fs, cur.paint.text_font);
    let script_fs = cur.fs * FRAC_CONTENT_SCALE;
    let nb = measure_node(num, script_fs, cur.paint.text_font);
    let db = measure_node(den, script_fs, cur.paint.text_font);
    let bar_y = cur.baseline_y - cur.fs * FRAC_BAR_RISE_RATIO;
    out.push_str(&stroke_line(
        (cur.x + FRAC_BAR_INSET_PT, bar_y),
        (cur.x + whole.width - FRAC_BAR_INSET_PT, bar_y),
        cur.paint.color,
        1.0,
    ));
    let nx = cur.x + (whole.width - nb.width) * 0.5;
    let dx = cur.x + (whole.width - db.width) * 0.5;
    let script_cur = cur.with_fs(script_fs);
    emit_svg(
        num,
        script_cur.at(nx, bar_y - nb.descent - FRAC_NUM_GAP_PT),
        out,
    );
    emit_svg(
        den,
        script_cur.at(dx, bar_y + db.ascent + FRAC_DEN_GAP_PT),
        out,
    );
}

fn emit_sqrt(rad: &MathNode, cur: DrawCursor<'_>, out: &mut String) {
    let DrawCursor {
        x,
        baseline_y,
        fs,
        paint,
    } = cur;
    let rb = measure_node(rad, fs, cur.paint.text_font);
    let top_y = baseline_y - rb.ascent - SQRT_BAR_GAP_PT;
    let bot_y = baseline_y + rb.descent * 0.5;
    let rx = x + fs * SQRT_RADICAND_X_RATIO;
    let tick_y = baseline_y - fs * SQRT_TICK_Y_RISE_RATIO;
    out.push_str(&format!(
        "  <polyline points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{SQRT_STROKE_PT}\"/>\n",
        x + SQRT_TICK_START_PT,
        tick_y,
        x + fs * SQRT_TICK_END_X_RATIO,
        tick_y,
        x + fs * SQRT_VERTEX_X_RATIO,
        bot_y,
        rx,
        top_y,
        rx + rb.width + SQRT_BAR_OVERHANG_PT,
        top_y,
        xml_escape(paint.color),
    ));
    emit_svg(rad, cur.at(rx + SQRT_RADICAND_PAD_PT, baseline_y), out);
}

struct NaryNodes<'a> {
    op: &'a str,
    sub: &'a Option<Box<MathNode>>,
    sup: &'a Option<Box<MathNode>>,
    body: &'a Option<Box<MathNode>>,
}

fn emit_nary(nary: NaryNodes<'_>, cur: DrawCursor<'_>, out: &mut String) {
    let NaryNodes { op, sub, sup, body } = nary;
    let limit_fs = cur.fs * NARY_LIMIT_SCALE;
    let core_w = nary_core_width(sub, sup, cur.fs, cur.paint.text_font);
    let cx = cur.x + core_w * 0.5;
    out.push_str(&format!(
        "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{FONT_FAMILY}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
        cur.baseline_y + cur.fs * NARY_GLYPH_DROP_RATIO,
        cur.fs * NARY_GLYPH_SCALE,
        xml_escape(cur.paint.color),
        xml_escape(op)
    ));
    if let Some(upper) = sup {
        let ub = measure_node(upper, limit_fs, cur.paint.text_font);
        let ux = cx - ub.width * 0.5;
        let upper_cur = cur
            .at(ux, cur.baseline_y - cur.fs * NARY_SUP_LIFT_RATIO)
            .with_fs(limit_fs);
        emit_svg(upper, upper_cur, out);
    }
    if let Some(lower) = sub {
        let lb = measure_node(lower, limit_fs, cur.paint.text_font);
        let lx = cx - lb.width * 0.5;
        let lower_cur = cur
            .at(lx, cur.baseline_y + cur.fs * NARY_SUB_DROP_RATIO)
            .with_fs(limit_fs);
        emit_svg(lower, lower_cur, out);
    }
    if let Some(body) = body {
        let bx = cur.x + core_w + cur.fs * NARY_BODY_GAP_RATIO;
        emit_svg(body, cur.at(bx, cur.baseline_y), out);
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

struct GroupNode<'a> {
    node: &'a MathNode,
    pos_bottom: bool,
    expr: &'a MathNode,
    label: Option<&'a MathNode>,
}

fn emit_group(grp: GroupNode<'_>, cur: DrawCursor<'_>, out: &mut String) {
    let GroupNode {
        node,
        pos_bottom,
        expr,
        label,
    } = grp;
    let whole = measure_node(node, cur.fs, cur.paint.text_font);
    let eb = measure_node(expr, cur.fs, cur.paint.text_font);
    let ex = cur.x + (whole.width - eb.width) * 0.5;
    emit_svg(expr, cur.at(ex, cur.baseline_y), out);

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
        xml_escape(cur.paint.color),
    ));

    if let Some(lbl) = label {
        let label_fs = cur.fs * GROUP_LABEL_SCALE;
        let lb = measure_node(lbl, label_fs, cur.paint.text_font);
        let label_y = match side {
            BraceSide::Below => tip_y + lb.ascent + GROUP_LABEL_GAP_PT,
            BraceSide::Above => tip_y - lb.descent - GROUP_LABEL_GAP_PT,
        };
        let label_cur = cur.at(brace_mx - lb.width * 0.5, label_y).with_fs(label_fs);
        emit_svg(lbl, label_cur, out);
    }
}

fn emit_delim(
    (left, right): (&str, &str),
    inner: &MathNode,
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let inner_box = measure_node(inner, cur.fs, cur.paint.text_font);
    let glyph_fs = cur.fs * DELIM_GLYPH_SCALE;
    let mut cx = cur.x;
    if !left.is_empty() {
        out.push_str(&text_el(
            (cx, cur.baseline_y),
            glyph_fs,
            (FONT_FAMILY, ""),
            (cur.paint.color, left),
        ));
        cx += cur.fs * DELIM_ADVANCE_RATIO;
    }
    emit_svg(inner, cur.at(cx, cur.baseline_y), out);
    cx += inner_box.width;
    if !right.is_empty() {
        out.push_str(&text_el(
            (cx, cur.baseline_y),
            glyph_fs,
            (FONT_FAMILY, ""),
            (cur.paint.color, right),
        ));
    }
}

fn emit_cases(rows: &[(MathNode, Option<MathNode>)], cur: DrawCursor<'_>, out: &mut String) {
    let DrawCursor {
        x,
        baseline_y,
        fs,
        paint,
    } = cur;
    let mut col1_w = 0.0f32;
    let mut row_boxes = Vec::with_capacity(rows.len());
    let mut total_h = 0.0f32;
    for (idx, (expr, cond)) in rows.iter().enumerate() {
        let eb = measure_node(expr, fs, cur.paint.text_font);
        let cb = cond
            .as_ref()
            .map(|c| measure_node(c, fs, cur.paint.text_font))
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
        xml_escape(paint.color),
    ));

    let mut cur_y = top_y;
    let c1_x = x + fs * CASES_TEXT_X_RATIO;
    let c2_x = c1_x + col1_w + fs * CASES_COLUMN_GAP_RATIO;
    for (expr, cond, eb, row_h) in row_boxes {
        let row_base = cur_y + eb.ascent;
        emit_svg(expr, cur.at(c1_x, row_base), out);
        if let Some(c) = cond {
            emit_svg(c, cur.at(c2_x, row_base), out);
        }
        cur_y += row_h + fs * ROW_GAP_RATIO;
    }
}

fn emit_aligned(rows: &[Vec<MathNode>], cur: DrawCursor<'_>, out: &mut String) {
    let DrawCursor {
        x, baseline_y, fs, ..
    } = cur;
    let mut row_metrics = Vec::with_capacity(rows.len());
    let mut total_h = 0.0f32;
    for (idx, row) in rows.iter().enumerate() {
        let mut row_h = fs;
        let mut ascent = fs * ALIGNED_DEFAULT_ASCENT_RATIO;
        let mut cell_widths = Vec::with_capacity(row.len());
        for c in row {
            let b = measure_node(c, fs, cur.paint.text_font);
            row_h = row_h.max(b.height());
            ascent = ascent.max(b.ascent);
            cell_widths.push(b.width);
        }
        row_metrics.push((row_h, ascent, cell_widths));
        let gap = if idx + 1 < rows.len() {
            fs * ROW_GAP_RATIO
        } else {
            0.0
        };
        total_h += row_h + gap;
    }
    let mut cur_y = baseline_y - fs * AXIS_DEPTH_RATIO - total_h * 0.5;
    for (row, (row_h, ascent, cell_widths)) in rows.iter().zip(row_metrics) {
        let mut cx = x + ALIGNED_INSET_PT;
        for (cell, cell_w) in row.iter().zip(cell_widths) {
            emit_svg(cell, cur.at(cx, cur_y + ascent), out);
            cx += cell_w;
        }
        cur_y += row_h + fs * ROW_GAP_RATIO;
    }
}

fn emit_matrix(
    (has_left, has_right): (bool, bool),
    rows: &[Vec<MathNode>],
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let metrics = MatrixMetrics::of(rows, cur.fs, cur.paint.text_font);
    let top_y = cur.baseline_y - cur.fs * AXIS_DEPTH_RATIO - metrics.total_height * 0.5;
    let bot_y = top_y + metrics.total_height;
    if has_left {
        let bar_x = cur.x + MATRIX_LEFT_BAR_PT;
        out.push_str(&stroke_line(
            (bar_x, top_y),
            (bar_x, bot_y),
            cur.paint.color,
            MATRIX_STROKE_PT,
        ));
    }
    let mut cur_y = top_y;
    for ((row, row_h), row_boxes) in rows
        .iter()
        .zip(&metrics.row_heights)
        .zip(&metrics.cell_boxes)
    {
        let mut cx = cur.x + cur.fs * MATRIX_CELL_X_RATIO;
        for (c_idx, (cell, cb)) in row.iter().zip(row_boxes).enumerate() {
            let cell_x = cx + (metrics.col_widths[c_idx] - cb.width) * 0.5;
            emit_svg(cell, cur.at(cell_x, cur_y + cb.ascent), out);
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
            (rx, top_y),
            (rx, bot_y),
            cur.paint.color,
            MATRIX_STROKE_PT,
        ));
    }
}
