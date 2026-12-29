//! Vector SVG rendering of `MathNode` trees.

use presentlib_ir::text::xml_escape;

use super::measure::{
    CASES_COLUMN_GAP_RATIO, CASES_TEXT_X_RATIO, CasesMetrics, GridKind, GridMetrics, measure_node,
    nary_core_width,
};
use super::{AXIS_DEPTH_RATIO, SCRIPT_SCALE};
use crate::{parser::MathNode, spacing};

pub(crate) const FONT_FAMILY: &str = "'Cambria Math', 'Liberation Serif', serif";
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
const CASES_STROKE_PT: f32 = 1.2;
const ALIGNED_INSET_PT: f32 = 2.0;
const MATRIX_CELL_X_RATIO: f32 = 0.5;
const MATRIX_LEFT_BAR_PT: f32 = 3.0;
const MATRIX_RIGHT_BAR_GAP_PT: f32 = 4.0;
const MATRIX_STROKE_PT: f32 = 1.2;

/// Style inherited down the tree while rendering.
#[derive(Clone, Copy)]
struct Paint<'a> {
    color: &'a str,
    text_font: &'a str,
    math_font: &'a str,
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
    pub math_font: &'a str,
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
        math_font: params.math_font,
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
    (text_font, math_font): (&str, &str),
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
                math_font,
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
        MathNode::Phantom(_) | MathNode::Space(_) => {}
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
            chr,
            pos_bottom,
            expr,
            label,
        } => emit_group(
            GroupNode {
                node,
                chr: *chr,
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
        (cur.paint.math_font, &attrs),
        (cur.paint.color, text),
    ));
}

fn emit_plain_text(text: &str, cur: DrawCursor<'_>, out: &mut String) {
    emit_run(text, cur.paint.math_font, cur, out);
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
        "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{:.2}\" fill=\"{}\">{}</text>\n",
        cur.baseline_y + cur.fs * NARY_GLYPH_DROP_RATIO,
        xml_escape(cur.paint.math_font),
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
    chr: char,
    pos_bottom: bool,
    expr: &'a MathNode,
    label: Option<&'a MathNode>,
}

