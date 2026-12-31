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
