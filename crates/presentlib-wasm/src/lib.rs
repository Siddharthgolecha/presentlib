//! WebAssembly bindings (`wasm-bindgen`) for the browser playground and `npx` usage.
//!
//! Two layers:
//!
//! * [`Compiler`], a stateful session. It builds the bundled-font database once, keeps uploaded
//!   assets and fonts, and answers JSON requests. It is what the playground worker uses.
//! * `compile_to_svgs`, `compile_to_pptx` and `lint_html`, the original one-shot functions. They
//!   now run on a lazily created shared session, so ordinary text no longer traps for lack of
//!   fonts. Their signatures are unchanged.
//!
//! All logic lives in [`session`] and [`diag`], which contain no `wasm_bindgen` types and are
//! tested natively. See `docs/playground-wasm.md` for the diagnostics codes, limits and the trap
//! model: on `wasm32-unknown-unknown` a Rust panic aborts the module (it cannot unwind), so the
//! host must treat a trap as fatal and recreate the module. Foreseeable failures never reach that
//! point; they are returned as diagnostics.

pub use presentlib_sdk::{diag, session};

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};

use presentlib_ir::ExpandedNode;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use diag::Diagnostic;
use session::{Clock, Request, Response, Session};

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

/// `performance.now()` in the browser; no timings natively.
fn clock() -> Clock {
    #[cfg(target_arch = "wasm32")]
    {
        Some(performance_now)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

thread_local! {
    static LAST_PANIC: RefCell<Option<String>> = const { RefCell::new(None) };
    static HOOK_INSTALLED: Cell<bool> = const { Cell::new(false) };
    static SHARED: RefCell<Option<Session>> = const { RefCell::new(None) };
}

/// Remember the panic message so the next response can report it.
fn install_panic_hook() {
    if HOOK_INSTALLED.with(|flag| flag.replace(true)) {
        return;
    }
    std::panic::set_hook(Box::new(|info| {
        let message = info.to_string();
        LAST_PANIC.with(|slot| *slot.borrow_mut() = Some(message));
    }));
}

/// Run `body`, turning a panic (possible natively; a trap on wasm) into an `internal-panic`
/// diagnostic where the platform allows it.
fn guarded<T>(body: impl FnOnce() -> T) -> Result<T, Box<Diagnostic>> {
    catch_unwind(AssertUnwindSafe(body)).map_err(|_| {
        let detail = LAST_PANIC
            .with(|slot| slot.borrow_mut().take())
            .unwrap_or_else(|| "unknown panic".to_string());
        Box::new(Diagnostic::error(
            "internal-panic",
            format!("the compiler hit an internal error: {detail}"),
        ))
    })
}

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|e| {
        format!(
            r#"{{"ok":false,"svgs":[],"diagnostics":[{{"severity":"error","code":"internal-panic","message":"could not serialise the response: {e}","file":null,"line":null,"column":null,"slide":null,"nodeId":null}}],"slideCount":0,"width":0,"height":0,"title":null,"timings":{{}},"fonts":{{"used":[],"substituted":[]}}}}"#
        )
    })
}

fn failure_response(diagnostics: Vec<Diagnostic>) -> Response {
    Response {
        ok: false,
        diagnostics,
        ..Response::default()
    }
}

const MAX_REQUEST_JSON_BYTES: usize = session::MAX_SOURCE_BYTES * 6;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CompilePayload {
    #[serde(flatten)]
    request: Request,
    expanded_markup: Option<Vec<ExpandedNode>>,
}

fn parse_request(json: &str) -> Result<CompilePayload, Box<Diagnostic>> {
    if json.len() > MAX_REQUEST_JSON_BYTES {
        return Err(Box::new(Diagnostic::error(
            "limit-exceeded",
            format!(
                "request JSON is {} bytes; the playground accepts at most {MAX_REQUEST_JSON_BYTES}",
                json.len()
            ),
        )));
    }
    serde_json::from_str(json).map_err(|e| {
        Box::new(Diagnostic::error(
            "invalid-request",
            format!("malformed compile request: {e}"),
        ))
    })
}

fn diagnostics_error(diagnostics: &[Diagnostic]) -> JsValue {
    JsValue::from_str(&to_json(&diagnostics))
}

/// A set of validated binary assets staged before replacing a compiler's project assets.
#[derive(Default)]
#[wasm_bindgen]
pub struct AssetBatch {
    assets: presentlib_ir::MemoryAssets,
}

