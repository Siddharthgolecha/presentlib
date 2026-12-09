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
/// for PowerPoint, with structured `<a:r>` DrawingML runs in `<mc:Fallback>` supporting sub/superscripts).
pub fn to_omml_inline(node: &MathNode, font_size_pt: f32, color_hex: &str) -> String {
    let inner = emit_node(node, font_size_pt, color_hex, false);
    let mut fallback_runs = String::new();
    emit_fallback_runs(node, font_size_pt, color_hex, 0, false, &mut fallback_runs);
    if fallback_runs.is_empty() {
        let sz = (font_size_pt * 100.0).round() as i32;
        fallback_runs = format!(
            "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" i=\"1\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{color_hex}\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr><a:t></a:t></a:r>"
        );
    }
    format!(
        "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" Requires=\"a14\"><a14:m><m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMath>{inner}</m:oMath></m:oMathPara></a14:m></mc:Choice><mc:Fallback>{fallback_runs}</mc:Fallback></mc:AlternateContent>"
    )
}

fn emit_fallback_run(
    text: &str,
    fs: f32,
    clr: &str,
    baseline: i32,
    italic: bool,
    bold: bool,
    out: &mut String,
) {
    if text.is_empty() {
        return;
    }
    let sz = (fs * 100.0).round() as i32;
    let i = if italic { "1" } else { "0" };
    let b = if bold { "1" } else { "0" };
    let bl = if baseline != 0 {
        format!(" baseline=\"{baseline}\"")
    } else {
        String::new()
    };
    out.push_str(&format!(
        "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\"{bl} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{clr}\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr><a:t>{}</a:t></a:r>",
        xml_escape(text)
    ));
}

fn emit_fallback_runs(
    node: &MathNode,
    fs: f32,
    clr: &str,
    baseline: i32,
    bold: bool,
    out: &mut String,
) {
    match node {
        MathNode::Row(items) => {
            for item in items {
                emit_fallback_runs(item, fs, clr, baseline, bold, out);
            }
        }
        MathNode::Ident(s) => emit_fallback_run(s, fs, clr, baseline, true, bold, out),
        MathNode::Number(s) | MathNode::Text(s) => {
            emit_fallback_run(s, fs, clr, baseline, false, bold, out)
        }
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
            );
            let txt = if pad && baseline == 0 {
                format!(" {s} ")
            } else {
                s.clone()
            };
            emit_fallback_run(&txt, fs, clr, baseline, false, bold, out);
        }
        MathNode::Bold(inner) => emit_fallback_runs(inner, fs, clr, baseline, true, out),
        MathNode::Frac(n, d) => {
            emit_fallback_runs(n, fs, clr, baseline, bold, out);
            emit_fallback_run("/", fs, clr, baseline, false, bold, out);
            emit_fallback_runs(d, fs, clr, baseline, bold, out);
        }
        MathNode::Sqrt(r) => {
            emit_fallback_run("√(", fs, clr, baseline, false, bold, out);
            emit_fallback_runs(r, fs, clr, baseline, bold, out);
            emit_fallback_run(")", fs, clr, baseline, false, bold, out);
        }
        MathNode::Sup(b, s) => {
            emit_fallback_runs(b, fs, clr, baseline, bold, out);
            emit_fallback_runs(s, fs, clr, 30000, bold, out);
        }
        MathNode::Sub(b, s) => {
            emit_fallback_runs(b, fs, clr, baseline, bold, out);
            emit_fallback_runs(s, fs, clr, -25000, bold, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_fallback_runs(base, fs, clr, baseline, bold, out);
            emit_fallback_runs(sub, fs, clr, -25000, bold, out);
            emit_fallback_runs(sup, fs, clr, 30000, bold, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_fallback_run(op, fs, clr, baseline, false, bold, out);
            if let Some(sb) = sub {
                emit_fallback_runs(sb, fs, clr, -25000, bold, out);
            }
            if let Some(sp) = sup {
                emit_fallback_runs(sp, fs, clr, 30000, bold, out);
            }
            if let Some(bd) = body {
                emit_fallback_runs(bd, fs, clr, baseline, bold, out);
            }
        }
        MathNode::GroupChr { expr, .. } => emit_fallback_runs(expr, fs, clr, baseline, bold, out),
        MathNode::Delim { left, right, inner } => {
            emit_fallback_run(left, fs, clr, baseline, false, bold, out);
            emit_fallback_runs(inner, fs, clr, baseline, bold, out);
            emit_fallback_run(right, fs, clr, baseline, false, bold, out);
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            let txt = crate::svg::to_unicode_inline(node);
            emit_fallback_run(&txt, fs, clr, baseline, true, bold, out);
        }
    }
}

