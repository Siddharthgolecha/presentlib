//! Package parts and slide relationships accumulated while emitting slides.

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::path::Path;

use presentlib_ir::AssetSource;
pub use presentlib_layout::slide_links::{build_slide_targets, resolve_slide_target};
use presentlib_xml::El;

const REL_NAMESPACE: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE_REL_BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const DIAGRAM_DRAWING_REL: &str =
    "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing";

/// Relationship type URI for a standard Office relationship such as `image` or `chart`.
pub fn office_rel_type(name: &str) -> String {
    format!("{OFFICE_REL_BASE}/{name}")
}

/// Relationship type URI for the Microsoft diagram-drawing part.
pub fn diagram_drawing_rel_type() -> String {
    DIAGRAM_DRAWING_REL.to_string()
}

/// Stable identifier shared by the presentation's section list and section Zoom targets.
pub fn section_guid(number: usize) -> String {
    format!("{{00000001-0000-4000-8000-{number:012X}}}")
}

pub struct MediaItem {
    pub zip_path: String,
    pub ext: String,
    pub bytes: Vec<u8>,
}

impl MediaItem {
    pub(crate) fn slide_target(&self) -> String {
        format!("../{}", self.zip_path.trim_start_matches("ppt/"))
    }
}

pub struct ChartPart {
    pub zip_path: String,
    pub rels_zip_path: String,
    pub xlsx_zip_path: String,
    pub xml: String,
    pub rels_xml: String,
    pub xlsx_bytes: Vec<u8>,
    pub drawing_xml: Option<String>,
    /// True for the Office 2016 ChartEx relationship/content type.
    pub chartex_styles: Option<(String, String)>,
}

pub struct DiagramPart {
    pub index: usize,
    pub data_xml: String,
    pub layout_xml: String,
    pub colors_xml: String,
    pub quick_style_xml: String,
    pub drawing_xml: String,
    pub drawing_rels_xml: Option<String>,
    pub data_rels_xml: Option<String>,
}

pub struct SlideRel {
    pub rid: String,
    pub rel_type: String,
    pub target: String,
    pub external: bool,
}

/// Slide position within the deck, used by slide-number and slide-count text fields.
#[derive(Clone, Copy)]
pub struct SlideCtx {
    /// Physical slide number used by package relationships and per-slide identifiers.
    pub slide_num: usize,
    /// Number displayed by native slide-number fields.
    pub display_slide_num: usize,
    pub slide_count: usize,
}

/// Parts shared by every slide of the package (media, charts, diagrams).
#[derive(Default)]
pub struct PackageParts {
    pub svg_fallback_fonts: Option<cosmic_text::FontSystem>,
    media: Vec<MediaItem>,
    images: HashMap<u64, Vec<usize>>,
    sounds: HashMap<u64, Vec<usize>>,
    models: HashMap<u64, Vec<usize>>,
    pub charts: Vec<ChartPart>,
    pub diagrams: Vec<DiagramPart>,
    /// One static PNG thumbnail per slide, rendered by presentlib-svg for native Zoom covers.
    pub zoom_previews: Vec<Vec<u8>>,
    pub zoom_sections: Vec<presentlib_ir::SlideSection>,
    pub media_offset: usize,
}

fn register_media<'a>(
    parts: &'a mut Vec<MediaItem>,
    cache: &mut HashMap<u64, Vec<usize>>,
    offset: usize,
    prefix: &str,
    ext: &str,
    bytes: Vec<u8>,
) -> &'a MediaItem {
    let hash = cache.hasher().hash_one((ext, bytes.as_slice()));
    let candidates = cache.entry(hash).or_default();
    if let Some(&index) = candidates.iter().find(|&&index| {
        let item = &parts[index];
        item.ext == ext && item.bytes == bytes
    }) {
        return &parts[index];
    }
    let index = parts.len();
    let number = offset + index + 1;
    parts.push(MediaItem {
        zip_path: format!("ppt/media/{prefix}{number}.{ext}"),
        ext: ext.to_owned(),
        bytes,
    });
    candidates.push(index);
    &parts[index]
}

impl PackageParts {
    pub fn with_media_offset(media_offset: usize) -> Self {
        Self {
            media_offset,
            ..Default::default()
        }
    }

    /// Binary media parts in package order.
    pub fn media(&self) -> &[MediaItem] {
        &self.media
    }

