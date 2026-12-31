//! Direct OOXML `.pptx` emitter from a resolved `LayoutDeck`.

mod animations;
mod eot;
mod layout_placeholders;
mod ooxml;
mod package;
mod reuse;
mod slide;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod tests;
mod transition;

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use cosmic_text::FontSystem;
use presentlib_ir::{AssetProvider, AssetSource, CustomShow, NodeKind, ZoomKind};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutSlide};
use thiserror::Error;

use crate::package::{PackageContents, write_package};
use crate::slide::{
    LayoutRenderInputs, RenderedPart, RenderedSlide, SlideRenderInputs, render_layout, render_slide,
};
use presentlib_pptx_core::parts::{PackageParts, build_slide_targets};

const DEFAULT_TITLE: &str = "presentlib Deck";
/// `slideLayout1` is the built-in blank layout, so custom layouts start at 2.
const FIRST_CUSTOM_LAYOUT_NUM: usize = 2;
/// Layout number used by slides that name no (or an unknown) custom layout.
const BLANK_LAYOUT_NUM: usize = 1;

#[derive(Debug, Error)]
pub enum PptxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("duplicate OOXML package part: {0}")]
    DuplicatePart(String),
    #[error("HTML layout '{0}' cannot be used with a corporate template")]
    IncompatibleLayout(String),
    #[error("could not reuse a slide: {0}")]
    SlideImport(String),
    #[error("invalid Zoom markup: {0}")]
    InvalidZoom(String),
    #[error("layout '{0}' cannot be added to a template: {1}")]
    UnsupportedLayout(String, &'static str),
}

/// One HTML `<layout>` rendered as a slide layout part, for `presentlib template build`.
pub struct DeclaredLayout {
    pub name: String,
    /// `<layout master="...">`.
    pub master: Option<String>,
    /// The `slideLayout` part. Its master relationship points at `slideMaster1.xml`.
    pub xml: String,
    pub rels_xml: String,
}

/// The deck's HTML layouts as slide layout parts, with the media they use.
pub struct DeclaredLayouts {
    pub layouts: Vec<DeclaredLayout>,
    /// `(zip path, bytes)` of each image or media file, numbered after the template's own.
    pub media: Vec<(String, Vec<u8>)>,
}

/// Render every HTML `<layout>` of `deck` as a slide layout part, whether or not the deck has a
/// template: `presentlib template build` adds them to a copy of the template. Layout artwork
/// may use images and shapes; charts, diagrams and Zoom objects are refused.
pub fn render_declared_layouts(
    deck: &LayoutDeck,
    base_dir: Option<&Path>,
) -> Result<DeclaredLayouts, PptxError> {
    let source = AssetSource::new(base_dir, None);
    let media_offset = deck
        .template_pkg
        .as_deref()
        .map_or(0, |t| t.max_media_index);
    let slide_targets = HashMap::new();
    let custom_show_targets = HashMap::new();
    let mut layouts = Vec::with_capacity(deck.layouts.len());
    for layout in &deck.layouts {
        if presentlib_layout::contains_zoom(&layout.root) {
            return Err(PptxError::UnsupportedLayout(
                layout.name.clone(),
                "it holds a Zoom object",
            ));
        }
        let mut parts = PackageParts::with_media_offset(media_offset);
        let part = render_layout(
            LayoutRenderInputs {
                name: &layout.name,
                layout_type: layout.layout_type.as_deref(),
                root: &layout.root,
                slide_count: 1,
                theme: &deck.theme,
                assets: source,
                slide_targets: &slide_targets,
                custom_show_targets: &custom_show_targets,
            },
            &mut parts,
        );
        if !parts.charts.is_empty() || !parts.diagrams.is_empty() {
            return Err(PptxError::UnsupportedLayout(
                layout.name.clone(),
                "it holds a chart or a diagram",
            ));
        }
        layouts.push((layout, part, parts));
    }
    // Media are numbered per layout above; renumber them so the layouts share one sequence.
    let mut media = Vec::new();
    let mut out = Vec::with_capacity(layouts.len());
    for (layout, part, parts) in layouts {
        let mut rels_xml = part.rels_xml;
        for item in parts.media() {
            let number = media_offset + media.len() + 1;
            let renamed = format!("ppt/media/declared{number}.{}", item.ext);
            let old_target = format!("../{}", item.zip_path.trim_start_matches("ppt/"));
            let new_target = format!("../{}", renamed.trim_start_matches("ppt/"));
            rels_xml = rels_xml.replace(&format!("\"{old_target}\""), &format!("\"{new_target}\""));
            media.push((renamed, item.bytes.clone()));
        }
        out.push(DeclaredLayout {
            name: layout.name.clone(),
            master: layout.master.clone(),
            xml: part.xml,
            rels_xml,
        });
    }
    Ok(DeclaredLayouts {
        layouts: out,
        media,
    })
}

