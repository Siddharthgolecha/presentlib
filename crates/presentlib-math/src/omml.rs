//! Native PowerPoint Office Math Markup Language (OMML `<a14:m><m:oMath>`) emitter.

use crate::{parser::MathNode, spacing};
use presentlib_ir::text::xml_escape;

/// Office sizes normal text in scripts from the explicit run size.
const SCRIPT_SIZE_RATIO: f32 = 0.75;
/// Extended big operators emitted as plain runs are enlarged by this factor.
const EXTENDED_NARY_SCALE: f32 = 1.45;
/// DrawingML `baseline` value (in 1/1000 %) of a fallback superscript run.
const SUPERSCRIPT_BASELINE: i32 = 30000;
/// DrawingML `baseline` value (in 1/1000 %) of a fallback subscript run.
const SUBSCRIPT_BASELINE: i32 = -25000;

/// Font size, color and weight inherited down the tree while emitting runs.
#[derive(Clone, Copy)]
struct RunStyle<'a> {
    font_size_pt: f32,
    text_size_scale: f32,
    inline: bool,
    color: &'a str,
    text_font: &'a str,
    math_font: &'a str,
    bold: bool,
    upright: bool,
}

impl RunStyle<'_> {
    fn scaled(self, ratio: f32) -> Self {
        Self {
            font_size_pt: self.font_size_pt * ratio,
            ..self
        }
    }

    fn script(self) -> Self {
        Self {
            text_size_scale: self.text_size_scale * SCRIPT_SIZE_RATIO,
            ..self
        }
    }

    fn bold(self) -> Self {
        Self { bold: true, ..self }
    }
}

/// Whether a run is typeset as math italic (OMML default) or as normal text.
#[derive(Clone, Copy)]
enum RunForm {
    Italic,
    Upright,
    Text,
}

/// [`RunStyle`] plus the vertical offset used by DrawingML fallback runs.
#[derive(Clone, Copy)]
struct FallbackStyle<'a> {
    run: RunStyle<'a>,
    baseline: i32,
}

impl FallbackStyle<'_> {
    fn bold(self) -> Self {
        Self {
            run: self.run.bold(),
            ..self
        }
    }

    fn at_baseline(self, baseline: i32) -> Self {
        Self { baseline, ..self }
    }
}

/// Which side of the base a group character sits on.
#[derive(Clone, Copy)]
enum GroupSide {
    Top,
    Bottom,
}

/// Emit a display-mode OMML `<a14:m><m:oMathPara><m:oMath>...</m:oMath></m:oMathPara></a14:m>` block.
pub fn to_omml_display(
    node: &MathNode,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    (text_font, math_font): (&str, &str),
) -> String {
    let style = RunStyle {
        font_size_pt,
        text_size_scale: 1.0,
        inline: false,
        color: color_hex,
        text_font,
        math_font,
        bold: false,
        upright: false,
    };
    let paragraph = math_paragraph(node, style, align);
    format!(
        "<a14:m xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\">{paragraph}</a14:m>"
    )
}

fn math_paragraph(node: &MathNode, style: RunStyle<'_>, align: presentlib_ir::HAlign) -> String {
    use presentlib_ir::HAlign;
    let justification = match align {
        HAlign::Center => "center",
        HAlign::Right => "right",
        _ => "left",
    };
    let inner = emit_node(node, style);
    format!(
        "<m:oMathPara xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:oMathParaPr><m:jc m:val=\"{justification}\"/></m:oMathParaPr><m:oMath>{inner}</m:oMath></m:oMathPara>"
    )
}

/// Emit an inline OMML run wrapped in OOXML `<mc:AlternateContent>` (native `<a14:m><m:oMathPara><m:oMath>`
/// for PowerPoint, with structured `<a:r>` DrawingML runs in `<mc:Fallback>` supporting sub/superscripts).
pub fn to_omml_inline(
    node: &MathNode,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    (text_font, math_font): (&str, &str),
) -> String {
    let style = RunStyle {
        font_size_pt,
        text_size_scale: 1.0,
        inline: true,
        color: color_hex,
        text_font,
        math_font,
        bold: false,
        upright: false,
    };
    let paragraph = math_paragraph(node, style, align);
    let mut fallback_runs = String::new();
    let fallback_style = FallbackStyle {
        run: style,
        baseline: 0,
    };
    emit_fallback_runs(node, fallback_style, &mut fallback_runs);
    if fallback_runs.is_empty() {
        let sz = (font_size_pt * 100.0).round() as i32;
        let clr = xml_escape(color_hex);
        let font = xml_escape(math_font);
        fallback_runs = format!(
            "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" i=\"1\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{clr}\"/></a:solidFill><a:latin typeface=\"{font}\"/></a:rPr><a:t></a:t></a:r>"
        );
    }
    format!(
        "<mc:AlternateContent xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\"><mc:Choice xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\" Requires=\"a14\"><a14:m>{paragraph}</a14:m></mc:Choice><mc:Fallback>{fallback_runs}</mc:Fallback></mc:AlternateContent>"
    )
}

