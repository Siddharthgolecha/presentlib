//! Static content diagnostics (unrecognised LaTeX commands in math content).

use presentlib_ir::{Diagnostic, DiagnosticLevel, Node, NodeKind, RichSpan};

fn check_latex_cmds(latex: &str, slide_idx: usize, node: &Node, diagnostics: &mut Vec<Diagnostic>) {
    let unknowns = match presentlib_math::parse_latex_checked(latex) {
        Ok((_, unknowns)) => unknowns,
        Err(message) => {
            diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Error,
                slide: Some(slide_idx + 1),
                node_id: node.id.clone(),
                span: node.span,
                message,
            });
            return;
        }
    };
    for cmd in unknowns {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(slide_idx + 1),
            node_id: node.id.clone(),
            span: node.span,
            message: format!("unrecognized LaTeX command '\\{cmd}' in <{}>", node.tag),
        });
    }
}

fn collect_math_diagnostics_bullets(
    items: &[presentlib_ir::BulletItem],
    slide_idx: usize,
    node: &Node,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for item in items {
        check_spans(&item.spans, slide_idx, node, diagnostics);
        collect_math_diagnostics_bullets(&item.children, slide_idx, node, diagnostics);
    }
}

fn check_spans(
    spans: &[RichSpan],
    slide_idx: usize,
    node: &Node,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for sp in spans {
        if let Some(latex) = &sp.math {
            check_latex_cmds(latex, slide_idx, node, diagnostics);
        }
    }
}

/// Warn on unrecognised LaTeX commands in `<math>` and inline `<m>` spans of `node`.
pub(crate) fn collect_math_diagnostics(
    node: &Node,
    slide_idx: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match &node.kind {
        NodeKind::Math { latex } => check_latex_cmds(latex, slide_idx, node, diagnostics),
        NodeKind::Bullets { items, .. } => {
            collect_math_diagnostics_bullets(items, slide_idx, node, diagnostics);
        }
        NodeKind::Text { paragraphs, .. }
        | NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => {
            for p in paragraphs {
                check_spans(p, slide_idx, node, diagnostics);
            }
        }
        NodeKind::Table { rows, .. } => {
            for cell in rows.iter().flatten() {
                check_spans(&cell.spans, slide_idx, node, diagnostics);
            }
        }
        _ => {}
    }
}
