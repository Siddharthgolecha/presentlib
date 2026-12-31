//! Versioned JSON boundary. Native handles stay in the Rust session.
use super::{
    Presentation,
    diag::Diagnostic,
    session::{MAX_FILES, MAX_SOURCE_BYTES, Request, Session},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CompileRequest {
    pub version: u32,
    #[serde(default)]
    pub require: Vec<String>,
    #[serde(default)]
    pub strict: bool,
    pub input: Input,
    #[serde(default)]
    pub assets: BTreeMap<String, String>,
    #[serde(default)]
    pub outputs: Vec<Output>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Input {
    Document {
        document: Presentation,
    },
    Source {
        entry: String,
        files: BTreeMap<String, String>,
    },
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Output {
    Pptx,
    Svg,
    Layout,
    Lint,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CompileResult {
    pub version: u32,
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub slide_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pptx_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svgs: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<super::session::Inspection>,
}

fn invalid(message: impl Into<String>) -> Vec<Diagnostic> {
    vec![Diagnostic::error("invalid-request", message)]
}

impl CompileRequest {
    pub fn export(self, session: &mut Session) -> Result<CompileResult, Vec<Diagnostic>> {
        if self.version != super::SCHEMA_VERSION {
            return Err(invalid("Expected SDK request version 1"));
        }
        if let Some(feature) = self
            .require
            .iter()
            .find(|s| !super::capabilities().contains(&s.as_str()))
        {
            return Err(vec![Diagnostic::error(
                "unsupported-capability",
                format!("Unsupported capability: {feature}"),
            )]);
        }
        if self.outputs.len() > 4 || self.require.len() > MAX_FILES {
            return Err(invalid("Too many outputs or capabilities"));
        }
        if self.assets.len() > MAX_FILES {
            return Err(invalid("Too many virtual assets"));
        }
        for (path, encoded) in self.assets {
            if presentlib_ir::normalize_asset_path(&path).as_deref() != Some(&path)
                || path.contains(':')
            {
                return Err(invalid("Assets require canonical virtual paths"));
            }
            let data = STANDARD
                .decode(encoded)
                .map_err(|_| invalid(format!("Invalid base64 asset {path}")))?;
            session.add_asset(&path, data).map_err(invalid)?;
        }
        let mut compiled = match self.input {
            Input::Document { document } => {
                if let Some(template) = &document.template
                    && !session.asset_paths().contains(template)
                {
                    return Err(vec![Diagnostic::error(
                        "missing-asset",
                        format!("Missing template {template}"),
                    )]);
                }
                document.compile(session, self.strict)?
            }
            Input::Source { entry, files } => {
                let paths = session.asset_paths();
                if entry.is_empty()
                    || files.keys().any(|path| {
                        presentlib_ir::normalize_asset_path(path).as_deref() != Some(path)
                            || path.contains(':')
                            || paths.contains(path)
                    })
                {
                    return Err(invalid(
                        "Expected canonical source paths distinct from assets",
                    ));
                }
                if files.values().map(String::len).sum::<usize>() > MAX_SOURCE_BYTES {
                    return Err(vec![Diagnostic::error(
                        "limit-exceeded",
                        "Project exceeds source limit",
                    )]);
                }
                session.prepare(
                    &Request {
                        entry,
                        files,
                        show_boxes: false,
                    },
                    self.strict,
                )?
            }
        };
        let mut result = CompileResult {
            version: 1,
            ok: true,
            diagnostics: compiled.diagnostics().to_vec(),
            slide_count: compiled.slide_count(),
            ..Default::default()
        };
        if self.outputs.contains(&Output::Layout) {
            result.layout = Some(compiled.inspection());
        }
        if self.outputs.contains(&Output::Svg) {
            result.svgs = Some(compiled.svgs()?);
        }
        if self.outputs.is_empty() || self.outputs.contains(&Output::Pptx) {
            result.pptx_base64 = Some(STANDARD.encode(compiled.pptx_bytes()?));
        }
        Ok(result)
    }
}

/// Each wire request owns its resources. A failed export discards every partial output.
pub fn compile_json(json: &str) -> String {
    let result = if json.len() > MAX_SOURCE_BYTES * 6 {
        Err(vec![Diagnostic::error(
            "limit-exceeded",
            "Encoded request exceeds limit",
        )])
    } else {
        serde_json::from_str::<CompileRequest>(json)
            .map_err(|e| invalid(e.to_string()))
            .and_then(|request| request.export(&mut Session::default()))
    };
    let report = result.unwrap_or_else(|mut diagnostics| {
        super::diag::sort(&mut diagnostics);
        CompileResult {
            version: 1,
            diagnostics,
            ..Default::default()
        }
    });
    serde_json::to_string(&report).expect("JSON-compatible SDK report")
}