#[wasm_bindgen]
impl AssetBatch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stage an asset subject to the same path and size limits as the active project.
    #[wasm_bindgen(js_name = addAsset)]
    pub fn add_asset(&mut self, path: &str, bytes: &[u8]) -> Result<(), JsValue> {
        self.assets
            .insert(path, bytes.to_vec())
            .map(|_| ())
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }
}

/// A compiler session: bundled fonts, uploaded assets and fonts, and the whole pipeline.
///
/// Create one per worker and reuse it; construction builds the font database, which is the
/// expensive part.
#[wasm_bindgen]
pub struct Compiler {
    session: Session,
}

#[wasm_bindgen]
impl Compiler {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Compiler {
        install_panic_hook();
        Compiler {
            session: Session::new(clock()),
        }
    }

    /// Crate version.
    pub fn version() -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// JSON `{version, commit, dirty, profile, target}` for the running module.
    #[wasm_bindgen(js_name = buildInfo)]
    pub fn build_info() -> String {
        #[derive(Serialize)]
        struct Info {
            version: &'static str,
            commit: &'static str,
            dirty: bool,
            profile: &'static str,
            target: &'static str,
            #[serde(rename = "debugHooks")]
            debug_hooks: bool,
        }
        to_json(&Info {
            version: env!("CARGO_PKG_VERSION"),
            commit: env!("PRESENTLIB_BUILD_COMMIT"),
            dirty: env!("PRESENTLIB_BUILD_DIRTY") == "true",
            profile: env!("PRESENTLIB_BUILD_PROFILE"),
            target: env!("PRESENTLIB_BUILD_TARGET"),
            debug_hooks: cfg!(feature = "debug-hooks"),
        })
    }

    /// Validate a `{path: text}` map without compiling: reports invalid paths and limits as JSON
    /// `{"ok", "files", "bytes", "diagnostics"}`.
    #[wasm_bindgen(js_name = setFiles)]
    pub fn set_files(&mut self, files_json: &str) -> String {
        #[derive(Serialize)]
        struct Ack {
            ok: bool,
            files: usize,
            bytes: usize,
            diagnostics: Vec<Diagnostic>,
        }
        if files_json.len() > MAX_REQUEST_JSON_BYTES {
            return to_json(&Ack {
                ok: false,
                files: 0,
                bytes: 0,
                diagnostics: vec![Diagnostic::error(
                    "limit-exceeded",
                    format!(
                        "file map JSON is {} bytes; the playground accepts at most {MAX_REQUEST_JSON_BYTES}",
                        files_json.len()
                    ),
                )],
            });
        }
        let request = match serde_json::from_str(files_json) {
            Ok(files) => Request {
                files,
                entry: String::new(),
                show_boxes: false,
            },
            Err(e) => {
                return to_json(&Ack {
                    ok: false,
                    files: 0,
                    bytes: 0,
                    diagnostics: vec![Diagnostic::error(
                        "invalid-request",
                        format!("malformed file map: {e}"),
                    )],
                });
            }
        };
        let bytes = request.files.values().map(String::len).sum();
        let diagnostics = Session::check_files(&request);
        to_json(&Ack {
            ok: diagnostics.is_empty(),
            files: request.files.len(),
            bytes,
            diagnostics,
        })
    }

    /// Register a binary asset (image, SVG, ...) at a project-relative path. Throws a string
    /// when the path is invalid or a limit would be exceeded.
    #[wasm_bindgen(js_name = addAsset)]
    pub fn add_asset(&mut self, path: &str, bytes: &[u8]) -> Result<(), JsValue> {
        self.session
            .add_asset(path, bytes.to_vec())
            .map(|_| ())
            .map_err(|e| JsValue::from_str(&e))
    }

    #[wasm_bindgen(js_name = removeAsset)]
    pub fn remove_asset(&mut self, path: &str) -> bool {
        self.session.remove_asset(path)
    }

    #[wasm_bindgen(js_name = clearAssets)]
    pub fn clear_assets(&mut self) {
        self.session.clear_assets();
    }

    #[wasm_bindgen(js_name = replaceAssets)]
    pub fn replace_assets(&mut self, batch: AssetBatch) {
        self.session.replace_assets(batch.assets);
    }

