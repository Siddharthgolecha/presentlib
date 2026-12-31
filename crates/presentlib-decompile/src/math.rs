//! Recover editable Presentlib math from native PowerPoint equations.

use std::fmt::Write;

use crate::xml_util::XmlNode;

pub(crate) const OMML_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

pub(crate) fn is_omml(node: &XmlNode) -> bool {
    node.namespace == Some(OMML_NS)
}

/// A direct Office math run, or the native branch of an inline math run.
pub(crate) fn equation(node: &XmlNode) -> Option<&XmlNode> {
    match node.local_name.as_str() {
        "oMath" if is_omml(node) => Some(node),
        "m" | "oMathPara" => node.find_descendant("oMath").filter(|node| is_omml(node)),
        "AlternateContent" => node
            .children_named("Choice")
            .filter_map(|choice| choice.child("m"))
            .find_map(equation),
        _ => None,
    }
}

pub(crate) fn equation_latex(equation: &XmlNode) -> Option<String> {
    let mut latex = String::new();
    write_sequence(equation, &mut latex)?;
    (!latex.trim().is_empty()).then_some(latex)
}

fn write_sequence(node: &XmlNode, out: &mut String) -> Option<()> {
    for item in node.children_elements().filter(|item| is_omml(item)) {
        write_atom(item, out)?;
        out.push(' ');
    }
    Some(())
}

fn write_group(node: &XmlNode, out: &mut String) -> Option<()> {
    out.push('{');
    write_sequence(node, out)?;
    out.push('}');
    Some(())
}

fn write_box(node: &XmlNode, out: &mut String) -> Option<()> {
    let inner = node.child("e")?;
    let text = inner.text_content();
    match (guide(node, "boxPr", "noBreak"), text.as_str()) {
        (Some("1"), "\u{205f}×\u{205f}") => out.push('×'),
        (Some("1"), ",\u{2009}") => out.push(','),
        _ if guide(node, "boxPr", "opEmu") == Some("1") => {
            let name = text.trim_matches('\u{2009}');
            if !balanced_braces(name) {
                return None;
            }
            write!(out, r"\operatorname{{{name}}}").ok()?;
        }
        _ => write_sequence(inner, out)?,
    }
    Some(())
}

fn write_atom(node: &XmlNode, out: &mut String) -> Option<()> {
    match node.local_name.as_str() {
        "r" => write_run(node, out)?,
        "box" => write_box(node, out)?,
        "f" => {
            if guide(node, "fPr", "type").is_some_and(|kind| kind != "bar") {
                return None;
            }
            out.push_str(r"\frac");
            write_group(node.child("num")?, out)?;
            write_group(node.child("den")?, out)?;
        }
        "rad" => {
            if node
                .child("deg")
                .is_some_and(|deg| deg.children_elements().next().is_some())
            {
                return None;
            }
            out.push_str(r"\sqrt");
            write_group(node.child("e")?, out)?;
        }
        "sSub" | "sSup" | "sSubSup" => {
            write_group(node.child("e")?, out)?;
            write_scripts(node, out)?;
        }
        "nary" => {
            out.push_str(nary_command(guide(node, "naryPr", "chr").unwrap_or("∫"))?);
            write_scripts(node, out)?;
            let body = node.child("e")?;
            // Presentlib uses a zero-width space to stand in for an absent operand.
            if body.children_elements().next().is_some() && body.text_content() != "\u{200b}" {
                write_group(body, out)?;
            }
        }
        "d" => {
            let left = guide(node, "dPr", "begChr").unwrap_or("(");
            let right = guide(node, "dPr", "endChr").unwrap_or(")");
            let inner = node.child("e")?;
            if node.children_named("e").count() != 1 {
                return None;
            }
            if let Some(matrix) = inner.child("m").filter(|m| is_omml(m))
                && let Some(env) = matrix_environment(left, right)
            {
                write_matrix(matrix, env, out)?;
            } else {
                write!(out, r"\left{} ", delimiter(left)?).ok()?;
                write_sequence(inner, out)?;
                write!(out, r"\right{}", delimiter(right)?).ok()?;
            }
        }
        "m" => write_matrix(node, "matrix", out)?,
        "eqArr" => {
            out.push_str(r"\begin{aligned}");
            for (index, row) in node.children_named("e").enumerate() {
                if index > 0 {
                    out.push_str(r" \\ ");
                }
                write_aligned_row(row, out)?;
            }
            out.push_str(r"\end{aligned}");
        }
        "groupChr" => write_brace(node, out)?,
        "bar" if guide(node, "barPr", "pos") != Some("bot") => {
            out.push_str(r"\bar");
            write_group(node.child("e")?, out)?;
        }
        "limLow" | "limUpp" => write_limit(node, out)?,
        _ => return None,
    }
    Some(())
}

fn write_limit(node: &XmlNode, out: &mut String) -> Option<()> {
    let base = node.child("e")?;
    let limit = node.child("lim")?;
    let below = node.local_name == "limLow";
    let mut children = base.children_elements();
    if let Some(expr) = children.next().filter(|expr| expr.local_name == "groupChr")
        && children.next().is_none()
    {
        write_brace(expr, out)?;
        out.push(if below { '_' } else { '^' });
        write_group(limit, out)
    } else {
        out.push_str(if below { r"\underset" } else { r"\overset" });
        write_group(limit, out)?;
        write_group(base, out)
    }
}

