//! Native PowerPoint Office Math Markup Language (OMML `<a14:m><m:oMath>`) emitter.

use crate::parser::MathNode;
use crate::xml_escape;

/// Emit a display-mode OMML `<a14:m><m:oMathPara><m:oMath>...</m:oMath></m:oMathPara></a14:m>` block.
pub fn to_omml_display(node: &MathNode, font_size_pt: f32, color_hex: &str) -> String {
    let inner = emit_node(node, font_size_pt, color_hex, false);
    format!(
        "<a14:m xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\"><m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMath>{inner}</m:oMath></m:oMathPara></a14:m>"
    )
}

/// Emit an inline OMML run wrapped in OOXML `<mc:AlternateContent>` (native `<a14:m><m:oMathPara><m:oMath>`
/// for PowerPoint, with a styled Cambria Math `<mc:Fallback>` run for viewers without inline `a14:m`).
pub fn to_omml_inline(node: &MathNode, font_size_pt: f32, color_hex: &str) -> String {
    let inner = emit_node(node, font_size_pt, color_hex, false);
    let fallback = crate::svg::to_unicode_inline(node);
    let sz = (font_size_pt * 100.0).round() as i32;
    format!(
        "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" Requires=\"a14\"><a14:m><m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMath>{inner}</m:oMath></m:oMathPara></a14:m></mc:Choice><mc:Fallback><a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" i=\"1\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{color_hex}\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr><a:t>{}</a:t></a:r></mc:Fallback></mc:AlternateContent>",
        xml_escape(&fallback)
    )
}

fn rpr_xml(font_size_pt: f32, color_hex: &str, bold: bool) -> String {
    let sz = (font_size_pt * 100.0).round() as i32;
    let b = if bold { " b=\"1\"" } else { "" };
    format!(
        "<a:rPr lang=\"en-US\" sz=\"{sz}\"{b}><a:solidFill><a:srgbClr val=\"{color_hex}\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr>"
    )
}

fn emit_run(text: &str, font_size_pt: f32, color_hex: &str, normal: bool, bold: bool) -> String {
    let nor = if normal { "<m:rPr><m:nor/></m:rPr>" } else { "" };
    let rpr = rpr_xml(font_size_pt, color_hex, bold);
    format!("<m:r>{nor}{rpr}<m:t>{}</m:t></m:r>", xml_escape(text))
}

fn emit_node(node: &MathNode, fs: f32, clr: &str, bold: bool) -> String {
    match node {
        MathNode::Row(items) => items.iter().map(|n| emit_node(n, fs, clr, bold)).collect(),
        MathNode::Ident(s) => emit_run(s, fs, clr, false, bold),
        MathNode::Number(s) => emit_run(s, fs, clr, true, bold),
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+" | "−" | "<" | ">" | "≤" | "≥" | "≠" | "≈" | "≡" | "∧" | "∨" | "∈" | "→" | "⇒"
            );
            let txt = if pad { format!(" {s} ") } else { s.clone() };
            emit_run(&txt, fs, clr, true, bold)
        }
        MathNode::Text(s) => emit_run(s, fs, clr, true, bold),
        MathNode::Bold(inner) => emit_node(inner, fs, clr, true),
        MathNode::Frac(num, den) => format!(
            "<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            emit_node(num, fs, clr, bold),
            emit_node(den, fs, clr, bold)
        ),
        MathNode::Sqrt(rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
            emit_node(rad, fs, clr, bold)
        ),
        MathNode::Sup(base, sup) => format!(
            "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
            emit_node(base, fs, clr, bold),
            emit_node(sup, fs * 0.75, clr, bold)
        ),
        MathNode::Sub(base, sub) => format!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            emit_node(base, fs, clr, bold),
            emit_node(sub, fs * 0.75, clr, bold)
        ),
        MathNode::SubSup { base, sub, sup } => format!(
            "<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>",
            emit_node(base, fs, clr, bold),
            emit_node(sub, fs * 0.75, clr, bold),
            emit_node(sup, fs * 0.75, clr, bold)
        ),
        MathNode::Nary { op, sub, sup } => {
            let sub_xml = sub
                .as_deref()
                .map(|n| emit_node(n, fs * 0.75, clr, bold))
                .unwrap_or_default();
            let sup_xml = sup
                .as_deref()
                .map(|n| emit_node(n, fs * 0.75, clr, bold))
                .unwrap_or_default();
            format!(
                "<m:nary><m:naryPr><m:chr m:val=\"{}\"/></m:naryPr><m:sub>{sub_xml}</m:sub><m:sup>{sup_xml}</m:sup><m:e/></m:nary>",
                xml_escape(op)
            )
        }
        MathNode::Delim { left, right, inner } => format!(
            "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
            xml_escape(left),
            xml_escape(right),
            emit_node(inner, fs, clr, bold)
        ),
        MathNode::Cases(rows) => {
            let mut mrs = String::new();
            for (expr, cond) in rows {
                let e_xml = emit_node(expr, fs, clr, bold);
                let c_xml = cond
                    .as_ref()
                    .map(|c| emit_node(c, fs, clr, bold))
                    .unwrap_or_default();
                mrs.push_str(&format!("<m:mr><m:e>{e_xml}</m:e><m:e>{c_xml}</m:e></m:mr>"));
            }
            format!(
                "<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"2\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc></m:mcs></m:mPr>{mrs}</m:m></m:e></m:d>"
            )
        }
        MathNode::Matrix { left, right, rows } => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            let mut mrs = String::new();
            for row in rows {
                mrs.push_str("<m:mr>");
                for cell in row {
                    mrs.push_str(&format!("<m:e>{}</m:e>", emit_node(cell, fs, clr, bold)));
                }
                mrs.push_str("</m:mr>");
            }
            let mat = format!(
                "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"{cols}\"/><m:mcJc m:val=\"center\"/></m:mcPr></m:mc></m:mcs></m:mPr>{mrs}</m:m>"
            );
            if left.is_empty() && right.is_empty() {
                mat
            } else {
                format!(
                    "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{mat}</m:e></m:d>",
                    xml_escape(left),
                    xml_escape(right)
                )
            }
        }
    }
}

