//! Python bindings (`presentlib_rs`) via PyO3 + maturin.

use std::path::Path;

use presentlib_ir::security::{CompileOptions, SecurityPolicy};
use presentlib_ir::{Deck, DiagnosticLevel};
use presentlib_layout::{LayoutDeck, LayoutOptions, resolve_deck_layout};
use presentlib_parse::{
    native_host_options, parse_deck_file_with_options, parse_deck_str_with_options,
};
use presentlib_pptx::{render_pptx_bytes, write_pptx_file};
use presentlib_svg::{DEFAULT_PREVIEW_BYTE_LIMIT, SvgOptions, render_deck_svgs_bounded};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn layout_with_assets(deck: &Deck, base_dir: Option<&Path>) -> LayoutDeck {
    resolve_deck_layout(
        deck,
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    )
}

fn layout_from_html(html: &str, base: Option<&Path>) -> PyResult<LayoutDeck> {
    let deck = parse_deck_str_with_options(html, base, &native_host_options(None))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let laid = layout_with_assets(&deck, base);
    reject_layout_errors(&laid.diagnostics)?;
    Ok(laid)
}

fn format_warnings(diags: &[presentlib_ir::Diagnostic]) -> Vec<String> {
    diags
        .iter()
        .map(|d| match (d.slide, d.span) {
            (Some(s), Some(span)) => {
                format!("[slide {s} ({}:{})] {}", span.line, span.col, d.message)
            }
            (None, Some(span)) => format!("[{}:{}] {}", span.line, span.col, d.message),
            (Some(s), None) => format!("[slide {s}] {}", d.message),
            (None, None) => d.message.clone(),
        })
        .collect()
}

fn reject_layout_errors(diags: &[presentlib_ir::Diagnostic]) -> PyResult<()> {
    if let Some(error) = diags.iter().find(|d| d.level == DiagnosticLevel::Error) {
        return Err(PyValueError::new_err(error.message.clone()));
    }
    Ok(())
}

/// Fail with the formatted warnings when `strict` is set and any diagnostic is not advisory.
fn reject_strict_warnings(
    diags: &[presentlib_ir::Diagnostic],
    warnings: &[String],
    strict: bool,
) -> PyResult<()> {
    if strict && diags.iter().any(|d| d.level != DiagnosticLevel::Advisory) {
        return Err(PyValueError::new_err(format!(
            "strict layout check failed:\n{}",
            warnings.join("\n")
        )));
    }
    Ok(())
}

/// Compile an `.html` slide deck on disk to a native `.pptx` file.
#[pyfunction]
#[pyo3(signature = (input_path, output_path, strict=false, *, security="trusted-local"))]
fn build_file(
    input_path: &str,
    output_path: &str,
    strict: bool,
    security: &str,
) -> PyResult<Vec<String>> {
    options(security)?.run(|| build_file_inner(input_path, output_path, strict))
}

fn build_file_inner(input_path: &str, output_path: &str, strict: bool) -> PyResult<Vec<String>> {
    let in_p = Path::new(input_path);
    let out_p = Path::new(output_path);
    let deck = parse_deck_file_with_options(in_p, &native_host_options(None))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let laid = layout_with_assets(&deck, in_p.parent());
    reject_layout_errors(&laid.diagnostics)?;
    let warnings = format_warnings(&laid.diagnostics);
    reject_strict_warnings(&laid.diagnostics, &warnings, strict)?;
    write_pptx_file(&laid, out_p, in_p.parent())
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(warnings)
}

/// Compile an HTML deck string directly into in-memory `.pptx` bytes.
#[pyfunction]
#[pyo3(signature = (html, base_dir=None, strict=false, *, security="trusted-local"))]
fn build_str(
    html: &str,
    base_dir: Option<&str>,
    strict: bool,
    security: &str,
) -> PyResult<Vec<u8>> {
    options(security)?.run(|| build_str_inner(html, base_dir, strict))
}

