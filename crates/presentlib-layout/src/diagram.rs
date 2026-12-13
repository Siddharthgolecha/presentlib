//! Provider boundary for diagrams rendered after a slide has been laid out.

use std::io::Read;
use std::path::Path;

pub use presentlib_diagram::{DiagramElement, DiagramElementKind};
use presentlib_ir::{AssetSource, Theme};
use serde::{Deserialize, Serialize};

const MAX_SOURCE: u64 = 16 * 1024 * 1024;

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
    assets: AssetSource<'_>,
) -> Result<std::borrow::Cow<'a, str>, String> {
    let Some(src) = src else {
        return Ok(inline.into());
    };
    if !inline.trim().is_empty() {
        return Err("supply either src or inline source".into());
    }
    let base_dir = match assets {
        AssetSource::Dir(dir) => dir,
        AssetSource::Provider(_) => return load_provider_source(src, assets),
    };
    let root = base_dir.ok_or("a file-based diagram needs a local deck directory")?;
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    let root = root.canonicalize().map_err(|err| err.to_string())?;
    let relative = Path::new(src);
    if !relative.components().all(|part| {
        matches!(
            part,
            std::path::Component::Normal(_) | std::path::Component::CurDir
        )
    }) {
        return Err("diagram src must be relative to the deck directory".into());
    }
    let file = root
        .join(relative)
        .canonicalize()
        .map_err(|err| format!("{src}: {err}"))?;
    if !file.starts_with(&root) || !file.is_file() {
        return Err("diagram src must be a local file inside the deck directory".into());
    }
    let mut source = String::new();
    std::fs::File::open(file)
        .and_then(|file| file.take(MAX_SOURCE + 1).read_to_string(&mut source))
        .map_err(|err| format!("{src}: {err}"))?;
    if source.len() as u64 > MAX_SOURCE {
        return Err("diagram source exceeds 16 MiB".into());
    }
    Ok(source.into())
}

/// A diagram source read from the host's asset provider (no filesystem, no canonicalisation: the
/// provider already confines paths to the project).
fn load_provider_source<'a>(
    src: &str,
    assets: AssetSource<'_>,
) -> Result<std::borrow::Cow<'a, str>, String> {
    let bytes = assets
        .try_read(src)
        .map_err(|err| format!("{src}: {err}"))?;
    if bytes.len() as u64 > MAX_SOURCE {
        return Err("diagram source exceeds 16 MiB".into());
    }
    String::from_utf8(bytes)
        .map(Into::into)
        .map_err(|_| format!("{src}: diagram source is not valid UTF-8"))
}