fn emit_fallback_run(text: &str, form: RunForm, style: FallbackStyle<'_>, out: &mut String) {
    if text.is_empty() {
        return;
    }
    let sz = (style.run.font_size_pt * 100.0).round() as i32;
    let clr = xml_escape(style.run.color);
    let i = match form {
        RunForm::Italic => "1",
        RunForm::Upright | RunForm::Text => "0",
    };
    let b = if style.run.bold { "1" } else { "0" };
    let bl = if style.baseline != 0 {
        format!(" baseline=\"{}\"", style.baseline)
    } else {
        String::new()
    };
    let font = typeface(style.run, form);
    out.push_str(&format!(
        "<a:r><a:rPr lang=\"en-US\" sz=\"{sz}\" b=\"{b}\" i=\"{i}\"{bl} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{clr}\"/></a:solidFill><a:latin typeface=\"{font}\"/></a:rPr><a:t>{}</a:t></a:r>",
        xml_escape(text)
    ));
}

fn emit_fallback_runs(node: &MathNode, style: FallbackStyle<'_>, out: &mut String) {
    match node {
        MathNode::Row(items) => {
            for (item, gap, _) in spacing::row(items) {
                if let Some(gap) = gap.filter(|_| style.baseline == 0) {
                    emit_fallback_run(gap.text(), RunForm::Upright, style, out);
                }
                emit_fallback_runs(item, style, out);
            }
        }
        MathNode::Ident(s) => emit_fallback_run(
            s,
            if style.run.upright {
                RunForm::Upright
            } else {
                RunForm::Italic
            },
            style,
            out,
        ),
        MathNode::Number(s)
        | MathNode::Operator(s)
        | MathNode::OperatorName(s)
        | MathNode::Space(s) => emit_fallback_run(s, RunForm::Upright, style, out),
        MathNode::Text(s) => emit_fallback_run(s, RunForm::Text, style, out),
        MathNode::Upright(inner) => emit_fallback_runs(
            inner,
            FallbackStyle {
                run: RunStyle {
                    upright: true,
                    ..style.run
                },
                ..style
            },
            out,
        ),
        MathNode::Bold(inner) => emit_fallback_runs(inner, style.bold(), out),
        MathNode::Phantom(_) => emit_fallback_run("\u{2007}", RunForm::Upright, style, out),
        MathNode::Frac(n, d) => {
            emit_fallback_runs(n, style, out);
            emit_fallback_run("/", RunForm::Upright, style, out);
            emit_fallback_runs(d, style, out);
        }
        MathNode::Sqrt(r) => {
            emit_fallback_run("√(", RunForm::Upright, style, out);
            emit_fallback_runs(r, style, out);
            emit_fallback_run(")", RunForm::Upright, style, out);
        }
        MathNode::Sup(b, s) => {
            emit_fallback_runs(b, style, out);
            emit_fallback_runs(s, style.at_baseline(SUPERSCRIPT_BASELINE), out);
        }
        MathNode::Sub(b, s) => {
            emit_fallback_runs(b, style, out);
            emit_fallback_runs(s, style.at_baseline(SUBSCRIPT_BASELINE), out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_fallback_runs(base, style, out);
            emit_fallback_runs(sub, style.at_baseline(SUBSCRIPT_BASELINE), out);
            emit_fallback_runs(sup, style.at_baseline(SUPERSCRIPT_BASELINE), out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_fallback_run(op, RunForm::Upright, style, out);
            if let Some(sb) = sub {
                emit_fallback_runs(sb, style.at_baseline(SUBSCRIPT_BASELINE), out);
            }
            if let Some(sp) = sup {
                emit_fallback_runs(sp, style.at_baseline(SUPERSCRIPT_BASELINE), out);
            }
            if let Some(bd) = body {
                emit_fallback_runs(bd, style, out);
            }
        }
        MathNode::GroupChr { expr, .. } => emit_fallback_runs(expr, style, out),
        MathNode::Delim { left, right, inner } => {
            emit_fallback_run(left, RunForm::Upright, style, out);
            emit_fallback_runs(inner, style, out);
            emit_fallback_run(right, RunForm::Upright, style, out);
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            let txt = crate::svg::to_unicode_inline(node);
            emit_fallback_run(&txt, RunForm::Italic, style, out);
        }
    }
}

fn typeface(style: RunStyle<'_>, form: RunForm) -> String {
    match form {
        RunForm::Text => xml_escape(style.text_font),
        _ => xml_escape(style.math_font),
    }
}

fn rpr_xml(style: RunStyle<'_>, form: RunForm) -> String {
    let font = typeface(style, form);
    let size = match form {
        RunForm::Text => style.font_size_pt * style.text_size_scale,
        _ => style.font_size_pt,
    };
    let sz = (size * 100.0).round() as i32;
    let color_hex = xml_escape(style.color);
    let b = if style.bold { " b=\"1\"" } else { "" };
    format!(
        "<a:rPr lang=\"en-US\" sz=\"{sz}\"{b}><a:solidFill><a:srgbClr val=\"{color_hex}\"/></a:solidFill><a:latin typeface=\"{font}\"/></a:rPr>"
    )
}

fn emit_run(text: &str, style: RunStyle<'_>, form: RunForm) -> String {
    let props = match form {
        RunForm::Text => "<m:rPr><m:nor/></m:rPr>",
        RunForm::Upright => "<m:rPr><m:sty m:val=\"p\"/></m:rPr>",
        RunForm::Italic => "",
    };
    let rpr = rpr_xml(style, form);
    format!("<m:r>{props}{rpr}<m:t>{}</m:t></m:r>", xml_escape(text))
}

fn emit_row(items: &[MathNode], style: RunStyle<'_>) -> String {
    let mut nodes = spacing::row(items).peekable();
    let mut out = String::new();
    let mut previous: Option<&MathNode> = None;
    while let Some((node, gap, binary)) = nodes.next() {
        let next = nodes.peek();
        match node {
            // Office leaves U+00D7 tight even in math mode.
            MathNode::Operator(op) if binary && op == "×" => {
                let space = emit_run(spacing::Gap::Medium.text(), style, RunForm::Upright);
                let operator = emit_run(op, style, RunForm::Upright);
                no_break(&mut out, &format!("{space}{operator}{space}"));
            }
            // A comma between two numbers is treated as part of a single number by Office.
            MathNode::Operator(op)
                if op == ","
                    && matches!(previous, Some(MathNode::Number(_)))
                    && matches!(next, Some((MathNode::Number(_), _, _))) =>
            {
                let comma = emit_run(op, style, RunForm::Upright);
                let space = emit_run(spacing::Gap::Thin.text(), style, RunForm::Upright);
                no_break(&mut out, &format!("{comma}{space}"));
            }
            MathNode::OperatorName(name) => {
                let thin = |gap| matches!(gap, Some(spacing::Gap::Thin));
                out.push_str(&emit_operator_name(
                    name,
                    style,
                    thin(gap) && !matches!(previous, Some(MathNode::OperatorName(_))),
                    next.is_some_and(|(_, gap, _)| thin(*gap)),
                ));
            }
            _ => out.push_str(&emit_node(node, style)),
        }
        previous = Some(node);
    }
    out
}

fn no_break(out: &mut String, content: &str) {
    use std::fmt::Write;
    let _ = write!(
        out,
        "<m:box><m:boxPr><m:noBreak m:val=\"1\"/></m:boxPr><m:e>{content}</m:e></m:box>"
    );
}

fn emit_operator_name(name: &str, style: RunStyle<'_>, before: bool, after: bool) -> String {
    let space = |yes| {
        if yes {
            emit_run(spacing::Gap::Thin.text(), style, RunForm::Upright)
        } else {
            String::new()
        }
    };
    let before = space(before);
    let after = space(after);
    let name = emit_run(name, style, RunForm::Upright);
    format!(
        "<m:box><m:boxPr><m:opEmu m:val=\"1\"/></m:boxPr><m:e>{before}{name}{after}</m:e></m:box>"
    )
}

fn emit_node(node: &MathNode, style: RunStyle<'_>) -> String {
    match node {
        MathNode::Row(items) => emit_row(items, style),
        MathNode::Ident(s) => emit_run(
            s,
            style,
            if style.upright {
                RunForm::Upright
            } else {
                RunForm::Italic
            },
        ),
        MathNode::Space(s) if s.is_empty() => String::new(),
        MathNode::Operator(s) | MathNode::Number(s) | MathNode::Space(s) => {
            emit_run(s, style, RunForm::Upright)
        }
        MathNode::OperatorName(s) => emit_operator_name(s, style, false, false),
        MathNode::Text(s) => emit_run(s, style, RunForm::Text),
        MathNode::Upright(inner) => emit_node(
            inner,
            RunStyle {
                upright: true,
                ..style
            },
        ),
        MathNode::Bold(inner) => emit_node(inner, style.bold()),
        MathNode::Phantom(inner) => format!(
            "<m:phant><m:phantPr><m:show m:val=\"0\"/></m:phantPr><m:e>{}</m:e></m:phant>",
            emit_node(inner, style)
        ),
        MathNode::Frac(num, den) => format!(
            "<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>",
            emit_node(num, style),
            emit_node(den, style)
        ),
        MathNode::Sqrt(rad) => format!(
            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
            emit_node(rad, style)
        ),
        MathNode::Sup(..) | MathNode::Sub(..) | MathNode::SubSup { .. } => {
            emit_script_node(node, style)
        }
        MathNode::Nary { op, sub, sup, body } => {
            emit_nary(NaryLimits { op, sub, sup, body }, style)
        }
        MathNode::GroupChr {
            chr,
            pos_bottom,
            expr,
            label,
        } => {
            let side = if *pos_bottom {
                GroupSide::Bottom
            } else {
                GroupSide::Top
            };
            emit_group_chr(
                GroupSpec {
                    chr: *chr,
                    side,
                    expr,
                    label: label.as_deref(),
                },
                style,
            )
        }
        MathNode::Delim { left, right, inner } => format!(
            "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{}</m:e></m:d>",
            xml_escape(left),
            xml_escape(right),
            emit_node(inner, style)
        ),
        MathNode::Cases(rows) => emit_cases(rows, style),
        MathNode::Aligned(rows) => emit_aligned(rows, style),
        MathNode::Matrix { left, right, rows } => emit_matrix(left, right, rows, style),
    }
}

fn emit_script_node(node: &MathNode, style: RunStyle<'_>) -> String {
    let script = style.script();
    match node {
        MathNode::Sup(base, sup) => format!(
            "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
            emit_node(base, style),
            emit_node(sup, script)
        ),
        MathNode::Sub(base, sub) => format!(
            "<m:sSub><m:e>{}</m:e><m:sub>{}</m:sub></m:sSub>",
            emit_node(base, style),
            emit_node(sub, script)
        ),
        MathNode::SubSup { base, sub, sup } => format!(
            "<m:sSubSup><m:e>{}</m:e><m:sub>{}</m:sub><m:sup>{}</m:sup></m:sSubSup>",
            emit_node(base, style),
            emit_node(sub, script),
            emit_node(sup, script)
        ),
        _ => String::new(),
    }
}

fn emit_aligned(rows: &[Vec<MathNode>], style: RunStyle<'_>) -> String {
    // PowerPoint consumes a bare ampersand run as an alignment tab. Putting it
    // inside a styled run can print it literally, especially before a script.
    const TAB: &str = "<m:r><m:t>&amp;</m:t></m:r>";
    let mut xml = String::from(r#"<m:eqArr><m:eqArrPr><m:baseJc m:val="center"/></m:eqArrPr>"#);
    for row in rows {
        xml.push_str("<m:e>");
        for (index, cell) in row.iter().enumerate() {
            if index > 0 {
                xml.push_str(TAB);
            }
            xml.push_str(&emit_node(cell, style));
        }
        // An unpaired left cell ends at its alignment point.
        if row.len() % 2 == 1 {
            xml.push_str(TAB);
        }
        xml.push_str("</m:e>");
    }
    xml.push_str("</m:eqArr>");
    xml
}

struct NaryLimits<'a> {
    op: &'a str,
    sub: &'a Option<Box<MathNode>>,
    sup: &'a Option<Box<MathNode>>,
    body: &'a Option<Box<MathNode>>,
}

struct GroupSpec<'a> {
    chr: char,
    side: GroupSide,
    expr: &'a MathNode,
    label: Option<&'a MathNode>,
}

fn emit_nary(limits: NaryLimits<'_>, style: RunStyle<'_>) -> String {
    let NaryLimits { op, sub, sup, body } = limits;
    let script_xml = |n: &Option<Box<MathNode>>| {
        n.as_deref()
            .map(|n| emit_node(n, style.script()))
            .unwrap_or_default()
    };
    let sub_xml = script_xml(sub);
    let sup_xml = script_xml(sup);
    if matches!(op, "∑" | "∏" | "∐" | "∫" | "∬" | "∭" | "∮") {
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
            .map(|n| emit_node(n, style))
            .unwrap_or_else(|| emit_run("\u{200B}", style, RunForm::Upright));
        let location = if style.inline { "subSup" } else { "undOvr" };
        return format!(
            "<m:nary><m:naryPr><m:chr m:val=\"{}\"/><m:limLoc m:val=\"{location}\"/>{sub_hide}{sup_hide}</m:naryPr><m:sub>{sub_xml}</m:sub><m:sup>{sup_xml}</m:sup><m:e>{body_xml}</m:e></m:nary>",
            xml_escape(op)
        );
    }
    // Extended big operators (⋁, ⋀, ⋃, ⋂, ⨁, ⨂) fail LibreOffice's <m:nary> whitelist;
    // emit stacked limits via <m:limLow>/<m:limUpp> for cross-renderer compatibility.
    let mut base = emit_run(op, style.scaled(EXTENDED_NARY_SCALE), RunForm::Upright);
    if sub.is_some() {
        base = format!("<m:limLow><m:e>{base}</m:e><m:lim>{sub_xml}</m:lim></m:limLow>");
    }
    if sup.is_some() {
        base = format!("<m:limUpp><m:e>{base}</m:e><m:lim>{sup_xml}</m:lim></m:limUpp>");
    }
    let body_xml = body
        .as_deref()
        .map(|n| emit_node(n, style))
        .unwrap_or_default();
    format!("{base}{body_xml}")
}

fn emit_group_chr(spec: GroupSpec<'_>, style: RunStyle<'_>) -> String {
    let GroupSpec {
        chr,
        side,
        expr,
        label,
    } = spec;
    let pos_val = match side {
        GroupSide::Bottom => "bot",
        GroupSide::Top => "top",
    };
    let gc = match chr {
        '\0' => emit_node(expr, style),
        '¯' => format!(
            "<m:bar><m:barPr><m:pos m:val=\"top\"/></m:barPr><m:e>{}</m:e></m:bar>",
            emit_node(expr, style)
        ),
        _ => format!(
            "<m:groupChr><m:groupChrPr><m:chr m:val=\"{chr}\"/><m:pos m:val=\"{pos_val}\"/></m:groupChrPr><m:e>{}</m:e></m:groupChr>",
            emit_node(expr, style)
        ),
    };
    let Some(lbl) = label else {
        return gc;
    };
    let lim = emit_node(lbl, style.script());
    match side {
        GroupSide::Bottom => {
            format!("<m:limLow><m:e>{gc}</m:e><m:lim>{lim}</m:lim></m:limLow>")
        }
        GroupSide::Top => {
            format!("<m:limUpp><m:e>{gc}</m:e><m:lim>{lim}</m:lim></m:limUpp>")
        }
    }
}

fn emit_cases(rows: &[(MathNode, Option<MathNode>)], style: RunStyle<'_>) -> String {
    let mut mrs = String::new();
    for (expr, cond) in rows {
        let e_xml = emit_node(expr, style);
        let c_xml = cond
            .as_ref()
            .map(|c| emit_node(c, style))
            .unwrap_or_default();
        mrs.push_str(&format!(
            "<m:mr><m:e>{e_xml}</m:e><m:e>{c_xml}</m:e></m:mr>"
        ));
    }
    format!(
        "<m:d><m:dPr><m:begChr m:val=\"{{\"/><m:endChr m:val=\"\"/></m:dPr><m:e><m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"2\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc></m:mcs></m:mPr>{mrs}</m:m></m:e></m:d>"
    )
}

fn emit_matrix(left: &str, right: &str, rows: &[Vec<MathNode>], style: RunStyle<'_>) -> String {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let mut mrs = String::new();
    for row in rows {
        mrs.push_str("<m:mr>");
        for cell in row {
            mrs.push_str(&format!("<m:e>{}</m:e>", emit_node(cell, style)));
        }
        mrs.push_str("</m:mr>");
    }
    let mat = format!(
        "<m:m><m:mPr><m:mcs><m:mc><m:mcPr><m:count m:val=\"{cols}\"/><m:mcJc m:val=\"left\"/></m:mcPr></m:mc></m:mcs></m:mPr>{mrs}</m:m>"
    );
    if left.is_empty() && right.is_empty() {
        return mat;
    }
    format!(
        "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{mat}</m:e></m:d>",
        xml_escape(left),
        xml_escape(right)
    )
}