/// Write a `LayoutDeck` to a `.pptx` file on disk.
pub fn write_pptx_file(
    deck: &LayoutDeck,
    out_path: &Path,
    base_dir: Option<&Path>,
) -> Result<(), PptxError> {
    let bytes = render_pptx_bytes(deck, base_dir)?;
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = File::create(out_path)?;
    f.write_all(&bytes)?;
    Ok(())
}

/// Render a `LayoutDeck` into in-memory `.pptx` ZIP bytes.
///
/// Images and media are read from the filesystem relative to `base_dir`.
pub fn render_pptx_bytes(deck: &LayoutDeck, base_dir: Option<&Path>) -> Result<Vec<u8>, PptxError> {
    render_pptx_bytes_with_assets(deck, base_dir, None)
}

/// Like [`render_pptx_bytes`], reading images and media from `assets` instead of the filesystem
/// when a provider is given (the browser build). Without one it is identical to
/// [`render_pptx_bytes`].
///
/// Text keeps the *requested* font family (`<a:latin typeface>`), whatever resolver was used for
/// layout and preview: PowerPoint users have the requested font, not the bundled stand-in.
/// Reusing slides from other `.pptx` files needs the filesystem and fails with
/// [`PptxError::SlideImport`] on `wasm32`.
pub fn render_pptx_bytes_with_assets(
    deck: &LayoutDeck,
    base_dir: Option<&Path>,
    assets: Option<&dyn AssetProvider>,
) -> Result<Vec<u8>, PptxError> {
    render_pptx_bytes_with(
        deck,
        PptxOptions {
            base_dir,
            assets,
            ..Default::default()
        },
    )
}

/// Inputs for [`render_pptx_bytes_with`].
#[derive(Default)]
pub struct PptxOptions<'a> {
    /// Directory images and media are read from when `assets` is `None`.
    pub base_dir: Option<&'a Path>,
    /// Reads images and media from memory instead of the filesystem.
    pub assets: Option<&'a dyn AssetProvider>,
    /// Font database used to rasterize native Zoom thumbnails. Pass the one layout used: a
    /// fresh `FontSystem` has no fonts on `wasm32`.
    pub font_system: Option<&'a mut FontSystem>,
    /// SVG options for those thumbnails (set `font_resolver` to the layout's resolver).
    /// `base_dir` here is replaced by [`PptxOptions::base_dir`] when that is set.
    pub zoom_svg: presentlib_svg::SvgOptions,
}

/// Render a `LayoutDeck` into `.pptx` bytes with explicit [`PptxOptions`].
pub fn render_pptx_bytes_with(
    deck: &LayoutDeck,
    options: PptxOptions<'_>,
) -> Result<Vec<u8>, PptxError> {
    validate_zoom_targets(deck)?;
    reject_custom_layouts_with_template(deck)?;

    let PptxOptions {
        base_dir,
        assets,
        font_system,
        mut zoom_svg,
    } = options;
    if deck.template_pkg.is_some()
        && assets.is_none()
        && !presentlib_ir::security::allows_filesystem_assets()
    {
        return Err(PptxError::SlideImport(
            "native PowerPoint templates are disabled by the compiler security policy".into(),
        ));
    }
    let source = AssetSource::new(base_dir, assets);
    if base_dir.is_some() {
        zoom_svg.base_dir = base_dir.map(Path::to_path_buf);
    }
    let mut parts = new_package_parts(deck, &zoom_svg, font_system)?;
    let slide_targets = build_slide_targets(&deck.slides);
    let custom_show_targets = build_custom_show_targets(&deck.custom_shows);

    let (layouts, layout_num_by_name) = render_custom_layouts(
        deck,
        source,
        &slide_targets,
        &custom_show_targets,
        &mut parts,
    );
    let slides = render_slides(
        deck,
        source,
        &slide_targets,
        &custom_show_targets,
        &layout_num_by_name,
        &mut parts,
    );

    let imported = reuse::ImportedSlides::load(deck, base_dir)
        .map_err(|error| PptxError::SlideImport(error.to_string()))?;
    write_package(&PackageContents {
        imported: &imported,
        title: deck.title.as_deref().unwrap_or(DEFAULT_TITLE),
        metadata: &deck.metadata,
        sections: &deck.sections,
        custom_shows: &deck.custom_shows,
        kiosk_mode: deck.kiosk_mode,
        show_loop: deck.show_loop,
        loaded_fonts: &deck.loaded_fonts,
        template: deck.template_pkg.as_deref(),
        theme: &deck.theme,
        width_pt: deck.width_pt,
        height_pt: deck.height_pt,
        layouts: &layouts,
        slides: &slides,
        parts: &parts,
    })
}

