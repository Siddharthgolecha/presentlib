use napi::bindgen_prelude::Buffer;
use napi_derive::napi;

#[napi]
pub fn build_document(json: String) -> napi::Result<Buffer> {
    presentlib_sdk::build_document(&json)
        .map(Buffer::from)
        .map_err(napi::Error::from_reason)
}

#[napi]
pub fn export_project(json: String, strict: Option<bool>) -> napi::Result<Buffer> {
    presentlib_sdk::export_project(&json, strict.unwrap_or_default())
        .map(Buffer::from)
        .map_err(napi::Error::from_reason)
}

#[napi]
pub fn preview_project(json: String, strict: Option<bool>) -> napi::Result<Vec<String>> {
    presentlib_sdk::preview_project(&json, strict.unwrap_or_default())
        .map_err(napi::Error::from_reason)
}

#[napi]
pub fn compile_request(json: String) -> String {
    presentlib_sdk::contract::compile_json(&json)
}

pub struct CompileJob(String);

impl napi::Task for CompileJob {
    type Output = String;
    type JsValue = String;
    fn compute(&mut self) -> napi::Result<String> {
        Ok(compile_request(std::mem::take(&mut self.0)))
    }
    fn resolve(&mut self, _: napi::Env, output: String) -> napi::Result<String> {
        Ok(output)
    }
}

#[napi]
pub fn compile_async(json: String) -> napi::bindgen_prelude::AsyncTask<CompileJob> {
    napi::bindgen_prelude::AsyncTask::new(CompileJob(json))
}

#[napi]
pub fn sdk_info() -> String {
    presentlib_sdk::build_info()
}

use presentlib_sdk::{
    CompileContext, Diagnostic,
    contract::{CompileRequest, CompileResult},
    session::{MAX_FILES, MAX_SOURCE_BYTES},
};
use std::collections::BTreeMap;

#[napi(object)]
pub struct BinaryReport {
    pub metadata: String,
    pub pptx: Option<Buffer>,
}

pub struct BinaryJob {
    json: String,
    assets: BTreeMap<String, Vec<u8>>,
}

impl napi::Task for BinaryJob {
    type Output = (String, Option<Vec<u8>>);
    type JsValue = BinaryReport;

    fn compute(&mut self) -> napi::Result<Self::Output> {
        let request = serde_json::from_str::<CompileRequest>(&self.json)
            .map_err(|e| vec![Diagnostic::error("invalid-request", e.to_string())]);
        let result = request.and_then(|request| {
            request.export_with_assets(
                &mut CompileContext::default(),
                std::mem::take(&mut self.assets),
            )
        });
        let (report, pptx) = match result {
            Ok(result) => (
                CompileResult {
                    version: 1,
                    ok: true,
                    diagnostics: result.diagnostics,
                    slide_count: result.slide_count,
                    layout: result.layout,
                    svgs: result.svgs,
                    pptx_base64: None,
                },
                result.pptx,
            ),
            Err(mut diagnostics) => {
                presentlib_sdk::diag::sort(&mut diagnostics);
                (
                    CompileResult {
                        version: 1,
                        diagnostics,
                        ..Default::default()
                    },
                    None,
                )
            }
        };
        let metadata =
            serde_json::to_string(&report).map_err(|e| napi::Error::from_reason(e.to_string()))?;
        if metadata.len() + pptx.as_ref().map_or(0, Vec::len) > 128 * 1024 * 1024 {
            return Err(napi::Error::from_reason("Result exceeds transport limit"));
        }
        Ok((metadata, pptx))
    }

    fn resolve(
        &mut self,
        _: napi::Env,
        (metadata, pptx): Self::Output,
    ) -> napi::Result<BinaryReport> {
        Ok(BinaryReport {
            metadata,
            pptx: pptx.map(Buffer::from),
        })
    }
}

#[napi]
pub fn compile_binary(
    json: String,
    paths: Vec<String>,
    buffers: Vec<Buffer>,
) -> napi::Result<napi::bindgen_prelude::AsyncTask<BinaryJob>> {
    if json.len() > MAX_SOURCE_BYTES * 6
        || paths.len() != buffers.len()
        || paths.len() > MAX_FILES
        || paths.iter().map(String::len).sum::<usize>() > MAX_SOURCE_BYTES
        || buffers.iter().map(|b| b.len()).sum::<usize>() > 64 * 1024 * 1024
    {
        return Err(napi::Error::from_reason("Invalid binary request size"));
    }
    // Copy exact slices on the calling thread before any JS buffer can be detached.
    let assets: BTreeMap<_, _> = paths
        .into_iter()
        .zip(buffers.iter().map(|b| b.to_vec()))
        .collect();
    if assets.len() != buffers.len() {
        return Err(napi::Error::from_reason("Duplicate asset path"));
    }
    Ok(napi::bindgen_prelude::AsyncTask::new(BinaryJob {
        json,
        assets,
    }))
}
