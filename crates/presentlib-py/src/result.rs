use presentlib_sdk::{CompileContext, SCHEMA_VERSION, Severity, contract};
use pyo3::{
    exceptions::{PyOSError, PyValueError},
    prelude::*,
    types::{PyBytes, PyTuple},
};
use std::collections::BTreeMap;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[pyclass(frozen, module = "presentlib_rs", get_all)]
#[derive(Clone)]
pub struct Diagnostic {
    severity: &'static str,
    code: String,
    message: String,
    file: Option<String>,
    line: Option<usize>,
    column: Option<usize>,
    slide: Option<usize>,
    node_id: Option<String>,
}

impl From<presentlib_sdk::Diagnostic> for Diagnostic {
    fn from(value: presentlib_sdk::Diagnostic) -> Self {
        Self {
            severity: match value.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            },
            code: value.code,
            message: value.message,
            file: value.file,
            line: value.line,
            column: value.column,
            slide: value.slide,
            node_id: value.node_id,
        }
    }
}

pub(crate) fn diagnostics(
    py: Python<'_>,
    values: Vec<presentlib_sdk::Diagnostic>,
) -> PyResult<Bound<'_, PyTuple>> {
    let items = values
        .into_iter()
        .map(|value| Py::new(py, Diagnostic::from(value)))
        .collect::<PyResult<Vec<_>>>()?;
    PyTuple::new(py, items)
}

/// An independently owned snapshot of one successful compile.
#[pyclass(frozen, module = "presentlib_rs")]
pub struct CompiledResult(contract::NativeResult);

#[pymethods]
impl CompiledResult {
    #[getter]
    fn ok(&self) -> bool {
        true
    }

    #[getter]
    fn version(&self) -> u32 {
        SCHEMA_VERSION
    }

    #[getter]
    fn slide_count(&self) -> usize {
        self.0.slide_count
    }

    #[getter]
    fn pptx<'py>(&self, py: Python<'py>) -> Option<Bound<'py, PyBytes>> {
        self.0.pptx.as_deref().map(|bytes| PyBytes::new(py, bytes))
    }

    #[getter]
    fn svgs<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0
            .svgs
            .as_ref()
            .map(|svgs| PyTuple::new(py, svgs.iter().map(String::as_str)))
            .transpose()
    }

    #[getter]
    fn diagnostics<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        diagnostics(py, self.0.diagnostics.clone())
    }

    #[getter]
    fn layout<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0
            .layout
            .as_ref()
            .map(|layout| {
                let json = serde_json::to_string(layout)
                    .map_err(|error| PyValueError::new_err(error.to_string()))?;
                py.import("json")?.call_method1("loads", (json,))
            })
            .transpose()
    }

    /// Save an exported PPTX atomically to a path, or write once to a caller-owned binary stream.
    fn save_pptx(&self, destination: &Bound<'_, PyAny>) -> PyResult<()> {
        let bytes = self
            .0
            .pptx
            .as_deref()
            .ok_or_else(|| PyValueError::new_err("PPTX was not requested"))?;
        let py = destination.py();
        if destination.is_instance_of::<pyo3::types::PyString>()
            || destination.hasattr("__fspath__")?
        {
            let path: PathBuf = destination.extract()?;
            return py.detach(|| save_path(&path, bytes)).map_err(PyErr::from);
        }
        let written: usize = destination
            .call_method1("write", (PyBytes::new(py, bytes),))?
            .extract()?;
        if written != bytes.len() {
            return Err(PyOSError::new_err(
                "Binary stream did not accept the complete PPTX",
            ));
        }
        Ok(())
    }
}

fn save_path(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|failure| failure.error)?;
    Ok(())
}

pub(crate) fn compile(
    py: Python<'_>,
    input: contract::Input,
    outputs: Option<Vec<String>>,
    strict: bool,
    assets: Option<BTreeMap<String, Vec<u8>>>,
) -> PyResult<CompiledResult> {
    let outputs = outputs.unwrap_or_else(|| vec!["pptx".into()]);
    if outputs.is_empty() || outputs.len() > 4 {
        return Err(PyValueError::new_err("Expected one to four outputs"));
    }
    let outputs = outputs
        .iter()
        .map(|output| match output.as_str() {
            "pptx" => Ok(contract::Output::Pptx),
            "svg" => Ok(contract::Output::Svg),
            "layout" => Ok(contract::Output::Layout),
            "lint" => Ok(contract::Output::Lint),
            _ => Err(PyValueError::new_err(format!("Unknown output: {output}"))),
        })
        .collect::<PyResult<Vec<_>>>()?;
    let assets = assets.unwrap_or_default();
    if assets.len() > presentlib_sdk::session::MAX_FILES {
        return Err(PyValueError::new_err("Too many virtual assets"));
    }
    py.detach(move || {
        let mut session = CompileContext::default();
        for (path, bytes) in assets {
            if presentlib_ir::normalize_asset_path(&path).as_deref() != Some(path.as_str())
                || path.contains(':')
            {
                return Err(PyValueError::new_err(
                    "Assets require canonical virtual paths",
                ));
            }
            session
                .add_asset(&path, bytes)
                .map_err(PyValueError::new_err)?;
        }
        contract::export_native(&mut session, input, strict, &outputs)
            .map(CompiledResult)
            .map_err(crate::sdk_error)
    })
}

#[pyfunction]
#[pyo3(signature = (entry, files, *, outputs=None, strict=false, assets=None))]
pub(crate) fn compile_source(
    py: Python<'_>,
    entry: String,
    files: BTreeMap<String, String>,
    outputs: Option<Vec<String>>,
    strict: bool,
    assets: Option<BTreeMap<String, Vec<u8>>>,
) -> PyResult<CompiledResult> {
    compile(
        py,
        contract::Input::Source { entry, files },
        outputs,
        strict,
        assets,
    )
}

#[pyfunction]
#[pyo3(signature = (document_json, *, outputs=None, strict=false, assets=None))]
pub(crate) fn compile_document(
    py: Python<'_>,
    document_json: &str,
    outputs: Option<Vec<String>>,
    strict: bool,
    assets: Option<BTreeMap<String, Vec<u8>>>,
) -> PyResult<CompiledResult> {
    let document = py
        .detach(|| presentlib_sdk::document_request(document_json))
        .map_err(|message| {
            crate::sdk_error(vec![presentlib_sdk::Diagnostic::error(
                "invalid-document",
                message,
            )])
        })?;
    compile(
        py,
        contract::Input::Document { document },
        outputs,
        strict,
        assets,
    )
}