/// A corporate template supplies its own layouts, so slides naming an HTML layout are an error.
fn reject_custom_layouts_with_template(deck: &LayoutDeck) -> Result<(), PptxError> {
    if deck.template_pkg.is_none() {
        return Ok(());
    }
    let conflicting = deck
        .slides
        .iter()
        .filter_map(|slide| slide.layout.as_deref())
        .find(|name| deck.layouts.iter().any(|layout| layout.name == *name));
    match conflicting {
        Some(name) => Err(PptxError::IncompatibleLayout(name.to_string())),
        None => Ok(()),
    }
}

fn new_package_parts(
    deck: &LayoutDeck,
    zoom_svg: &presentlib_svg::SvgOptions,
    font_system: Option<&mut FontSystem>,
) -> Result<PackageParts, PptxError> {
    let media_offset = deck
        .template_pkg
        .as_deref()
        .map_or(0, |t| t.max_media_index);
    let mut parts = PackageParts::with_media_offset(media_offset);
    if deck_contains_zoom(deck) {
        parts.zoom_previews = presentlib_svg::rasterize_zoom_previews_bounded(
            deck,
            font_system,
            zoom_svg,
            presentlib_svg::DEFAULT_PREVIEW_BYTE_LIMIT,
        )
        .map_err(|message| PptxError::InvalidZoom(message.to_string()))?;
        parts.zoom_sections = deck.sections.clone();
    }
    Ok(parts)
}

fn deck_contains_zoom(deck: &LayoutDeck) -> bool {
    deck.slides
        .iter()
        .any(|slide| presentlib_layout::contains_zoom(&slide.root))
        || deck
            .layouts
            .iter()
            .any(|layout| presentlib_layout::contains_zoom(&layout.root))
}

/// Render the deck's custom layouts and map each layout name to its `slideLayoutN` number.
/// Template decks bring their own layouts, so nothing is rendered for them.
fn render_custom_layouts<'a>(
    deck: &'a LayoutDeck,
    assets: AssetSource<'_>,
    slide_targets: &HashMap<String, usize>,
    custom_show_targets: &HashMap<String, usize>,
    parts: &mut PackageParts,
) -> (Vec<RenderedPart>, HashMap<&'a str, usize>) {
    let mut layout_num_by_name: HashMap<&str, usize> = HashMap::new();
    let mut layouts: Vec<RenderedPart> = Vec::with_capacity(deck.layouts.len());
    if deck.template_pkg.is_none() {
        for (idx, template) in deck.layouts.iter().enumerate() {
            layout_num_by_name.insert(&template.name, FIRST_CUSTOM_LAYOUT_NUM + idx);
            layouts.push(render_layout(
                LayoutRenderInputs {
                    name: &template.name,
                    layout_type: template.layout_type.as_deref(),
                    root: &template.root,
                    slide_count: deck.slides.len(),
                    theme: &deck.theme,
                    assets,
                    slide_targets,
                    custom_show_targets,
                },
                parts,
            ));
        }
    }
    (layouts, layout_num_by_name)
}

