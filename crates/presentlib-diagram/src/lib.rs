//! Pure-Rust Mermaid flowchart and sequence diagram compiler.
//!
//! Compiles a Mermaid subset (`flowchart`/`graph` and `sequenceDiagram`) into positioned
//! native `Shape`, `Box`, and `Connector` primitives themed with the active `Theme`.

mod flowchart;
mod layout;
mod sequence;

use presentlib_ir::{ArrowHead, Color, ConnectorRoute, ConnectorRouting, ShapeKind, Theme};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DiagramError {
    #[error("empty diagram source")]
    Empty,
    #[error("unsupported or unrecognized diagram header: '{0}'")]
    UnsupportedHeader(String),
    #[error("diagram exceeds {0} limit")]
    LimitExceeded(&'static str),
}

#[derive(Debug, Clone)]
pub enum DiagramElementKind {
    Box,
    Shape {
        shape: ShapeKind,
        label: Option<String>,
        bold: bool,
    },
    Connector {
        routing: ConnectorRouting,
        arrow: ArrowHead,
        label: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct DiagramElement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub kind: DiagramElementKind,
    pub bg: Option<Color>,
    pub border: Option<Color>,
    pub border_width: f32,
    pub dashed: bool,
    pub text_color: Color,
    pub font_size: f32,
    pub connector_points: Option<(f32, f32, f32, f32)>,
    /// Multi-point path for a connector; `connector_points` holds its first and last point.
    pub connector_route: Option<ConnectorRoute>,
}

/// `s` without the leading ASCII `prefix`, matched case-insensitively.
pub(crate) fn strip_prefix_ignore_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

/// Compile Mermaid source text into positioned native elements fitting `(width_pt, height_pt)`.
pub fn compile_diagram(
    source: &str,
    width_pt: f32,
    height_pt: f32,
    theme: &Theme,
) -> Result<Vec<DiagramElement>, DiagramError> {
    compile_diagram_with_warnings(source, width_pt, height_pt, theme, |_| {})
}

/// Compile a diagram and report unsupported syntax that can be skipped.
pub fn compile_diagram_with_warnings(
    source: &str,
    width_pt: f32,
    height_pt: f32,
    theme: &Theme,
    mut warn: impl FnMut(String),
) -> Result<Vec<DiagramElement>, DiagramError> {
    if source.len() as u64 > presentlib_ir::security::limits().diagram_source_bytes {
        return Err(DiagramError::LimitExceeded("source byte"));
    }
    let width_pt = if width_pt.is_finite() {
        width_pt.clamp(1.0, 10_000.0)
    } else {
        640.0
    };
    let height_pt = if height_pt.is_finite() {
        height_pt.clamp(1.0, 10_000.0)
    } else {
        360.0
    };
    let lines: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("%%"))
        .collect();
    let Some(first) = lines.first() else {
        return Err(DiagramError::Empty);
    };
    let lower = first.to_ascii_lowercase();
    if lower.starts_with("flowchart") || lower.starts_with("graph") {
        let graph = flowchart::parse_flowchart(&lines, &mut warn)?;
        layout::layout_flowchart(&graph, width_pt, height_pt, theme)
    } else if lower.starts_with("sequencediagram") {
        let seq = sequence::parse_sequence(&lines, &mut warn)?;
        Ok(sequence::layout_sequence(&seq, width_pt, height_pt, theme))
    } else {
        Err(DiagramError::UnsupportedHeader((*first).to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_flowchart_td_with_subgraph_and_cycle() {
        let src = r#"
        flowchart TD
          subgraph Backend
            A[API Gateway] --> B{Auth Valid?}
            B -->|Yes| C[(Database)]
          end
          B -->|No| D([Error 401])
          C -.->|Retry| A
          style C fill:#0F62FE,color:#FFFFFF
        "#;
        let elems = compile_diagram(src, 560.0, 260.0, &Theme::default_theme()).unwrap();
        assert!(!elems.is_empty());
        assert!(elems.iter().any(|e| matches!(
            &e.kind,
            DiagramElementKind::Shape { shape: ShapeKind::Diamond, label: Some(l), .. } if l == "Auth Valid?"
        )));
        assert!(elems.iter().any(|e| matches!(
            &e.kind,
            DiagramElementKind::Connector { label: Some(l), .. } if l == "Yes"
        )));
        for e in &elems {
            assert!(e.x >= -0.5 && e.y >= -0.5);
            assert!(e.x + e.width <= 560.5 && e.y + e.height <= 260.5);
        }
    }

    #[test]
    fn compiles_flowchart_lr_chained_edges() {
        let src = r#"
        flowchart LR
          A[Ingest] --> B(Transform) ==> C((Store))
        "#;
        let elems = compile_diagram(src, 520.0, 180.0, &Theme::plex()).unwrap();
        let shapes: Vec<_> = elems
            .iter()
            .filter(|e| matches!(e.kind, DiagramElementKind::Shape { .. }))
            .collect();
        assert_eq!(shapes.len(), 3);
        assert!(shapes[0].x < shapes[1].x && shapes[1].x < shapes[2].x);
    }

    #[test]
    fn compiles_sequence_diagram_with_notes_and_activations() {
        let src = r#"
        sequenceDiagram
          participant U as User
          participant S as Server
          U->>+S: POST /login
          Note right of S: Verify JWT
          S-->>-U: 200 OK
        "#;
        let elems = compile_diagram(src, 560.0, 240.0, &Theme::default_theme()).unwrap();
        let message = elems
            .iter()
            .find(|e| {
                matches!(
                    &e.kind,
                    DiagramElementKind::Connector {
                        arrow: ArrowHead::End,
                        ..
                    }
                )
            })
            .unwrap();
        let label = elems
            .iter()
            .find(|e| {
                matches!(
                    &e.kind,
                    DiagramElementKind::Shape { label: Some(l), .. } if l == "POST /login"
                )
            })
            .unwrap();
        assert!(label.y + label.height < message.y);
        assert!(elems.iter().any(|e| matches!(
            &e.kind,
            DiagramElementKind::Shape { label: Some(l), .. } if l == "Verify JWT"
        )));
    }

    #[test]
    fn enforces_node_edge_and_dummy_limits_without_stack_overflow() {
        let theme = Theme::default_theme();

        // 1. Deep linear chain exercising iterative DFS without stack overflow and node cap
        let mut chain = String::from("flowchart TD\n");
        for i in 0..500 {
            chain.push_str(&format!("N{i}-->N{}\n", i + 1));
        }
        assert!(compile_diagram(&chain, 640.0, 360.0, &theme).is_ok());

        for i in 500..600 {
            chain.push_str(&format!("N{i}-->N{}\n", i + 1));
        }
        assert!(matches!(
            compile_diagram(&chain, 640.0, 360.0, &theme),
            Err(DiagramError::LimitExceeded("node"))
        ));

        // 2. Cartesian edge amplification hits edge cap
        let lhs: Vec<String> = (0..50).map(|i| format!("A{i}")).collect();
        let rhs: Vec<String> = (0..50).map(|i| format!("B{i}")).collect();
        let cartesian = format!(
            "flowchart TD\n{} --> {}\n",
            lhs.join(" & "),
            rhs.join(" & ")
        );
        assert!(matches!(
            compile_diagram(&cartesian, 640.0, 360.0, &theme),
            Err(DiagramError::LimitExceeded("edge"))
        ));
    }
}
