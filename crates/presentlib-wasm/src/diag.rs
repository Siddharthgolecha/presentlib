//! Structured compiler diagnostics for the browser host.
//!
//! Every failure the playground can foresee becomes a [`Diagnostic`] with a stable kebab-case
//! `code`, so the UI can group and link them without parsing prose. Codes:
//!
//! | code | meaning |
//! | --- | --- |
//! | `html-parse` | malformed markup (line/column) |
//! | `css-parse` | invalid stylesheet or style attribute |
//! | `missing-asset` | image, stylesheet, include, media or template not in the project |
//! | `invalid-template` | malformed or unsafe uploaded corporate template |
//! | `missing-font` | a requested family is substituted by a bundled one |
//! | `unsupported-script` | `<script>`, `p-for`, `p-if`, `{{ }}`, `<component>` (no script engine) |
//! | `unsupported-feature` | other constructs the browser build cannot honour |
//! | `layout-overflow` | text or content does not fit its box |
//! | `invalid-dimension` | zero, negative, NaN or absurd slide size |
//! | `limit-exceeded` | a resource limit (source size, slides, nodes, assets) |
//! | `layout` | any other layout warning or error |
//! | `internal-panic` | a Rust panic was caught (native only; on wasm a panic traps) |

use presentlib_ir::{Diagnostic as CoreDiagnostic, DiagnosticLevel};
use presentlib_parse::{ParseError, TemplateError};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// One diagnostic in the shape of `playground/src/sdk/types.ts`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub slide: Option<usize>,
    pub node_id: Option<String>,
}

impl Diagnostic {
    pub fn new(severity: Severity, code: &str, message: impl Into<String>) -> Self {
        Self {
            severity,
            code: code.to_string(),
            message: message.into(),
            file: None,
            line: None,
            column: None,
            slide: None,
            node_id: None,
        }
    }

    pub fn error(code: &str, message: impl Into<String>) -> Self {
        Self::new(Severity::Error, code, message)
    }

    pub fn warning(code: &str, message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, code, message)
    }

    pub fn at(mut self, file: &str, line: usize, column: usize) -> Self {
        self.file = Some(file.to_string());
        self.line = (line > 0).then_some(line);
        self.column = (column > 0).then_some(column);
        self
    }

    pub fn in_file(mut self, file: &str) -> Self {
        self.file = Some(file.to_string());
        self
    }
}

/// Errors first, then warnings, then info; stable within a severity.
pub fn sort(diagnostics: &mut [Diagnostic]) {
    diagnostics.sort_by_key(|d| d.severity);
}

/// Map a parser failure to a diagnostic. `entry` is the project path of the main file.
pub fn from_parse_error(error: &ParseError, entry: &str) -> Diagnostic {
    match error {
        ParseError::Html { line, col, message } => {
            if message.contains("nesting") || message.contains("depth") {
                Diagnostic::error("limit-exceeded", message.clone()).at(entry, *line, *col)
            } else {
                Diagnostic::error("html-parse", message.clone()).at(entry, *line, *col)
            }
        }
        ParseError::ProjectTemplate {
            path,
            line,
            col,
            source,
        } => {
            let code = match source {
                TemplateError::Io { source, .. }
                    if source.kind() == std::io::ErrorKind::NotFound =>
                {
                    "missing-asset"
                }
                _ => "invalid-template",
            };
            Diagnostic::error(code, format!("template '{path}': {source}")).at(entry, *line, *col)
        }
        ParseError::Css(message) => Diagnostic::error("css-parse", message.clone()).in_file(entry),
        ParseError::Io { path, .. } => Diagnostic::error(
            "missing-asset",
            format!("'{path}' is not in the project (add the file, or check the path)"),
        )
        .in_file(entry),
        ParseError::InFile { path, source } => {
            let mut inner = from_parse_error(source, path);
            inner.file = Some(path.clone());
            inner
        }
        other => Diagnostic::error("html-parse", other.to_string()).in_file(entry),
    }
}

/// Font substitutions are informational in both WASM diagnostic formats.
pub(crate) fn core_level(diagnostic: &CoreDiagnostic) -> DiagnosticLevel {
    if diagnostic.level == DiagnosticLevel::Warning
        && diagnostic.message.starts_with("missing-font:")
    {
        DiagnosticLevel::Advisory
    } else {
        diagnostic.level
    }
}

/// Map a layout diagnostic. The message prefix is the contract for `missing-font:` and
/// `missing-asset:`; other codes are inferred from stable phrases.
pub fn from_core(diagnostic: &CoreDiagnostic, entry: &str) -> Diagnostic {
    let message = diagnostic.message.as_str();
    let (code, text) = if let Some(rest) = message.strip_prefix("missing-font:") {
        ("missing-font", rest.trim())
    } else if let Some(rest) = message.strip_prefix("missing-asset:") {
        ("missing-asset", rest.trim())
    } else if message == "CSS cascade work limit exceeded" {
        ("limit-exceeded", message)
    } else if message.contains("overflows") {
        ("layout-overflow", message)
    } else if message.contains("unrecognized LaTeX command") {
        ("math-command", message)
    } else if message.contains("invalid") && message.contains("size") {
        ("invalid-dimension", message)
    } else {
        ("layout", message)
    };
    // A substituted font is an intended fallback, not a defect: the bundled stand-ins are
    // metric-compatible, so it is information rather than a warning.
    let severity = match core_level(diagnostic) {
        DiagnosticLevel::Error => Severity::Error,
        DiagnosticLevel::Warning => Severity::Warning,
        DiagnosticLevel::Advisory => Severity::Info,
    };
    let mut out = Diagnostic::new(severity, code, text).in_file(entry);
    if let Some(span) = diagnostic.span {
        out.line = Some(span.line);
        out.column = Some(span.col);
    }
    out.slide = diagnostic.slide;
    out.node_id.clone_from(&diagnostic.node_id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::SourceSpan;

    #[test]
    fn maps_prefixes_and_spans() {
        let core = CoreDiagnostic {
            level: DiagnosticLevel::Warning,
            slide: Some(2),
            node_id: Some("n1".into()),
            span: Some(SourceSpan { line: 4, col: 9 }),
            message: "missing-asset: image 'a.png' could not be read: nope".into(),
        };
        let d = from_core(&core, "deck.html");
        assert_eq!(d.code, "missing-asset");
        assert_eq!((d.line, d.column, d.slide), (Some(4), Some(9), Some(2)));
        assert_eq!(d.severity, Severity::Warning);
        assert!(!d.message.starts_with("missing-asset"));
    }

    #[test]
    fn errors_sort_first() {
        let mut list = vec![
            Diagnostic::warning("layout", "w"),
            Diagnostic::error("html-parse", "e"),
        ];
        sort(&mut list);
        assert_eq!(list[0].severity, Severity::Error);
    }
}
