//! Inline (single-line) renderings of `MathNode`: plain Unicode and SVG `<tspan>` markup.

use crate::parser::{MathNode, is_spaced_operator};
use presentlib_ir::text::xml_escape;

/// Font-size ratio applied to sub/superscript `<tspan>`s.
const SCRIPT_TSPAN_SCALE: f32 = 0.72;

/// Convert a `MathNode` into a readable Unicode inline string (for measurement / plain text).
pub fn to_unicode_inline(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => items.iter().map(to_unicode_inline).collect(),
        MathNode::Ident(s) | MathNode::Number(s) | MathNode::Text(s) => s.clone(),
        MathNode::Operator(s) => {
            if is_spaced_operator(s) {
                format!(" {s} ")
            } else {
                s.clone()
            }
        }
        MathNode::Bold(inner) => to_unicode_inline(inner),
        MathNode::Frac(n, d) => format!("({})/({})", to_unicode_inline(n), to_unicode_inline(d)),
        MathNode::Sqrt(r) => format!("√({})", to_unicode_inline(r)),
        MathNode::Sup(b, s) => format!("{}^{}", to_unicode_inline(b), to_unicode_inline(s)),
        MathNode::Sub(b, s) => format!("{}_{}", to_unicode_inline(b), to_unicode_inline(s)),
        MathNode::SubSup { base, sub, sup } => format!(
            "{}_{}^{}",
            to_unicode_inline(base),
            to_unicode_inline(sub),
            to_unicode_inline(sup)
        ),
        MathNode::Nary { op, sub, sup, body } => nary_to_unicode(op, sub, sup, body),
        MathNode::GroupChr { expr, label, .. } => group_to_unicode(expr, label.as_deref()),
        MathNode::Delim { left, right, inner } => {
            format!("{left}{}{right}", to_unicode_inline(inner))
        }
        MathNode::Cases(rows) => cases_to_unicode(rows),
        MathNode::Aligned(rows) => aligned_to_unicode(rows),
        MathNode::Matrix { left, right, rows } => matrix_to_unicode(left, right, rows),
    }
}

fn nary_to_unicode(
    op: &str,
    sub: &Option<Box<MathNode>>,
    sup: &Option<Box<MathNode>>,
    body: &Option<Box<MathNode>>,
) -> String {
    let mut out = op.to_string();
    if let Some(sb) = sub {
        out.push('_');
        out.push_str(&to_unicode_inline(sb));
    }
    if let Some(sp) = sup {
        out.push('^');
        out.push_str(&to_unicode_inline(sp));
    }
    if let Some(bd) = body {
        out.push(' ');
        out.push_str(&to_unicode_inline(bd));
    }
    out
}

fn group_to_unicode(expr: &MathNode, label: Option<&MathNode>) -> String {
    match label {
        Some(l) => format!("{} [{}]", to_unicode_inline(expr), to_unicode_inline(l)),
        None => to_unicode_inline(expr),
    }
}

