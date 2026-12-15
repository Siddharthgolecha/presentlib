//! Diagnostics reported while laying out one slide, and the static content checks
//! (unrecognised LaTeX commands in math content).

use presentlib_ir::{Diagnostic, DiagnosticLevel, Node, NodeKind, RichSpan};

/// Diagnostics attributed to nodes of one slide; `slide_idx` is zero-based.
pub(crate) struct SlideDiagnostics<'a> {
    slide_idx: usize,
    sink: &'a mut Vec<Diagnostic>,
}

impl<'a> SlideDiagnostics<'a> {
    pub(crate) fn new(slide_idx: usize, sink: &'a mut Vec<Diagnostic>) -> Self {
        Self { slide_idx, sink }
    }

    pub(crate) fn report(
        &mut self,
        level: DiagnosticLevel,
        node: &Node,
        message: impl Into<String>,
    ) {
        self.sink.push(Diagnostic {
            level,
            slide: Some(self.slide_idx + 1),
            node_id: node.id.clone(),
            span: node.span,
            message: message.into(),
        });
    }

    pub(crate) fn warn(&mut self, node: &Node, message: impl Into<String>) {
        self.report(DiagnosticLevel::Warning, node, message);
    }

    pub(crate) fn advisory(&mut self, node: &Node, message: impl Into<String>) {
        self.report(DiagnosticLevel::Advisory, node, message);
    }
}

fn check_latex_cmds(latex: &str, node: &Node, diag: &mut SlideDiagnostics<'_>) {
    let unknowns = match presentlib_math::parse_latex_checked(latex) {
        Ok((_, unknowns)) => unknowns,
        Err(message) => {
            diag.report(DiagnosticLevel::Error, node, message);
            return;
        }
    };
    for cmd in unknowns {
        diag.warn(
            node,
            format!("unrecognized LaTeX command '\\{cmd}' in <{}>", node.tag),
        );
    }
}

fn collect_math_diagnostics_bullets(
    items: &[presentlib_ir::BulletItem],
    node: &Node,
    diag: &mut SlideDiagnostics<'_>,
) {
    for item in items {
        check_spans(&item.spans, node, diag);
        collect_math_diagnostics_bullets(&item.children, node, diag);
    }
}

fn check_spans(spans: &[RichSpan], node: &Node, diag: &mut SlideDiagnostics<'_>) {
    for sp in spans {
        if let Some(latex) = &sp.math {
            check_latex_cmds(latex, node, diag);
        }
    }
}

/// Warn on unrecognised LaTeX commands in `<math>` and inline `<m>` spans of `node`.
pub(crate) fn collect_math_diagnostics(node: &Node, diag: &mut SlideDiagnostics<'_>) {
    match &node.kind {
        NodeKind::Math { latex } => check_latex_cmds(latex, node, diag),
        NodeKind::Bullets { items, .. } => {
            collect_math_diagnostics_bullets(items, node, diag);
        }
        NodeKind::Text { paragraphs, .. }
        | NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => {
            for p in paragraphs {
                check_spans(p, node, diag);
            }
        }
        NodeKind::Table { rows, .. } => {
            for cell in rows.iter().flatten() {
                check_spans(&cell.spans, node, diag);
            }
        }
        _ => {}
    }
}