    /// Add a TrueType/OpenType font. Returns the faces it provides as JSON `FontInfo[]`; throws a
    /// string when the file is not a usable font.
    #[wasm_bindgen(js_name = addFont)]
    pub fn add_font(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
        self.session
            .add_font(bytes)
            .map(|faces| to_json(&faces))
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Every installed face as JSON `FontInfo[]`.
    pub fn fonts(&self) -> String {
        to_json(&self.session.fonts())
    }

    /// Compile a request to SVG slides. Always returns JSON and never throws for bad input.
    pub fn compile(&mut self, request_json: &str) -> String {
        let response = match parse_request(request_json) {
            Err(d) => failure_response(vec![*d]),
            Ok(payload) => guarded(|| {
                self.session
                    .compile_with_markup(&payload.request, payload.expanded_markup)
            })
            .unwrap_or_else(|d| failure_response(vec![*d])),
        };
        to_json(&response)
    }

    /// Prepare image-safe artwork for a slide in the last successful compile.
    #[wasm_bindgen(js_name = preparePlayback)]
    pub fn prepare_playback(
        &mut self,
        revision: u32,
        index: usize,
        mode_json: &str,
    ) -> Result<String, JsValue> {
        let mode =
            serde_json::from_str(mode_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        match guarded(|| self.session.prepare_playback(revision, index, mode)) {
            Ok(Ok(artwork)) => Ok(to_json(&artwork)),
            Ok(Err(error)) => Err(JsValue::from_str(&error)),
            Err(diagnostic) => Err(diagnostics_error(&[*diagnostic])),
        }
    }

    /// Compile a request to native editable `.pptx` bytes. On failure throws a string holding a
    /// JSON `Diagnostic[]`.
    #[wasm_bindgen(js_name = sdkInfo)]
    pub fn sdk_info(&self) -> String {
        presentlib_sdk::build_info()
    }

    /// Compile a versioned request using a fresh asset scope.
    #[wasm_bindgen(js_name = compileRequest)]
    pub fn compile_request(&self, json: &str) -> String {
        match guarded(|| presentlib_sdk::contract::compile_json(json)) {
            Ok(result) => result,
            Err(error) => to_json(&presentlib_sdk::contract::CompileResult {
                version: 1,
                diagnostics: vec![*error],
                ..Default::default()
            }),
        }
    }

    /// Export a directly authored document with the session assets.
    #[wasm_bindgen(js_name = compileDocument)]
    pub fn compile_document(&mut self, json: &str) -> Result<Vec<u8>, JsValue> {
        guarded(|| presentlib_sdk::render_document(&mut self.session, json, false))
            .map_err(|diagnostic| diagnostics_error(&[*diagnostic]))?
            .map_err(|errors| diagnostics_error(&errors))
    }

    /// Export a source project.
    #[wasm_bindgen(js_name = compilePptx)]
    pub fn compile_pptx(&mut self, request_json: &str) -> Result<Vec<u8>, JsValue> {
        let payload = parse_request(request_json).map_err(|d| diagnostics_error(&[*d]))?;
        match guarded(|| {
            self.session
                .compile_pptx_with_markup(&payload.request, payload.expanded_markup)
        }) {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(diagnostics)) => Err(diagnostics_error(&diagnostics)),
            Err(d) => Err(diagnostics_error(&[*d])),
        }
    }

    /// Slide geometry with source positions as JSON `Inspection`. On failure throws a string
    /// holding a JSON `Diagnostic[]`.
    pub fn inspect(&mut self, request_json: &str) -> Result<String, JsValue> {
        let payload = parse_request(request_json).map_err(|d| diagnostics_error(&[*d]))?;
        match guarded(|| {
            self.session
                .inspect_with_markup(&payload.request, payload.expanded_markup)
        }) {
            Ok(Ok(inspection)) => Ok(to_json(&inspection)),
            Ok(Err(diagnostics)) => Err(diagnostics_error(&diagnostics)),
            Err(d) => Err(diagnostics_error(&[*d])),
        }
    }

    /// Deliberately trap, so end-to-end tests can exercise crash recovery. Present only in the
    /// development playground build (`debug-hooks`); published packages must not enable it.
    #[cfg(feature = "debug-hooks")]
    #[wasm_bindgen(js_name = debugTrap)]
    pub fn debug_trap(&self) {
        std::process::abort();
    }
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

// ---- original one-shot exports ----------------------------------------------------------------

fn single_file(html: &str) -> Request {
    Request {
        entry: "deck.html".to_string(),
        files: [("deck.html".to_string(), html.to_string())].into(),
        show_boxes: false,
    }
}

fn with_shared<T>(body: impl FnOnce(&mut Session) -> T) -> T {
    install_panic_hook();
    SHARED.with(|slot| {
        let mut slot = slot.borrow_mut();
        body(slot.get_or_insert_with(|| Session::new(clock())))
    })
}

fn first_error(diagnostics: &[Diagnostic]) -> JsValue {
    let message = diagnostics
        .iter()
        .find(|d| d.severity == diag::Severity::Error)
        .or_else(|| diagnostics.first())
        .map_or_else(|| "compilation failed".to_string(), |d| d.message.clone());
    JsValue::from_str(&message)
}

/// Compile an HTML+CSS slide deck into a JSON array of per-slide SVG strings.
#[wasm_bindgen]
pub fn compile_to_svgs(html: &str, show_boxes: bool) -> Result<String, JsValue> {
    let mut request = single_file(html);
    request.show_boxes = show_boxes;
    let response = with_shared(|session| guarded(|| session.compile(&request)))
        .map_err(|d| first_error(&[*d]))?;
    if !response.ok {
        return Err(first_error(&response.diagnostics));
    }
    serde_json::to_string(&response.svgs).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Compile an HTML+CSS slide deck into native editable `.pptx` bytes (`Uint8Array` in JS).
#[wasm_bindgen]
pub fn compile_to_pptx(html: &str) -> Result<Vec<u8>, JsValue> {
    let request = single_file(html);
    match with_shared(|session| guarded(|| session.compile_pptx(&request))) {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(diagnostics)) => Err(first_error(&diagnostics)),
        Err(d) => Err(first_error(&[*d])),
    }
}

/// Lint an HTML+CSS slide deck and return JSON diagnostics (the layout engine's own shape:
/// `level`, `slide`, `node_id`, `span`, `message`).
#[wasm_bindgen]
pub fn lint_html(html: &str) -> Result<String, JsValue> {
    let request = single_file(html);
    match with_shared(|session| guarded(|| session.lint_core(&request))) {
        Ok(Ok(json)) => Ok(json),
        Ok(Err(diagnostics)) => Err(first_error(&diagnostics)),
        Err(d) => Err(first_error(&[*d])),
    }
}

fn session_with_assets(json: &str) -> Result<Session, JsValue> {
    if json.len() as u64 > presentlib_ir::security::ResourceLimits::untrusted().input_bytes {
        return Err(JsValue::from_str(
            "virtual asset manifest exceeds the input limit",
        ));
    }
    let assets: std::collections::BTreeMap<String, Vec<u8>> =
        serde_json::from_str(json).map_err(|error| JsValue::from_str(&error.to_string()))?;
    let mut session = Session::new(clock());
    for (path, bytes) in assets {
        session
            .add_asset(&path, bytes)
            .map_err(|error| JsValue::from_str(&error))?;
    }
    Ok(session)
}

/// Compile an SVG preview with project-relative assets supplied as a JSON byte map.
#[wasm_bindgen]
pub fn compile_to_svgs_with_assets(
    html: &str,
    show_boxes: bool,
    assets_json: &str,
) -> Result<String, JsValue> {
    install_panic_hook();
    let mut request = single_file(html);
    request.show_boxes = show_boxes;
    let mut session = session_with_assets(assets_json)?;
    let response = guarded(|| session.compile(&request)).map_err(|d| first_error(&[*d]))?;
    if !response.ok {
        return Err(first_error(&response.diagnostics));
    }
    serde_json::to_string(&response.svgs).map_err(|error| JsValue::from_str(&error.to_string()))
}

/// Compile a native PowerPoint deck with project-relative assets supplied as a JSON byte map.
#[wasm_bindgen]
pub fn compile_to_pptx_with_assets(html: &str, assets_json: &str) -> Result<Vec<u8>, JsValue> {
    install_panic_hook();
    let mut session = session_with_assets(assets_json)?;
    match guarded(|| session.compile_pptx(&single_file(html))) {
        Ok(Ok(bytes)) => Ok(bytes),
        Ok(Err(diagnostics)) => Err(first_error(&diagnostics)),
        Err(d) => Err(first_error(&[*d])),
    }
}

/// Lint HTML with project-relative assets supplied as a JSON byte map.
#[wasm_bindgen]
pub fn lint_html_with_assets(html: &str, assets_json: &str) -> Result<String, JsValue> {
    install_panic_hook();
    let mut session = session_with_assets(assets_json)?;
    match guarded(|| session.lint_core(&single_file(html))) {
        Ok(Ok(json)) => Ok(json),
        Ok(Err(diagnostics)) => Err(first_error(&diagnostics)),
        Err(d) => Err(first_error(&[*d])),
    }
}

#[cfg(test)]
mod tests;