fn render_slides(
    deck: &LayoutDeck,
    assets: AssetSource<'_>,
    slide_targets: &HashMap<String, usize>,
    custom_show_targets: &HashMap<String, usize>,
    layout_num_by_name: &HashMap<&str, usize>,
    parts: &mut PackageParts,
) -> Vec<RenderedSlide> {
    deck.slides
        .iter()
        .map(|slide| {
            let layout_target = slide_layout_target(deck, slide, layout_num_by_name);
            render_slide(
                SlideRenderInputs {
                    slide,
                    slide_count: deck.slides.len(),
                    layout_rel_target: &layout_target,
                    theme: slide.theme_or(&deck.theme),
                    assets,
                    slide_targets,
                    custom_show_targets,
                },
                parts,
            )
        })
        .collect()
}

/// Map custom-show names to the one-based IDs used in `p:custShow/@id`.
fn build_custom_show_targets(shows: &[CustomShow]) -> HashMap<String, usize> {
    shows
        .iter()
        .enumerate()
        .map(|(index, show)| (show.name.to_ascii_lowercase(), index + 1))
        .collect()
}

/// Relationship target (relative to `ppt/slides/`) of the layout a slide uses.
fn slide_layout_target(
    deck: &LayoutDeck,
    slide: &LayoutSlide,
    layout_num_by_name: &HashMap<&str, usize>,
) -> String {
    if let Some(template) = deck.template_pkg.as_deref() {
        return match template.resolve_slide_layout(slide.layout.as_deref()) {
            Some(layout) => format!(
                "../{}",
                layout
                    .zip_path
                    .strip_prefix("ppt/")
                    .unwrap_or(&layout.zip_path)
            ),
            None => format!("../slideLayouts/slideLayout{BLANK_LAYOUT_NUM}.xml"),
        };
    }
    let layout_num = slide
        .layout
        .as_deref()
        .and_then(|name| layout_num_by_name.get(name).copied())
        .unwrap_or(BLANK_LAYOUT_NUM);
    format!("../slideLayouts/slideLayout{layout_num}.xml")
}

/// Validate the authored slide and section targets used by PowerPoint Zoom objects.
pub fn validate_zoom_targets(deck: &LayoutDeck) -> Result<(), PptxError> {
    for slide in &deck.slides {
        validate_zoom_tree(&slide.root, deck)?;
    }
    for layout in &deck.layouts {
        validate_zoom_tree(&layout.root, deck)?;
    }
    Ok(())
}

fn validate_zoom_tree(node: &LayoutNode, deck: &LayoutDeck) -> Result<(), PptxError> {
    if let NodeKind::Zoom { kind, targets, .. } = &node.node.kind {
        if targets.is_empty() {
            return Err(PptxError::InvalidZoom("<zoom> requires target; summary Zoom requires nested <zoom target=\"section:Name\"/> entries".into()));
        }
        for target in targets {
            match kind {
                ZoomKind::Slide => {
                    let key = target.trim().trim_start_matches('#').to_ascii_lowercase();
                    let matches = deck
                        .slides
                        .iter()
                        .filter(|slide| slide_matches_zoom_key(slide, &key))
                        .count();
                    require_single_zoom_match(matches, "slide", target)?;
                }
                ZoomKind::Section | ZoomKind::Summary => {
                    let key = target
                        .trim()
                        .strip_prefix("section:")
                        .unwrap_or(target.trim());
                    let matches = deck
                        .sections
                        .iter()
                        .filter(|section| section.name.trim().eq_ignore_ascii_case(key))
                        .count();
                    require_single_zoom_match(matches, "section", target)?;
                }
            }
        }
    }
    for child in &node.children {
        validate_zoom_tree(child, deck)?;
    }
    Ok(())
}

/// A slide is addressed by (case-insensitive) name, hyphenated name, number, `slide-N` or `slideN`.
fn slide_matches_zoom_key(slide: &LayoutSlide, key: &str) -> bool {
    let number = slide.index + 1;
    let name = slide
        .name
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    name == key
        || name.replace(' ', "-") == key
        || number.to_string() == key
        || format!("slide-{number}") == key
        || format!("slide{number}") == key
}

/// `target_kind` is "slide" or "section"; exactly one match is required.
fn require_single_zoom_match(
    matches: usize,
    target_kind: &str,
    target: &str,
) -> Result<(), PptxError> {
    match matches {
        0 => Err(PptxError::InvalidZoom(format!(
            "{target_kind} target {target:?} was not found"
        ))),
        1 => Ok(()),
        _ => Err(PptxError::InvalidZoom(format!(
            "{target_kind} target {target:?} is ambiguous"
        ))),
    }
}
