//! WebAssembly bindings (`wasm-bindgen`) for browser playgrounds and `npx` usage.

use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};
use presentlib_layout::{LayoutDeck, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};
use std::collections::BTreeMap;
use std::path::PathBuf;
use wasm_bindgen::prelude::*;

/// Compile an HTML+CSS slide deck into a JSON array of per-slide SVG strings.
#[wasm_bindgen]
pub fn compile_to_svgs(html: &str, show_boxes: bool) -> Result<String, JsValue> {
    options(None)?.run(|| render_svgs(html, show_boxes))
}

/// Compile SVG previews with a JSON map of project-relative asset names to byte arrays.
#[wasm_bindgen]
pub fn compile_to_svgs_with_assets(
    html: &str,
    show_boxes: bool,
    assets_json: &str,
) -> Result<String, JsValue> {
    options(Some(assets_json))?.run(|| render_svgs(html, show_boxes))
}

fn render_svgs(html: &str, show_boxes: bool) -> Result<String, JsValue> {
    let laid = layout_html(html)?;
    reject_layout_errors(&laid)?;
    let svgs = render_deck_svgs(
        &laid,
        SvgOptions {
            show_boxes,
            ..Default::default()
        },
    );
    serde_json::to_string(&svgs).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Compile an HTML+CSS slide deck into native editable `.pptx` bytes (`Uint8Array` in JS).
#[wasm_bindgen]
pub fn compile_to_pptx(html: &str) -> Result<Vec<u8>, JsValue> {
    options(None)?.run(|| render_pptx(html))
}

/// Compile native PowerPoint with a JSON map of project-relative asset names to byte arrays.
#[wasm_bindgen]
pub fn compile_to_pptx_with_assets(html: &str, assets_json: &str) -> Result<Vec<u8>, JsValue> {
    options(Some(assets_json))?.run(|| render_pptx(html))
}

fn render_pptx(html: &str) -> Result<Vec<u8>, JsValue> {
    let laid = layout_html(html)?;
    reject_layout_errors(&laid)?;
    render_pptx_bytes(&laid, None).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn options(assets_json: Option<&str>) -> Result<CompileOptions, JsValue> {
    let mut options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        limits: ResourceLimits::untrusted(),
        ..CompileOptions::default()
    };
    if let Some(json) = assets_json {
        if json.len() as u64 > options.limits.input_bytes {
            return Err(JsValue::from_str(
                "virtual asset manifest exceeds the input limit",
            ));
        }
        let assets: BTreeMap<PathBuf, Vec<u8>> =
            serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
        options.virtual_assets = assets
            .into_iter()
            .map(|(path, bytes)| (path, bytes.into()))
            .collect();
    }
    Ok(options)
}

fn layout_html(html: &str) -> Result<LayoutDeck, JsValue> {
    let deck = parse_deck_str(html, None).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(layout_deck(&style_deck(&deck)))
}

fn reject_layout_errors(laid: &LayoutDeck) -> Result<(), JsValue> {
    if let Some(error) = laid
        .diagnostics
        .iter()
        .find(|d| d.level == presentlib_ir::DiagnosticLevel::Error)
    {
        return Err(JsValue::from_str(&error.message));
    }
    Ok(())
}

/// Lint an HTML+CSS slide deck and return JSON diagnostics.
#[wasm_bindgen]
pub fn lint_html(html: &str) -> Result<String, JsValue> {
    options(None)?.run(|| lint(html))
}

/// Lint HTML with a JSON map of project-relative asset names to byte arrays.
#[wasm_bindgen]
pub fn lint_html_with_assets(html: &str, assets_json: &str) -> Result<String, JsValue> {
    options(Some(assets_json))?.run(|| lint(html))
}

fn lint(html: &str) -> Result<String, JsValue> {
    let laid = layout_html(html)?;
    serde_json::to_string(&laid.diagnostics).map_err(|e| JsValue::from_str(&e.to_string()))
}