    /// Read a local image and register it as `ppt/media/imageN.ext`.
    /// Returns the slide-relative relationship target, or `None` if the file is unreadable.
    pub fn embed_media(&mut self, base_dir: Option<&Path>, src: &str) -> Option<String> {
        self.embed_media_from(AssetSource::Dir(base_dir), src)
    }

    /// Like [`PackageParts::embed_media`], reading through any [`AssetSource`] (filesystem or an
    /// in-memory project).
    pub fn embed_media_from(&mut self, assets: AssetSource<'_>, src: &str) -> Option<String> {
        self.embed_image(assets, src).map(MediaItem::slide_target)
    }

    pub(crate) fn embed_image(&mut self, assets: AssetSource<'_>, src: &str) -> Option<&MediaItem> {
        let (mime, bytes) = assets.read_image(src)?;
        let ext = match mime {
            "image/svg+xml" => "svg",
            "image/jpeg" => "jpg",
            mime => mime.strip_prefix("image/")?,
        };
        Some(self.register_image(ext, bytes))
    }

    /// Reuse or register raw image bytes and return the slide-relative target.
    pub fn embed_media_bytes(&mut self, ext: &str, bytes: Vec<u8>) -> String {
        self.register_image(ext, bytes).slide_target()
    }

    fn register_image(&mut self, ext: &str, bytes: Vec<u8>) -> &MediaItem {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        register_media(
            &mut self.media,
            &mut self.images,
            self.media_offset,
            "image",
            &ext,
            bytes,
        )
    }

    /// Embed a verified binary glTF part, reusing byte-identical model assets.
    pub fn embed_model3d(&mut self, bytes: Vec<u8>) -> String {
        register_media(
            &mut self.media,
            &mut self.models,
            self.media_offset,
            "model3d",
            "glb",
            bytes,
        )
        .slide_target()
    }

    /// Embed a presentation cue or background track, reusing identical audio parts.
    pub fn embed_sound(
        &mut self,
        assets: AssetSource<'_>,
        source: &str,
        use_as: presentlib_ir::audio::AudioUse,
    ) -> Option<String> {
        let asset = use_as.read(assets, source).ok()?;
        Some(
            register_media(
                &mut self.media,
                &mut self.sounds,
                self.media_offset,
                "audio",
                asset.extension,
                asset.bytes,
            )
            .slide_target(),
        )
    }

    /// Read a local video/audio file and register it as `ppt/media/{prefix}N.ext`.
    pub fn embed_named_media(
        &mut self,
        base_dir: Option<&Path>,
        src: &str,
        prefix: &str,
    ) -> Option<(String, String)> {
        self.embed_named_media_from(AssetSource::Dir(base_dir), src, prefix)
    }

    /// Like [`PackageParts::embed_named_media`], reading through any [`AssetSource`].
    pub fn embed_named_media_from(
        &mut self,
        assets: AssetSource<'_>,
        src: &str,
        prefix: &str,
    ) -> Option<(String, String)> {
        let ext = Path::new(src)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .filter(|e| {
                matches!(
                    e.as_str(),
                    "mp4" | "webm" | "mov" | "m4v" | "mp3" | "wav" | "m4a" | "ogg" | "aac"
                )
            })?;
        let bytes = assets.read(src)?;
        if !presentlib_ir::security::validate_package_part(src, &bytes) {
            return None;
        }
        let idx = self.media_offset + self.media.len() + 1;
        let target = format!("../media/{prefix}{idx}.{ext}");
        self.media.push(MediaItem {
            zip_path: format!("ppt/media/{prefix}{idx}.{ext}"),
            ext: ext.clone(),
            bytes,
        });
        Some((target, ext))
    }
}

/// Append a relationship with the next free `rIdN` and return that id.
pub fn add_rel(
    rels: &mut Vec<SlideRel>,
    rel_type: String,
    target: String,
    external: bool,
) -> String {
    let rid = format!("rId{}", rels.len() + 1);
    rels.push(SlideRel {
        rid: rid.clone(),
        rel_type,
        target,
        external,
    });
    rid
}

/// Serialize relationships as a `.rels` part.
pub fn relationships_xml(rels: &[SlideRel]) -> String {
    let relationships = rels.iter().map(|rel| {
        El::new("Relationship")
            .attr("Id", &rel.rid)
            .attr("Type", &rel.rel_type)
            .attr("Target", &rel.target)
            .attr_opt("TargetMode", rel.external.then_some("External"))
    });
    El::new("Relationships")
        .attr("xmlns", REL_NAMESPACE)
        .children(relationships)
        .to_document()
}
