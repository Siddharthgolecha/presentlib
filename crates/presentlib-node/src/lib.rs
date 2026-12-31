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
