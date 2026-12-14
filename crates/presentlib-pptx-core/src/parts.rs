//! Package parts and slide relationships accumulated while emitting slides.

use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::AssetSource;
use presentlib_layout::LayoutSlide;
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

pub struct ChartPart {
    pub zip_path: String,
    pub rels_zip_path: String,
    pub xlsx_zip_path: String,
    pub xml: String,
    pub rels_xml: String,
    pub xlsx_bytes: Vec<u8>,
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
    pub slide_num: usize,
    pub slide_count: usize,
}

/// Parts shared by every slide of the package (media, charts, diagrams).
#[derive(Default)]
pub struct PackageParts {
    pub media: Vec<MediaItem>,
    pub charts: Vec<ChartPart>,
    pub diagrams: Vec<DiagramPart>,
    /// One static PNG thumbnail per slide, rendered by presentlib-svg for native Zoom covers.
    pub zoom_previews: Vec<Vec<u8>>,
    pub zoom_sections: Vec<presentlib_ir::SlideSection>,
    pub media_offset: usize,
}

impl PackageParts {
    pub fn with_media_offset(media_offset: usize) -> Self {
        Self {
            media_offset,
            ..Default::default()
        }
    }

    /// Read a local image and register it as `ppt/media/imageN.ext`.
    /// Returns the slide-relative relationship target, or `None` if the file is unreadable.
    pub fn embed_media(&mut self, base_dir: Option<&Path>, src: &str) -> Option<String> {
        self.embed_media_from(AssetSource::Dir(base_dir), src)
    }

    /// Like [`PackageParts::embed_media`], reading through any [`AssetSource`] (filesystem or an
    /// in-memory project).
    pub fn embed_media_from(&mut self, assets: AssetSource<'_>, src: &str) -> Option<String> {
        let (mime, bytes) = assets.read_image(src)?;
        let ext = match mime {
            "image/svg+xml" => "svg",
            "image/jpeg" => "jpg",
            mime => mime.strip_prefix("image/")?,
        };
        Some(self.embed_media_bytes(ext, bytes))
    }

    /// Register raw in-memory bytes as `ppt/media/imageN.ext` and return the slide-relative target.
    pub fn embed_media_bytes(&mut self, ext: &str, bytes: Vec<u8>) -> String {
        let idx = self.media_offset + self.media.len() + 1;
        let clean_ext = ext.trim_start_matches('.').to_ascii_lowercase();
        let target = format!("../media/image{idx}.{clean_ext}");
        self.media.push(MediaItem {
            zip_path: format!("ppt/media/image{idx}.{clean_ext}"),
            ext: clean_ext,
            bytes,
        });
        target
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

/// Build a lookup from `#slide-N`, `#N`, and normalized slide names to 1-based slide numbers.
pub fn build_slide_targets(slides: &[LayoutSlide]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (idx, slide) in slides.iter().enumerate() {
        let num = idx + 1;
        map.entry(format!("slide-{num}")).or_insert(num);
        map.entry(format!("slide{num}")).or_insert(num);
        map.entry(num.to_string()).or_insert(num);
        if let Some(name) = &slide.name {
            let trimmed = name.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                map.entry(trimmed.clone()).or_insert(num);
                let slug = trimmed.replace(' ', "-");
                map.entry(slug).or_insert(num);
            }
        }
    }
    map
}

/// Resolve an `#...` anchor href against `targets`, returning the 1-based target slide number.
pub fn resolve_slide_target(href: &str, targets: &HashMap<String, usize>) -> Option<usize> {
    let key = href.trim().strip_prefix('#')?.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    targets
        .get(&key)
        .copied()
        .or_else(|| targets.get(&key.replace(' ', "-")).copied())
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