fn build_str_inner(html: &str, base_dir: Option<&str>, strict: bool) -> PyResult<Vec<u8>> {
    let base = base_dir.map(Path::new);
    let laid = layout_from_html(html, base)?;
    let warnings = format_warnings(&laid.diagnostics);
    reject_strict_warnings(&laid.diagnostics, &warnings, strict)?;
    render_pptx_bytes(&laid, base).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Render an HTML deck string into per-slide SVG strings.
#[pyfunction]
#[pyo3(signature = (html, base_dir=None, show_boxes=false, *, security="trusted-local"))]
fn render_svgs(
    html: &str,
    base_dir: Option<&str>,
    show_boxes: bool,
    security: &str,
) -> PyResult<Vec<String>> {
    options(security)?.run(|| render_svgs_inner(html, base_dir, show_boxes))
}

fn render_svgs_inner(
    html: &str,
    base_dir: Option<&str>,
    show_boxes: bool,
) -> PyResult<Vec<String>> {
    let base = base_dir.map(Path::new);
    let laid = layout_from_html(html, base)?;
    render_deck_svgs_bounded(
        &laid,
        SvgOptions {
            show_boxes,
            base_dir: base.map(Path::to_path_buf),
            ..SvgOptions::default()
        },
        DEFAULT_PREVIEW_BYTE_LIMIT,
    )
    .map_err(PyValueError::new_err)
}

/// Lint an `.html` slide deck and return layout diagnostics and CSS advisories.
#[pyfunction]
#[pyo3(signature = (input_path, *, security="trusted-local"))]
fn lint_file(input_path: &str, security: &str) -> PyResult<Vec<String>> {
    options(security)?.run(|| lint_file_inner(input_path))
}

fn lint_file_inner(input_path: &str) -> PyResult<Vec<String>> {
    let deck = parse_deck_file_with_options(Path::new(input_path), &native_host_options(None))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    let laid = layout_with_assets(&deck, Path::new(input_path).parent());
    Ok(format_warnings(&laid.diagnostics))
}

fn options(profile: &str) -> PyResult<CompileOptions> {
    let security = match profile {
        "trusted-local" => SecurityPolicy::trusted_local(),
        "restricted" => SecurityPolicy::restricted(),
        "untrusted" => SecurityPolicy::untrusted(),
        _ => {
            return Err(PyValueError::new_err(
                "security must be trusted-local, restricted, or untrusted",
            ));
        }
    };
    Ok(CompileOptions {
        security,
        ..CompileOptions::default()
    })
}

#[pyfunction]
fn build_document(json: &str) -> PyResult<Vec<u8>> {
    presentlib_sdk::build_document(json).map_err(PyValueError::new_err)
}

/// An ordered deck of version-one slide dictionaries.
#[pyclass(module = "presentlib_rs")]
struct Presentation {
    deck: presentlib_sdk::Presentation,
}

#[pymethods]
impl Presentation {
    #[new]
    fn new(title: String) -> Self {
        Self {
            deck: presentlib_sdk::Presentation::new(title),
        }
    }

    fn add_slide(&mut self, slide: &Bound<'_, pyo3::types::PyDict>) -> PyResult<()> {
        let json: String = slide
            .py()
            .import("json")?
            .call_method1("dumps", (slide,))?
            .extract()?;
        let parsed = presentlib_sdk::parse_slide(&json).map_err(PyValueError::new_err)?;
        self.deck.slides.push(parsed);
        Ok(())
    }

    #[pyo3(signature = (strict=false))]
    fn pptx_bytes(&self, py: Python<'_>, strict: bool) -> PyResult<Vec<u8>> {
        py.detach(|| {
            let mut session = presentlib_sdk::session::Session::new(None);
            let mut compiled = self
                .deck
                .compile(&mut session, strict)
                .map_err(|e| PyValueError::new_err(format!("{e:?}")))?;
            compiled
                .pptx_bytes()
                .map_err(|e| PyValueError::new_err(format!("{e:?}")))
        })
    }
}

#[pyfunction]
#[pyo3(signature = (json, strict=false))]
fn export_project(py: Python<'_>, json: &str, strict: bool) -> PyResult<Vec<u8>> {
    py.detach(|| presentlib_sdk::export_project(json, strict))
        .map_err(PyValueError::new_err)
}

#[pyfunction]
#[pyo3(signature = (json, strict=false))]
fn preview_project(py: Python<'_>, json: &str, strict: bool) -> PyResult<Vec<String>> {
    py.detach(|| presentlib_sdk::preview_project(json, strict))
        .map_err(PyValueError::new_err)
}

#[pymodule]
fn presentlib_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Presentation>()?;
    m.add_function(wrap_pyfunction!(export_project, m)?)?;
    m.add_function(wrap_pyfunction!(preview_project, m)?)?;
    m.add_function(wrap_pyfunction!(build_document, m)?)?;
    m.add_function(wrap_pyfunction!(build_file, m)?)?;
    m.add_function(wrap_pyfunction!(build_str, m)?)?;
    m.add_function(wrap_pyfunction!(render_svgs, m)?)?;
    m.add_function(wrap_pyfunction!(lint_file, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use super::build_str_inner;

    fn part(pptx: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(Cursor::new(pptx)).expect("zip");
        let mut xml = String::new();
        zip.by_name(name)
            .expect("part")
            .read_to_string(&mut xml)
            .expect("utf-8");
        xml
    }

    /// The Python bindings share the compiler, so a deck on a template comes out as it does
    /// from the CLI: inherited text writes no size, an explicit size is kept even when it
    /// equals the layout's, and theme tokens are theme references.
    #[test]
    fn a_templated_deck_follows_the_template_contract() {
        let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-support/templates");
        let html = r#"<deck template="fixture-rev1.potx" footers="template">
  <slide layout="Title Only"><h1 placeholder="title">Inherited</h1></slide>
  <slide layout="Title Only">
    <h1 placeholder="title" style="font-size: 28pt">Explicit</h1>
    <box x="48pt" y="120pt" width="200pt" height="60pt" style="background: accent1"></box>
  </slide>
</deck>"#;
        let pptx = build_str_inner(html, Some(fixtures), false).expect("builds");
        let inherited = part(&pptx, "ppt/slides/slide1.xml");
        assert!(inherited.contains("Inherited") && !inherited.contains("sz=\""));
        let explicit = part(&pptx, "ppt/slides/slide2.xml");
        assert!(explicit.contains("sz=\"2800\""), "{explicit}");
        assert!(
            explicit.contains("<a:schemeClr val=\"accent1\""),
            "{explicit}"
        );
        assert!(part(&pptx, "ppt/presentation.xml").contains("<p:defaultTextStyle>"));
    }
}