fn emit_group(grp: GroupNode<'_>, cur: DrawCursor<'_>, out: &mut String) {
    let GroupNode {
        node,
        chr,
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
    if chr == '¯' {
        out.push_str(&format!("  <path d=\"M {ex:.2} {by:.2} h {:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{GROUP_STROKE_PT}\"/>\n", eb.width, xml_escape(cur.paint.color)));
        return;
    }
    let corner = GROUP_BRACE_CORNER_PT;
    if chr != '\0' {
        out.push_str(&format!(
        "  <path d=\"M {brace_x1:.2} {by:.2} Q {brace_x1:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_mx:.2} {tip_y:.2} {brace_mx:.2} {:.2} Q {brace_mx:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_x2:.2} {tip_y:.2} {brace_x2:.2} {by:.2}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{GROUP_STROKE_PT}\"/>\n",
        brace_x1 + corner,
        brace_mx - corner,
        tip_y + dir * GROUP_BRACE_TIP_PT,
        brace_mx + corner,
        brace_x2 - corner,
        xml_escape(cur.paint.color),
    ));
    }

    if let Some(lbl) = label {
        let label_fs = cur.fs * GROUP_LABEL_SCALE;
        let lb = measure_node(lbl, label_fs, cur.paint.text_font);
        let edge = if chr == '\0' { by } else { tip_y };
        let label_y = match side {
            BraceSide::Below => edge + lb.ascent + GROUP_LABEL_GAP_PT,
            BraceSide::Above => edge - lb.descent - GROUP_LABEL_GAP_PT,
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
            (cur.paint.math_font, ""),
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
            (cur.paint.math_font, ""),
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
    let metrics = CasesMetrics::of(rows, fs, paint.text_font);
    let top_y = baseline_y - fs * AXIS_DEPTH_RATIO - metrics.total_height * 0.5;
    let bot_y = top_y + metrics.total_height;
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
    let expression_x = x + fs * CASES_TEXT_X_RATIO;
    let condition_x = expression_x + metrics.expression_width + fs * CASES_COLUMN_GAP_RATIO;
    for ((expression, condition), row) in rows.iter().zip(metrics.rows) {
        let row_baseline = cur_y + row.expression_ascent;
        emit_svg(expression, cur.at(expression_x, row_baseline), out);
        if let Some(condition) = condition {
            emit_svg(condition, cur.at(condition_x, row_baseline), out);
        }
        cur_y += row.advance;
    }
}

fn emit_aligned(rows: &[Vec<MathNode>], cur: DrawCursor<'_>, out: &mut String) {
    let metrics = GridMetrics::of(rows, cur.fs, cur.paint.text_font, GridKind::Aligned);
    emit_grid(rows, &metrics, ALIGNED_INSET_PT, cur, out);
}

fn emit_grid(
    rows: &[Vec<MathNode>],
    metrics: &GridMetrics,
    inset: f32,
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let top = cur.baseline_y - cur.fs * AXIS_DEPTH_RATIO - metrics.total_height * 0.5;
    for (row, placement) in rows.iter().zip(&metrics.rows) {
        for (cell, x) in row.iter().zip(&placement.offsets) {
            emit_svg(
                cell,
                cur.at(cur.x + inset + x, top + placement.baseline),
                out,
            );
        }
    }
}

fn emit_matrix(
    (has_left, has_right): (bool, bool),
    rows: &[Vec<MathNode>],
    cur: DrawCursor<'_>,
    out: &mut String,
) {
    let metrics = GridMetrics::of(rows, cur.fs, cur.paint.text_font, GridKind::Matrix);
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
    emit_grid(rows, &metrics, cur.fs * MATRIX_CELL_X_RATIO, cur, out);
    if has_right {
        let rx = cur.x + cur.fs * MATRIX_CELL_X_RATIO + metrics.width + MATRIX_RIGHT_BAR_GAP_PT;
        out.push_str(&stroke_line(
            (rx, top_y),
            (rx, bot_y),
            cur.paint.color,
            MATRIX_STROKE_PT,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_latex;

    const SIZE: f32 = 26.0;

    fn preview(latex: &str) -> String {
        let mut svg = String::new();
        render_svg_box(
            &MathBoxParams {
                node: &parse_latex(latex),
                x: 0.0,
                y: 0.0,
                width: 390.0,
                height: 240.0,
                fs: SIZE,
                color_css: "#000000",
                text_font: "Arial",
                math_font: FONT_FAMILY,
            },
            presentlib_ir::HAlign::Left,
            &mut svg,
        );
        svg
    }

    fn positions(svg: &str, glyph: &str) -> Vec<f32> {
        let suffix = format!(">{glyph}</text>");
        svg.lines()
            .filter(|line| line.ends_with(&suffix))
            .map(|line| line.split('"').nth(1).unwrap().parse().unwrap())
            .collect()
    }

    #[test]
    fn aligned_width_combines_widest_opposite_cells_and_aligns_continuations() {
        let latex = r"\begin{aligned}A_0&=x+y+z\\A_{k+1}&=y\\&\quad+q\end{aligned}";
        let width = |s| measure_node(&parse_latex(s), SIZE, "Arial").width;
        let combined = width(r"\begin{aligned}A_{k+1}&=x+y+z\end{aligned}");
        assert!((width(latex) - combined).abs() < 0.01);
        assert!(combined > width(r"\begin{aligned}A_0&=x+y+z\end{aligned}"));
        assert!(combined > width(r"\begin{aligned}A_{k+1}&=y\end{aligned}"));

        let svg = preview(latex);
        let equals = positions(&svg, "=");
        assert_eq!(equals.len(), 2, "{svg}");
        assert_eq!(equals[0], equals[1]);
        let plus = positions(&svg, "+");
        assert!((plus.last().unwrap() - equals[0] - SIZE).abs() < 0.01);
    }

    #[test]
    fn ragged_rows_align_at_the_end_and_each_pair_has_its_own_axis() {
        let svg = preview(r"\begin{aligned}a&=1&b&=234\\abc&=2&def&=5\\&z\\x\end{aligned}");
        let equals = positions(&svg, "=");
        assert_eq!(equals.len(), 4, "{svg}");
        assert_eq!(equals[0], equals[2]);
        assert_eq!(equals[1], equals[3]);
        assert!(equals[1] > equals[0]);
        assert_eq!(positions(&svg, "z"), vec![equals[0]]);
        let x_width = measure_node(&parse_latex("x"), SIZE, "Arial").width;
        assert!((positions(&svg, "x")[0] + x_width - equals[0]).abs() < 0.01);
    }

    #[test]
    fn matrix_and_cases_columns_start_at_common_left_edges() {
        for env in ["matrix", "cases"] {
            let svg = preview(&format!(r"\begin{{{env}}}a&b^2\\d_2&f\end{{{env}}}"));
            assert_eq!(positions(&svg, "a").len(), 1, "{svg}");
            assert_eq!(positions(&svg, "a"), positions(&svg, "d"), "{svg}");
            assert_eq!(positions(&svg, "b"), positions(&svg, "f"), "{svg}");
        }
    }
}