fn cases_to_unicode(rows: &[(MathNode, Option<MathNode>)]) -> String {
    rows.iter()
        .map(|(e, c)| match c {
            Some(cond) => format!("{} ({})", to_unicode_inline(e), to_unicode_inline(cond)),
            None => to_unicode_inline(e),
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn aligned_to_unicode(rows: &[Vec<MathNode>]) -> String {
    rows.iter()
        .map(|r| r.iter().map(to_unicode_inline).collect::<String>())
        .collect::<Vec<_>>()
        .join("; ")
}

fn matrix_to_unicode(left: &str, right: &str, rows: &[Vec<MathNode>]) -> String {
    let body = rows
        .iter()
        .map(|r| {
            r.iter()
                .map(to_unicode_inline)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!("{left}{body}{right}")
}

/// Convert a `MathNode` into SVG `<tspan>` markup with real superscript/subscript shifts.
pub fn to_inline_svg_tspans(node: &MathNode, fs: f32) -> String {
    let mut out = String::new();
    emit_inline_tspans(node, fs, 0, &mut out);
    out
}

/// Style settings for shifted tspan text emission.
#[derive(Clone, Copy)]
struct ShiftedTextStyle {
    fs: f32,
    shift: i8,
    italic: bool,
}

/// Append `text` (escaped), wrapped in a baseline-shifted `<tspan>` when `shift != 0`.
fn push_shifted_text(out: &mut String, text: &str, style: ShiftedTextStyle) {
    let escaped = xml_escape(text);
    match (style.shift, style.italic) {
        (0, false) => out.push_str(&escaped),
        (0, true) => out.push_str(&format!("<tspan font-style=\"italic\">{escaped}</tspan>")),
        _ => {
            let baseline = if style.shift > 0 { "super" } else { "sub" };
            let size = style.fs * SCRIPT_TSPAN_SCALE;
            let font_style = if style.italic {
                " font-style=\"italic\""
            } else {
                ""
            };
            out.push_str(&format!(
                "<tspan{font_style} baseline-shift=\"{baseline}\" font-size=\"{size:.2}\">{escaped}</tspan>"
            ));
        }
    }
}

fn emit_inline_tspans(node: &MathNode, fs: f32, shift: i8, out: &mut String) {
    if emit_inline_atoms(node, fs, shift, out) {
        return;
    }
    match node {
        MathNode::Row(items) => {
            for item in items {
                emit_inline_tspans(item, fs, shift, out);
            }
        }
        MathNode::Bold(inner) => {
            out.push_str("<tspan font-weight=\"700\">");
            emit_inline_tspans(inner, fs, shift, out);
            out.push_str("</tspan>");
        }
        MathNode::Frac(n, d) => {
            emit_inline_tspans(n, fs, shift, out);
            out.push('/');
            emit_inline_tspans(d, fs, shift, out);
        }
        MathNode::Sqrt(r) => {
            out.push_str("√(");
            emit_inline_tspans(r, fs, shift, out);
            out.push(')');
        }
        MathNode::Sup(..) | MathNode::Sub(..) | MathNode::SubSup { .. } => {
            emit_inline_scripts(node, InlineSpanContext { fs, shift }, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_inline_nary(
                NaryLimits { op, sub, sup, body },
                InlineSpanContext { fs, shift },
                out,
            );
        }
        MathNode::GroupChr { expr, .. } => emit_inline_tspans(expr, fs, shift, out),
        MathNode::Delim { left, right, inner } => {
            emit_inline_delim((left, right), inner, InlineSpanContext { fs, shift }, out);
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            out.push_str(&xml_escape(&to_unicode_inline(node)));
        }
        _ => {}
    }
}

fn emit_inline_atoms(node: &MathNode, fs: f32, shift: i8, out: &mut String) -> bool {
    match node {
        MathNode::Ident(s) => {
            push_shifted_text(
                out,
                s,
                ShiftedTextStyle {
                    fs,
                    shift,
                    italic: true,
                },
            );
            true
        }
        MathNode::Number(s) | MathNode::Text(s) => {
            push_shifted_text(
                out,
                s,
                ShiftedTextStyle {
                    fs,
                    shift,
                    italic: false,
                },
            );
            true
        }
        MathNode::Operator(s) => {
            let text = if is_spaced_operator(s) && shift == 0 {
                format!(" {s} ")
            } else {
                s.clone()
            };
            push_shifted_text(
                out,
                &text,
                ShiftedTextStyle {
                    fs,
                    shift,
                    italic: false,
                },
            );
            true
        }
        _ => false,
    }
}

struct InlineSpanContext {
    fs: f32,
    shift: i8,
}

struct NaryLimits<'a> {
    op: &'a str,
    sub: &'a Option<Box<MathNode>>,
    sup: &'a Option<Box<MathNode>>,
    body: &'a Option<Box<MathNode>>,
}

fn emit_inline_scripts(node: &MathNode, ctx: InlineSpanContext, out: &mut String) {
    match node {
        MathNode::Sup(b, s) => {
            emit_inline_tspans(b, ctx.fs, ctx.shift, out);
            emit_inline_tspans(s, ctx.fs, 1, out);
        }
        MathNode::Sub(b, s) => {
            emit_inline_tspans(b, ctx.fs, ctx.shift, out);
            emit_inline_tspans(s, ctx.fs, -1, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_inline_tspans(base, ctx.fs, ctx.shift, out);
            emit_inline_tspans(sub, ctx.fs, -1, out);
            emit_inline_tspans(sup, ctx.fs, 1, out);
        }
        _ => {}
    }
}

fn emit_inline_nary(limits: NaryLimits<'_>, ctx: InlineSpanContext, out: &mut String) {
    out.push_str(&xml_escape(limits.op));
    if let Some(sb) = limits.sub {
        emit_inline_tspans(sb, ctx.fs, -1, out);
    }
    if let Some(sp) = limits.sup {
        emit_inline_tspans(sp, ctx.fs, 1, out);
    }
    if let Some(bd) = limits.body {
        out.push(' ');
        emit_inline_tspans(bd, ctx.fs, ctx.shift, out);
    }
}

fn emit_inline_delim(
    (left, right): (&str, &str),
    inner: &MathNode,
    ctx: InlineSpanContext,
    out: &mut String,
) {
    out.push_str(&xml_escape(left));
    emit_inline_tspans(inner, ctx.fs, ctx.shift, out);
    out.push_str(&xml_escape(right));
}
