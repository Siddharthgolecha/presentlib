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
        MathNode::Nary { op, sub, sup, body } => {
            let mut out = op.clone();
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
        MathNode::GroupChr { expr, label, .. } => match label {
            Some(l) => format!("{} [{}]", to_unicode_inline(expr), to_unicode_inline(l)),
            None => to_unicode_inline(expr),
        },
        MathNode::Delim { left, right, inner } => {
            format!("{left}{}{right}", to_unicode_inline(inner))
        }
        MathNode::Cases(rows) => rows
            .iter()
            .map(|(e, c)| match c {
                Some(cond) => format!("{} ({})", to_unicode_inline(e), to_unicode_inline(cond)),
                None => to_unicode_inline(e),
            })
            .collect::<Vec<_>>()
            .join("; "),
        MathNode::Aligned(rows) => rows
            .iter()
            .map(|r| r.iter().map(to_unicode_inline).collect::<String>())
            .collect::<Vec<_>>()
            .join("; "),
        MathNode::Matrix { left, right, rows } => {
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
    }
}

/// Convert a `MathNode` into SVG `<tspan>` markup with real superscript/subscript shifts.
pub fn to_inline_svg_tspans(node: &MathNode, fs: f32) -> String {
    let mut out = String::new();
    emit_inline_tspans(node, fs, 0, &mut out);
    out
}

/// Append `text` (escaped), wrapped in a baseline-shifted `<tspan>` when `shift != 0`.
/// `italic` adds `font-style="italic"` (identifiers).
fn push_shifted_text(out: &mut String, text: &str, fs: f32, shift: i8, italic: bool) {
    let escaped = xml_escape(text);
    match (shift, italic) {
        (0, false) => out.push_str(&escaped),
        (0, true) => out.push_str(&format!("<tspan font-style=\"italic\">{escaped}</tspan>")),
        _ => {
            let baseline = if shift > 0 { "super" } else { "sub" };
            let size = fs * SCRIPT_TSPAN_SCALE;
            let style = if italic { " font-style=\"italic\"" } else { "" };
            out.push_str(&format!(
                "<tspan{style} baseline-shift=\"{baseline}\" font-size=\"{size:.2}\">{escaped}</tspan>"
            ));
        }
    }
}

fn emit_inline_tspans(node: &MathNode, fs: f32, shift: i8, out: &mut String) {
    match node {
        MathNode::Row(items) => {
            for item in items {
                emit_inline_tspans(item, fs, shift, out);
            }
        }
        MathNode::Ident(s) => push_shifted_text(out, s, fs, shift, true),
        MathNode::Number(s) | MathNode::Text(s) => push_shifted_text(out, s, fs, shift, false),
        MathNode::Operator(s) => {
            let text = if is_spaced_operator(s) && shift == 0 {
                format!(" {s} ")
            } else {
                s.clone()
            };
            push_shifted_text(out, &text, fs, shift, false);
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
        MathNode::Sup(b, s) => {
            emit_inline_tspans(b, fs, shift, out);
            emit_inline_tspans(s, fs, 1, out);
        }
        MathNode::Sub(b, s) => {
            emit_inline_tspans(b, fs, shift, out);
            emit_inline_tspans(s, fs, -1, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_inline_tspans(base, fs, shift, out);
            emit_inline_tspans(sub, fs, -1, out);
            emit_inline_tspans(sup, fs, 1, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            out.push_str(&xml_escape(op));
            if let Some(sb) = sub {
                emit_inline_tspans(sb, fs, -1, out);
            }
            if let Some(sp) = sup {
                emit_inline_tspans(sp, fs, 1, out);
            }
            if let Some(bd) = body {
                out.push(' ');
                emit_inline_tspans(bd, fs, shift, out);
            }
        }
        MathNode::GroupChr { expr, .. } => emit_inline_tspans(expr, fs, shift, out),
        MathNode::Delim { left, right, inner } => {
            out.push_str(&xml_escape(left));
            emit_inline_tspans(inner, fs, shift, out);
            out.push_str(&xml_escape(right));
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            out.push_str(&xml_escape(&to_unicode_inline(node)));
        }
    }
}
