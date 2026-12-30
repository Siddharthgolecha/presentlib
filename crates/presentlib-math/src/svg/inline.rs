//! Inline (single-line) renderings of `MathNode`: plain Unicode and SVG `<tspan>` markup.

use crate::{parser::MathNode, spacing};
use presentlib_ir::text::xml_escape;

/// Font-size ratio applied to sub/superscript `<tspan>`s.
const SCRIPT_TSPAN_SCALE: f32 = 0.72;

/// Convert a `MathNode` into a readable Unicode inline string (for measurement / plain text).
pub fn to_unicode_inline(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => {
            let mut text = String::new();
            for (item, gap, _) in spacing::row(items) {
                if let Some(gap) = gap {
                    text.push_str(gap.text());
                }
                text.push_str(&to_unicode_inline(item));
            }
            text
        }
        MathNode::Ident(s)
        | MathNode::Number(s)
        | MathNode::Text(s)
        | MathNode::Operator(s)
        | MathNode::OperatorName(s)
        | MathNode::Space(s) => s.clone(),
        MathNode::Bold(inner) | MathNode::Upright(inner) => to_unicode_inline(inner),
        MathNode::Phantom(inner) => "\u{2007}".repeat(to_unicode_inline(inner).chars().count()),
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
pub fn to_inline_svg_tspans(
    node: &MathNode,
    fs: f32,
    (text_font, math_font): (&str, &str),
) -> String {
    let mut out = format!("<tspan font-family=\"{}\">", xml_escape(math_font));
    emit_inline_tspans(
        node,
        InlineSpanContext {
            fs,
            shift: 0,
            upright: false,
            text_font,
        },
        &mut out,
    );
    out.push_str("</tspan>");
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

fn emit_inline_tspans(node: &MathNode, ctx: InlineSpanContext<'_>, out: &mut String) {
    if emit_inline_atoms(node, ctx, out) {
        return;
    }
    match node {
        MathNode::Row(items) => {
            for (item, gap, _) in spacing::row(items) {
                if let Some(gap) = gap.filter(|_| ctx.shift == 0) {
                    out.push_str(gap.text());
                }
                emit_inline_tspans(item, ctx, out);
            }
        }
        MathNode::Phantom(inner) => {
            out.push_str("<tspan opacity=\"0\">");
            emit_inline_tspans(inner, ctx, out);
            out.push_str("</tspan>");
        }
        MathNode::Upright(inner) => {
            out.push_str("<tspan font-style=\"normal\">");
            emit_inline_tspans(
                inner,
                InlineSpanContext {
                    upright: true,
                    ..ctx
                },
                out,
            );
            out.push_str("</tspan>");
        }
        MathNode::Bold(inner) => {
            out.push_str("<tspan font-weight=\"700\">");
            emit_inline_tspans(inner, ctx, out);
            out.push_str("</tspan>");
        }
        MathNode::Frac(n, d) => {
            emit_inline_tspans(n, ctx, out);
            out.push('/');
            emit_inline_tspans(d, ctx, out);
        }
        MathNode::Sqrt(r) => {
            out.push_str("√(");
            emit_inline_tspans(r, ctx, out);
            out.push(')');
        }
        MathNode::Sup(..) | MathNode::Sub(..) | MathNode::SubSup { .. } => {
            emit_inline_scripts(node, ctx, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_inline_nary(NaryLimits { op, sub, sup, body }, ctx, out);
        }
        MathNode::GroupChr { expr, .. } => emit_inline_tspans(expr, ctx, out),
        MathNode::Delim { left, right, inner } => {
            emit_inline_delim((left, right), inner, ctx, out);
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            out.push_str(&xml_escape(&to_unicode_inline(node)));
        }
        _ => {}
    }
}

fn emit_inline_atoms(node: &MathNode, ctx: InlineSpanContext<'_>, out: &mut String) -> bool {
    let InlineSpanContext {
        fs, shift, upright, ..
    } = ctx;
    match node {
        MathNode::Ident(s) => {
            push_shifted_text(
                out,
                s,
                ShiftedTextStyle {
                    fs,
                    shift,
                    italic: !upright,
                },
            );
            true
        }
        MathNode::Number(s)
        | MathNode::Operator(s)
        | MathNode::OperatorName(s)
        | MathNode::Space(s) => {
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
        MathNode::Text(s) => {
            out.push_str(&format!(
                "<tspan font-family=\"{}\" font-style=\"normal\">",
                xml_escape(ctx.text_font)
            ));
            push_shifted_text(
                out,
                s,
                ShiftedTextStyle {
                    fs,
                    shift,
                    italic: false,
                },
            );
            out.push_str("</tspan>");
            true
        }
        _ => false,
    }
}

#[derive(Clone, Copy)]
struct InlineSpanContext<'a> {
    fs: f32,
    shift: i8,
    upright: bool,
    text_font: &'a str,
}

struct NaryLimits<'a> {
    op: &'a str,
    sub: &'a Option<Box<MathNode>>,
    sup: &'a Option<Box<MathNode>>,
    body: &'a Option<Box<MathNode>>,
}

fn emit_inline_scripts(node: &MathNode, ctx: InlineSpanContext<'_>, out: &mut String) {
    match node {
        MathNode::Sup(b, s) => {
            emit_inline_tspans(b, ctx, out);
            emit_inline_tspans(s, InlineSpanContext { shift: 1, ..ctx }, out);
        }
        MathNode::Sub(b, s) => {
            emit_inline_tspans(b, ctx, out);
            emit_inline_tspans(s, InlineSpanContext { shift: -1, ..ctx }, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_inline_tspans(base, ctx, out);
            emit_inline_tspans(sub, InlineSpanContext { shift: -1, ..ctx }, out);
            emit_inline_tspans(sup, InlineSpanContext { shift: 1, ..ctx }, out);
        }
        _ => {}
    }
}

fn emit_inline_nary(limits: NaryLimits<'_>, ctx: InlineSpanContext<'_>, out: &mut String) {
    out.push_str(&xml_escape(limits.op));
    if let Some(sb) = limits.sub {
        emit_inline_tspans(sb, InlineSpanContext { shift: -1, ..ctx }, out);
    }
    if let Some(sp) = limits.sup {
        emit_inline_tspans(sp, InlineSpanContext { shift: 1, ..ctx }, out);
    }
    if let Some(bd) = limits.body {
        out.push(' ');
        emit_inline_tspans(bd, ctx, out);
    }
}

fn emit_inline_delim(
    (left, right): (&str, &str),
    inner: &MathNode,
    ctx: InlineSpanContext<'_>,
    out: &mut String,
) {
    out.push_str(&xml_escape(left));
    emit_inline_tspans(inner, ctx, out);
    out.push_str(&xml_escape(right));
}