fn rpr_xml(font_size_pt: f32, color_hex: &str, bold: bool) -> String {
    let sz = (font_size_pt * 100.0).round() as i32;
    let b = if bold { " b=\"1\"" } else { "" };
    format!(
        "<a:rPr lang=\"en-US\" sz=\"{sz}\"{b}><a:solidFill><a:srgbClr val=\"{color_hex}\"/></a:solidFill><a:latin typeface=\"Cambria Math\"/></a:rPr>"
    )
}

fn emit_run(text: &str, font_size_pt: f32, color_hex: &str, normal: bool, bold: bool) -> String {
    let nor = if normal {
        "<m:rPr><m:nor/></m:rPr>"
    } else {
        ""
    };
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
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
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
        MathNode::Nary { op, sub, sup, body } => {
            let sub_xml = sub
                .as_deref()
                .map(|n| emit_node(n, fs * 0.75, clr, bold))
                .unwrap_or_default();
            let sup_xml = sup
                .as_deref()
                .map(|n| emit_node(n, fs * 0.75, clr, bold))
                .unwrap_or_default();
            if matches!(op.as_str(), "∑" | "∏" | "∐" | "∫" | "∬" | "∭" | "∮") {
                let sub_hide = if sub.is_none() {
                    "<m:subHide m:val=\"on\"/>"
                } else {
                    ""
                };
                let sup_hide = if sup.is_none() {
                    "<m:supHide m:val=\"on\"/>"
                } else {
                    ""
                };
                let body_xml = body
                    .as_deref()
                    .map(|n| emit_node(n, fs, clr, bold))
                    .unwrap_or_else(|| emit_run("\u{200B}", fs, clr, true, bold));
                format!(
                    "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"undOvr\"/>{sub_hide}{sup_hide}</m:naryPr><m:sub>{sub_xml}</m:sub><m:sup>{sup_xml}</m:sup><m:e>{body_xml}</m:e></m:nary>",
                    xml_escape(op)
                )
            } else {
                // Extended big operators (⋁, ⋀, ⋃, ⋂, ⨁, ⨂) fail LibreOffice's <m:nary> whitelist;
                // emit stacked limits via <m:limLow>/<m:limUpp> for cross-renderer compatibility.
                let mut base = emit_run(op, fs * 1.45, clr, true, bold);
                if sub.is_some() {
                    base =
                        format!("<m:limLow><m:e>{base}</m:e><m:lim>{sub_xml}</m:lim></m:limLow>");
                }
                if sup.is_some() {
                    base =
                        format!("<m:limUpp><m:e>{base}</m:e><m:lim>{sup_xml}</m:lim></m:limUpp>");
                }
                let body_xml = body
                    .as_deref()
                    .map(|n| emit_node(n, fs, clr, bold))
                    .unwrap_or_default();
                format!("{base}{body_xml}")
            }
        }
        MathNode::GroupChr {
            chr,
            pos_bottom,
            expr,
            label,
        } => {
            let pos_val = if *pos_bottom { "bot" } else { "top" };
            let gc = format!(
                "<m:groupChr><m:groupChrPr><m:chr m:val=\"{chr}\"/><m:pos m:val=\"{pos_val}\"/></m:groupChrPr><m:e>{}</m:e></m:groupChr>",
                emit_node(expr, fs, clr, bold)
            );
            if let Some(lbl) = label {
                let lim = emit_node(lbl, fs * 0.75, clr, bold);
                if *pos_bottom {
                    format!("<m:limLow><m:e>{gc}</m:e><m:lim>{lim}</m:lim></m:limLow>")
                } else {
                    format!("<m:limUpp><m:e>{gc}</m:e><m:lim>{lim}</m:lim></m:limUpp>")
                }
            } else {
                gc
            }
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
                mrs.push_str(&format!(
                    "<m:mr><m:e>{e_xml}</m:e><m:e>{c_xml}</m:e></m:mr>"
                ));
            }
            format!(
                "<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"2\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc></m:mcs></m:mPr>{mrs}</m:m></m:e></m:d>"
            )
        }
        MathNode::Aligned(rows) => {
            let mut es = String::new();
            for row in rows {
                let mut cell_xml = String::new();
                for cell in row {
                    cell_xml.push_str(&emit_node(cell, fs, clr, bold));
                }
                es.push_str(&format!("<m:e>{cell_xml}</m:e>"));
            }
            format!("<m:eqArr>{es}</m:eqArr>")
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
