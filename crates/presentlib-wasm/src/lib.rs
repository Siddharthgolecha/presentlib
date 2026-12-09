//! WebAssembly bindings (`wasm-bindgen`) for browser playgrounds and `npx` usage.

use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};
use wasm_bindgen::prelude::*;

/// Compile an HTML+CSS slide deck into a JSON array of per-slide SVG strings.
#[wasm_bindgen]
pub fn compile_to_svgs(html: &str, show_boxes: bool) -> Result<String, JsValue> {
    let deck = parse_deck_str(html, None).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let styled = style_deck(&deck);
    let laid = layout_deck(&styled);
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
    let deck = parse_deck_str(html, None).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let styled = style_deck(&deck);
    let laid = layout_deck(&styled);
    render_pptx_bytes(&laid, None).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Lint an HTML+CSS slide deck and return JSON diagnostics.
#[wasm_bindgen]
pub fn lint_html(html: &str) -> Result<String, JsValue> {
    let deck = parse_deck_str(html, None).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let styled = style_deck(&deck);
    let laid = layout_deck(&styled);
    serde_json::to_string(&laid.diagnostics).map_err(|e| JsValue::from_str(&e.to_string()))
}
