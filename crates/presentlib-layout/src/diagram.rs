//! Provider boundary for diagrams rendered after a slide has been laid out.

use std::path::Path;

pub use presentlib_diagram::{DiagramElement, DiagramElementKind};
use presentlib_ir::Theme;
use serde::{Deserialize, Serialize};

/// Rendering requested by the deck author.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagramOutputMode {
    Auto,
    Svg,
    Native,
}

/// A diagram source and the space available for it, in points.
#[derive(Serialize)]
pub struct DiagramRequest<'a> {
    pub version: u32,
    pub source: &'a str,
    pub width_pt: f32,
    pub height_pt: f32,
    pub theme: &'a Theme,
    pub output: DiagramOutputMode,
}

/// Structured elements use the provider's viewport in points. SVG uses its own view box.
pub enum DiagramOutput {
    Native {
        width: f32,
        height: f32,
        elements: Vec<DiagramElement>,
    },
    Image {
        width: f32,
        height: f32,
        /// Passive SVG when the source supports vector output.
        svg: Option<String>,
        /// PNG used directly for raster diagrams and as a fallback for vector diagrams.
        png: Vec<u8>,
    },
}

pub struct RenderedDiagram {
    pub output: DiagramOutput,
    pub warning: Option<String>,
}

/// A host-provided resolver. Hosts must validate and make image data self-contained.
pub trait DiagramProvider {
    fn render(&self, engine: &str, request: &DiagramRequest<'_>)
    -> Result<RenderedDiagram, String>;
}

pub(crate) fn load_diagram_source<'a>(
    inline: &'a str,
    src: Option<&str>,
    base_dir: Option<&Path>,
) -> Result<std::borrow::Cow<'a, str>, String> {
    let Some(src) = src else {
        if inline.len() as u64 > presentlib_ir::security::limits().diagram_source_bytes {
            return Err("diagram source exceeds its configured byte limit".into());
        }
        return Ok(inline.into());
    };
    if !inline.trim().is_empty() {
        return Err("supply either src or inline source".into());
    }
    let source_path = Path::new(src);
    if !source_path.components().all(|part| {
        matches!(
            part,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return Err("diagram src must be relative to the deck directory".into());
    }
    let (path, bytes) = presentlib_ir::security::read_asset(base_dir, source_path)
        .map_err(|err| format!("{src}: {err}"))?;
    if bytes.len() as u64 > presentlib_ir::security::limits().diagram_source_bytes {
        return Err("diagram source exceeds its configured byte limit".into());
    }
    let source =
        presentlib_ir::security::asset_text(&path, bytes).map_err(|err| err.to_string())?;
    Ok(source.into())
}