fn guide<'a>(node: &'a XmlNode, props: &str, name: &str) -> Option<&'a str> {
    node.child(props)?.child(name)?.attr_local("val")
}

fn write_aligned_row(row: &XmlNode, out: &mut String) -> Option<()> {
    for item in row.children_elements().filter(|item| is_omml(item)) {
        if item.local_name == "r" {
            let text = item.child("t")?.text_content();
            let properties = || item.children_named("rPr");
            if text.contains('&') && !properties().any(|pr| pr.child("nor").is_some()) {
                // PowerPoint may merge the alignment tab with neighbouring math text.
                for (index, cell) in text.split('&').enumerate() {
                    if index != 0 {
                        out.push('&');
                    }
                    write_literal(cell, out);
                }
                continue;
            }
            if properties().any(|pr| pr.child("aln").is_some()) {
                out.push('&');
            }
        }
        write_atom(item, out)?;
        out.push(' ');
    }
    Some(())
}

fn write_literal(text: &str, out: &mut String) {
    for ch in text.chars() {
        if matches!(ch, '{' | '}' | '^' | '_' | '&' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
}

fn write_run(run: &XmlNode, out: &mut String) -> Option<()> {
    let text = run.child("t")?.text_content();
    let bold = run
        .children_named("rPr")
        .any(|props| matches!(props.attr_local("b"), Some("1" | "true")));
    if bold {
        out.push_str(r"\mathbf{");
    }
    let normal = run
        .children_named("rPr")
        .any(|props| props.child("nor").is_some());
    let upright = run
        .children_named("rPr")
        .any(|props| props.child("sty").and_then(|style| style.attr_local("val")) == Some("p"));
    let relation = match text.as_str() {
        " − " => Some("-"),
        " = " | " + " | " < " | " > " | " ≤ " | " ≥ " | " ≠ " | " ∧ " | " ∨ " => {
            Some(text.trim())
        }
        _ => None,
    };
    if let Some(relation) = relation.filter(|_| normal && !bold) {
        // These tokens end a trailing operand in the Presentlib LaTeX parser.
        out.push_str(relation);
    } else if upright
        && text
            .chars()
            .all(|ch| matches!(ch, '\u{2009}' | '\u{205f}' | '\u{2004}' | '\u{2003}'))
    {
        for ch in text.chars() {
            out.push_str(match ch {
                '\u{2009}' => r"\,",
                '\u{205f}' => r"\:",
                '\u{2004}' => r"\;",
                _ => r"\quad ",
            });
        }
    } else if upright && text.chars().any(|ch| ch.is_alphabetic()) && balanced_braces(&text) {
        write!(out, r"\mathrm{{{text}}}").ok()?;
    } else if normal && balanced_braces(&text) {
        write!(out, r"\text{{{text}}}").ok()?;
    } else {
        write_literal(&text, out);
    }
    if bold {
        out.push('}');
    }
    Some(())
}

fn balanced_braces(text: &str) -> bool {
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '{' => depth += 1,
            '}' if depth == 0 => return false,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

fn write_scripts(node: &XmlNode, out: &mut String) -> Option<()> {
    for (name, marker) in [("sub", '_'), ("sup", '^')] {
        if let Some(part) = node.child(name)
            && part.children_elements().next().is_some()
        {
            out.push(marker);
            write_group(part, out)?;
        }
    }
    Some(())
}

fn nary_command(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "∑" => r"\sum",
        "∏" => r"\prod",
        "∫" => r"\int",
        _ => return None,
    })
}

fn delimiter(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let ch = chars.next().unwrap_or('.');
    if chars.next().is_some() || ch == '.' && !value.is_empty() {
        return None;
    }
    Some(if matches!(ch, '{' | '}' | '\\') {
        format!("\\{ch}")
    } else {
        ch.to_string()
    })
}

fn matrix_environment(left: &str, right: &str) -> Option<&'static str> {
    Some(match (left, right) {
        ("{", "") => "cases",
        ("(", ")") => "pmatrix",
        ("[", "]") => "bmatrix",
        ("|", "|") => "vmatrix",
        ("‖", "‖") => "Vmatrix",
        _ => return None,
    })
}

fn write_matrix(matrix: &XmlNode, env: &str, out: &mut String) -> Option<()> {
    write!(out, r"\begin{{{env}}}").ok()?;
    for (row_index, row) in matrix.children_named("mr").enumerate() {
        if row_index > 0 {
            out.push_str(r" \\ ");
        }
        for (col, cell) in row.children_named("e").enumerate() {
            if col > 0 {
                out.push_str(" & ");
            }
            write_sequence(cell, out)?;
        }
    }
    write!(out, r"\end{{{env}}}").ok()
}

fn write_brace(node: &XmlNode, out: &mut String) -> Option<()> {
    out.push_str(match guide(node, "groupChrPr", "chr")? {
        "⏟" => r"\underbrace",
        "⏞" => r"\overbrace",
        _ => return None,
    });
    write_group(node.child("e")?, out)
}
