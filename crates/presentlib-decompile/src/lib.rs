//! Reverse compiler: decompiles any `.pptx` (OOXML) presentation into clean, re-compilable
//! `presentlib` HTML + CSS + JS source files with optional round-trip verification.

mod animations;
mod chart;
mod emit;
mod layout_infer;
mod math;
mod package;
mod slide;
mod smartart;
mod table;
mod template;
mod text;
mod theme;
mod transitions;
mod verify;
mod xml_util;
pub use transitions::{slide_transition, slide_transition_with_sound};

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::emit::{EmittedFiles, emit_project};
use crate::layout_infer::reconstruct_slide;
use crate::package::PptxPackage;
use crate::slide::{ElementPayload, ParseContext, ParsedElement, ParsedSlide, parse_slide};
use crate::theme::PptxTheme;
pub use crate::verify::{RoundTripReport, SlideRoundTripMetrics, verify_roundtrip};

#[derive(Debug, Error)]
pub enum DecompileError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("Invalid .pptx archive: {0}")]
    InvalidPptx(String),
    #[error("XML parse error in `{part}`: {message}")]
    Xml { part: String, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutMode {
    /// Infer clean `<row>`, `<col>`, `<grid>`, and `<box>` cards; keep overlapping items absolute.
    #[default]
    Hybrid,
    /// Infer clean semantic structure AND emit `exact-overrides.css` for 1:1 coordinate pinning.
    HybridWithExactOverrides,
    /// Skip flex/grid inference; emit pure `position: absolute` coordinates for every element.
    Exact,
}

#[derive(Debug, Clone)]
pub struct DecompileOptions {
    pub split_slides: bool,
    pub layout_mode: LayoutMode,
    pub extract_data_js: bool,
    pub verify_roundtrip: bool,
}

impl Default for DecompileOptions {
    fn default() -> Self {
        Self {
            split_slides: false,
            layout_mode: LayoutMode::Hybrid,
            extract_data_js: true,
            verify_roundtrip: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ElementStats {
    pub text_boxes: usize,
    pub shapes: usize,
    pub images: usize,
    pub tables: usize,
    pub charts: usize,
    pub smartart: usize,
    pub groups: usize,
    pub transitions: usize,
    pub animations: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompileWarning {
    pub slide: Option<usize>,
    pub element: Option<String>,
    pub ooxml_tag: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecompileReport {
    pub slide_count: usize,
    pub slide_size_pt: (f32, f32),
    pub stats: ElementStats,
    pub warnings: Vec<DecompileWarning>,
    pub roundtrip: Option<RoundTripReport>,
}

#[derive(Debug, Clone)]
pub struct ExtractedAsset {
    pub rel_path: String,
    pub bytes: Vec<u8>,
}

pub struct DecompiledProject {
    pub files: EmittedFiles,
    pub assets: Vec<ExtractedAsset>,
    pub parsed_slides: Vec<ParsedSlide>,
    pub report: DecompileReport,
}

/// Decompile in-memory `.pptx` bytes into a `DecompiledProject`.
pub fn decompile_pptx_bytes(
    bytes: &[u8],
    opts: &DecompileOptions,
) -> Result<DecompiledProject, DecompileError> {
    decompile_project(bytes, opts, DecompilePurpose::Editable)
}

/// Extract layout and master artwork as exact-positioned slide content for native previews.
pub fn decompile_template_artwork(bytes: &[u8]) -> Result<DecompiledProject, DecompileError> {
    decompile_project(
        bytes,
        &DecompileOptions {
            layout_mode: LayoutMode::Exact,
            extract_data_js: false,
            ..Default::default()
        },
        DecompilePurpose::InheritedArtwork,
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DecompilePurpose {
    Editable,
    InheritedArtwork,
    NativeVerification,
}

fn decompile_project(
    bytes: &[u8],
    opts: &DecompileOptions,
    purpose: DecompilePurpose,
) -> Result<DecompiledProject, DecompileError> {
    let inherited_only = purpose == DecompilePurpose::InheritedArtwork;
    let mut pkg = PptxPackage::open(bytes)?;
    let title = pkg.read_title();
    let metadata = pkg.read_metadata();
    let sections = pkg.read_sections();
    let (custom_shows, custom_show_names) = pkg.read_custom_shows();
    let (kiosk_mode, show_loop) = pkg.read_show_settings()?;
    let (slide_w, slide_h, slide_paths) = pkg.read_presentation_info()?;
    let zoom_targets = pkg.read_zoom_targets(&slide_paths, &sections);
    let theme = PptxTheme::load_from_package(&mut pkg);
    // Each slide resolves colours and fonts through its own master's theme.
    let mut master_themes: HashMap<String, PptxTheme> = HashMap::new();

    let mut assets = Vec::new();
    let mut asset_map = HashMap::new();
    let mut stats = ElementStats::default();
    let mut warnings = Vec::new();
    let mut parsed_slides = Vec::with_capacity(slide_paths.len());

    for (idx, spath) in slide_paths.iter().enumerate() {
        let slide_theme = match theme::slide_master_path(&mut pkg, spath) {
            Some(master) => master_themes
                .entry(master)
                .or_insert_with_key(|path| PptxTheme::load_for_master(&mut pkg, path)),
            None => &theme,
        };
        let mut ctx = ParseContext {
            pkg: &mut pkg,
            theme: slide_theme,
            assets: &mut assets,
            asset_map: &mut asset_map,
            stats: &mut stats,
            warnings: &mut warnings,
            zoom_targets: &zoom_targets,
            custom_show_names: &custom_show_names,
        };
        if let Some(mut slide) =
            parse_slide(idx, spath, (slide_w, slide_h), inherited_only, &mut ctx)
        {
            if purpose == DecompilePurpose::NativeVerification {
                mark_native_animation_targets(&mut slide.elements);
            }
            parsed_slides.push(slide);
        }
    }

    pkg.check_read_failure()?;

    let template_asset = if inherited_only {
        None
    } else {
        template::preserve(bytes, &mut parsed_slides, &mut warnings)
    };

    let inferred_slides: Vec<_> = parsed_slides
        .iter()
        .cloned()
        .map(|s| reconstruct_slide(s, opts.layout_mode, slide_w, slide_h))
        .collect();

    let files = emit_project(&emit::ProjectEmitInputs {
        title: title.as_deref(),
        template: template_asset.as_ref().map(|asset| asset.rel_path.as_str()),
        metadata: &metadata,
        sections: &sections,
        custom_shows: &custom_shows,
        kiosk_mode,
        show_loop,
        slide_w,
        slide_h,
        theme: &theme,
        slides: &inferred_slides,
        opts,
    });

    assets.extend(template_asset);

    let report = DecompileReport {
        slide_count: parsed_slides.len(),
        slide_size_pt: (slide_w, slide_h),
        stats,
        warnings,
        roundtrip: None,
    };

    Ok(DecompiledProject {
        files,
        assets,
        parsed_slides,
        report,
    })
}

fn mark_native_animation_targets(elements: &mut [ParsedElement]) {
    for element in elements {
        if !element.style.animation_sequence.is_empty() {
            element.style.animation_target = element.spid;
        }
        if let ElementPayload::Group { children } = &mut element.payload {
            mark_native_animation_targets(children);
        }
    }
}

/// Write a temporary project carrying animation target IDs for package verification.
#[doc(hidden)]
#[cfg(not(target_arch = "wasm32"))]
pub fn decompile_pptx_for_native_verification(
    input: &Path,
    output_dir: &Path,
    opts: &DecompileOptions,
) -> Result<DecompileReport, DecompileError> {
    output::decompile_file(
        input,
        output_dir,
        opts,
        DecompilePurpose::NativeVerification,
    )
}

/// Decompile a `.pptx` file on disk into an output project directory (`deck.html`, `styles.css`,
/// `assets/`, optional `exact-overrides.css`, optional `data.js`, optional `slides/slide-NN.html`).
pub fn decompile_pptx_file(
    input: &Path,
    output_dir: &Path,
    opts: &DecompileOptions,
) -> Result<DecompileReport, DecompileError> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (input, output_dir, opts);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "writing a project on disk requires a native host",
        )
        .into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    output::decompile_file(input, output_dir, opts, DecompilePurpose::Editable)
}

#[cfg(not(target_arch = "wasm32"))]
mod output;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml_util::parse_xml;
    use presentlib_ir::security::{CompileOptions, ResourceLimits};
    use presentlib_layout::layout_deck;
    use presentlib_parse::{parse_deck_str, parse_deck_with_assets};
    use presentlib_pptx::render_pptx_bytes;
    use presentlib_style::style_deck;

    const TEST_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn transparent_cropped_picture_drop_shadow_survives_native_roundtrip() {
        let dir = std::env::temp_dir().join(format!(
            "presentlib-picture-drop-shadow-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("transparent-crop.png"),
            include_bytes!("../../presentlib-pptx/testdata/transparent-crop.png"),
        )
        .unwrap();
        let html = r##"<deck><slide><img src="transparent-crop.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.1 0.2 0.1 0.2" style="filter:drop-shadow(3pt 4pt 2pt #123456);box-shadow:inset 3pt 4pt 2pt #654321"/></slide></deck>"##;
        let deck = parse_deck_str(html, Some(&dir)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );

        let original = render_pptx_bytes(&layout, Some(&dir)).unwrap();
        let original_xml = slide_xml(&original, 1);
        assert_eq!(original_xml.matches("<p:pic>").count(), 1, "{original_xml}");
        assert!(
            original_xml.contains("<a:innerShdw") && original_xml.contains("<a:outerShdw"),
            "{original_xml}"
        );
        assert!(
            original_xml.contains(r#"<a:srcRect l="20000" t="10000" r="20000" b="10000"/>"#),
            "{original_xml}"
        );
        fn outer_shadow(xml: &str) -> &str {
            xml.split("<a:outerShdw")
                .nth(1)
                .unwrap()
                .split("</a:outerShdw>")
                .next()
                .unwrap()
        }

        let project = decompile_pptx_bytes(
            &original,
            &DecompileOptions {
                layout_mode: LayoutMode::Exact,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            project
                .files
                .styles_css
                .contains("filter: drop-shadow(3pt 4pt 2pt #123456)"),
            "{}",
            project.files.styles_css
        );
        assert!(project.files.styles_css.contains("box-shadow: inset"));
        for asset in &project.assets {
            let path = dir.join(&asset.rel_path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &asset.bytes).unwrap();
        }
        let source = project.files.deck_html.replace(
            r#"<link rel="stylesheet" href="styles.css" />"#,
            &format!("<style>{}</style>", project.files.styles_css),
        );
        let rebuilt_deck = parse_deck_str(&source, Some(&dir)).unwrap();
        let rebuilt_layout = presentlib_layout::layout_deck_with(
            &style_deck(&rebuilt_deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let rebuilt = render_pptx_bytes(&rebuilt_layout, Some(&dir)).unwrap();
        let rebuilt_xml = slide_xml(&rebuilt, 1);
        assert_eq!(rebuilt_xml.matches("<p:pic>").count(), 1, "{rebuilt_xml}");
        assert!(
            rebuilt_xml.contains("<a:innerShdw") && rebuilt_xml.contains("<a:outerShdw"),
            "{rebuilt_xml}"
        );
        assert!(
            rebuilt_xml.contains(r#"<a:srcRect l="20000" t="10000" r="20000" b="10000"/>"#),
            "{rebuilt_xml}"
        );
        assert_eq!(
            outer_shadow(&original_xml),
            outer_shadow(&rebuilt_xml),
            "native outer-shadow XML changed during roundtrip"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn custom_shows_survive_native_decompile_and_rebuild() {
        let deck = parse_deck_str(r##"<deck><slide name="intro"><a href="#show:Executive?return=true"><shape kind="rect" width="100pt" height="40pt" background="#005A9C">Menu</shape></a><p><a href="#show:Executive?return=false">Run and continue</a> · <a href="#show:Executive">Run</a></p></slide><slide name="kpis"/><slide name="decision"/><custom-show name="Executive" slides="3,1,2" /></deck>"##, None).unwrap();
        let pptx = render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).unwrap();
        let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(
            project
                .files
                .deck_html
                .contains(r#"<custom-show name="Executive" slides="3,1,2" />"#),
            "{}",
            project.files.deck_html
        );
        assert!(
            project
                .files
                .deck_html
                .contains(r##"href="#show:Executive?return=true""##),
            "{}",
            project.files.deck_html
        );
        assert!(
            project
                .files
                .deck_html
                .matches(r##"href="#show:Executive""##)
                .count()
                >= 2,
            "{}",
            project.files.deck_html
        );
        let mut assets = presentlib_ir::MemoryAssets::new();
        assets
            .insert("styles.css", project.files.styles_css.as_bytes().to_vec())
            .unwrap();
        for asset in &project.assets {
            assets.insert(&asset.rel_path, asset.bytes.clone()).unwrap();
        }
        let rebuilt_deck =
            parse_deck_with_assets(&project.files.deck_html, &assets, "deck.html").unwrap();
        assert_eq!(rebuilt_deck.custom_shows[0].slides, [2, 0, 1]);
        let rebuilt = render_pptx_bytes(&layout_deck(&style_deck(&rebuilt_deck)), None).unwrap();
        let rebuilt_project = decompile_pptx_bytes(&rebuilt, &DecompileOptions::default()).unwrap();
        assert!(
            rebuilt_project
                .files
                .deck_html
                .contains(r#"slides="3,1,2""#)
        );
        assert!(
            rebuilt_project
                .files
                .deck_html
                .contains(r##"href="#show:Executive?return=true""##),
            "{}",
            rebuilt_project.files.deck_html
        );
        assert!(
            rebuilt_project
                .files
                .deck_html
                .contains(r##"href="#show:Executive""##),
            "{}",
            rebuilt_project.files.deck_html
        );
    }

    #[test]
    fn kiosk_and_loop_settings_survive_pptx_round_trip() {
        use std::io::Read;

        let original = compile_source(
            r#"<deck kiosk="true" show-loop="true"><slide><h1>Welcome</h1></slide></deck>"#,
        );
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&original)).unwrap();
        let mut properties = String::new();
        zip.by_name("ppt/presProps.xml")
            .unwrap()
            .read_to_string(&mut properties)
            .unwrap();
        assert!(
            properties.contains(r#"<p:showPr loop="1"><p:kiosk/></p:showPr>"#),
            "{properties}"
        );

        let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
        assert!(
            project
                .files
                .deck_html
                .contains(r#"kiosk="true" show-loop="true""#),
            "{}",
            project.files.deck_html
        );
        let rebuilt = rebuild(&project);
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&rebuilt)).unwrap();
        let mut properties = String::new();
        zip.by_name("ppt/presProps.xml")
            .unwrap()
            .read_to_string(&mut properties)
            .unwrap();
        assert!(
            properties.contains(r#"<p:showPr loop="1"><p:kiosk/></p:showPr>"#),
            "{properties}"
        );
    }

    #[test]
    fn decompiles_core_custom_show_markup_from_independent_package() {
        use std::io::Write;

        let entries = [
            (
                "ppt/presentation.xml",
                r#"<?xml version="1.0" encoding="UTF-8"?><p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><p:sldIdLst><p:sldId id="901" r:id="rId1"/><p:sldId id="777" r:id="rId2"/><p:sldId id="1200" r:id="rId3"/></p:sldIdLst><p:sldSz cx="9144000" cy="5143500"/><p:notesSz cx="6858000" cy="9144000"/><p:custShowLst><p:custShow name="Executive" id="8"><p:sldLst><p:sld r:id="rId3"/><p:sld r:id="rId1"/><p:sld r:id="rId2"/></p:sldLst></p:custShow><p:custShow name="Appendix" id="19"><p:sldLst><p:sld r:id="rId2"/></p:sldLst></p:custShow></p:custShowLst></p:presentation>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide3.xml"/></Relationships>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/><p:sp><p:nvSpPr><p:cNvPr id="2" name="Run Executive"><a:hlinkClick r:id="" action="ppaction://customshow?id=8&amp;return=true"/></p:cNvPr><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="500000" cy="300000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"><a:hlinkClick r:id="" action="ppaction://customshow?id=19"/></a:rPr><a:t>Appendix</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
            ),
            (
                "ppt/slides/slide2.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/></p:spTree></p:cSld></p:sld>"#,
            ),
            (
                "ppt/slides/slide3.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr/><p:grpSpPr/></p:spTree></p:cSld></p:sld>"#,
            ),
        ];
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, contents) in entries {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        let pptx = zip.finish().unwrap().into_inner();

        let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(
            project
                .files
                .deck_html
                .contains(r#"<custom-show name="Executive" slides="3,1,2" />"#)
        );
        assert!(
            project
                .files
                .deck_html
                .contains(r#"<custom-show name="Appendix" slides="2" />"#)
        );
        assert!(
            project
                .files
                .deck_html
                .contains(r##"href="#show:Executive?return=true""##),
            "{}",
            project.files.deck_html
        );
        assert!(
            project
                .files
                .deck_html
                .contains(r##"href="#show:Appendix""##),
            "{}",
            project.files.deck_html
        );
    }

    #[test]
    fn in_memory_pptx_entrypoints_enforce_the_input_byte_budget() {
        let options = CompileOptions {
            limits: ResourceLimits {
                input_bytes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        options.run(|| {
            assert!(matches!(
                decompile_pptx_bytes(b"xx", &DecompileOptions::default()),
                Err(DecompileError::InvalidPptx(message))
                    if message.contains("input byte limit")
            ));
            assert!(matches!(
                decompile_template_artwork(b"xx"),
                Err(DecompileError::InvalidPptx(message))
                    if message.contains("input byte limit")
            ));
        });
    }

    #[test]
    fn test_ooxml_color_resolution_and_modifiers() {
        let theme = PptxTheme::default();
        let xml = parse_xml(r#"<a:solidFill><a:schemeClr val="accent1"><a:lumMod val="50000"/></a:schemeClr></a:solidFill>"#).unwrap();
        let c = theme.resolve_color(&xml).unwrap();
        // Accent1 is #0F62FE; lumMod 50% darkens it cleanly
        assert!(c.b > c.r);
        assert!(c.b < 254);

        let xml2 = parse_xml(r#"<a:solidFill><a:srgbClr val="FF8800"><a:alpha val="50000"/></a:srgbClr></a:solidFill>"#).unwrap();
        let c2 = theme.resolve_color(&xml2).unwrap();
        assert_eq!((c2.r, c2.g, c2.b), (255, 136, 0));
        assert!((c2.a - 0.5).abs() < 0.02);
    }

    #[test]
    fn test_roundtrip_hello_deck_all_modes() {
        let src = r#"<!doctype html>
<deck title="Roundtrip Test" size="16:9">
  <style>
    slide { padding: 32pt; gap: 16pt; background: #ffffff; }
    .card { background: #f4f4f4; border: 1pt solid #e0e0e0; border-radius: 8pt; padding: 16pt; }
  </style>
  <slide name="Intro" transition="fade">
    <notes>Speaker notes here</notes>
    <h1>Hello Presentlib</h1>
    <p>Testing <b>bold</b> and <i>italic</i> round-trip.</p>
    <grid columns="2" gap="16pt">
      <box class="card">
        <h2>Card One</h2>
        <p>First metric value.</p>
      </box>
      <box class="card">
        <h2>Card Two</h2>
        <p>Second metric value.</p>
      </box>
    </grid>
  </slide>
</deck>"#;

        let deck = parse_deck_str(src, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let pptx = render_pptx_bytes(&laid, None).unwrap();

        for mode in [
            LayoutMode::Hybrid,
            LayoutMode::HybridWithExactOverrides,
            LayoutMode::Exact,
        ] {
            let tmp = std::env::temp_dir().join(format!("presentlib_rt_{mode:?}"));
            let _ = std::fs::remove_dir_all(&tmp);
            let in_pptx = tmp.join("in.pptx");
            std::fs::create_dir_all(&tmp).unwrap();
            std::fs::write(&in_pptx, &pptx).unwrap();
            let out_dir = tmp.join("out");

            let report = decompile_pptx_file(
                &in_pptx,
                &out_dir,
                &DecompileOptions {
                    split_slides: false,
                    layout_mode: mode,
                    extract_data_js: true,
                    verify_roundtrip: true,
                },
            )
            .unwrap();

            assert_eq!(report.slide_count, 1);
            let rt = report.roundtrip.unwrap();
            assert!(rt.compile_ok, "mode {mode:?} failed: {:?}", rt.error);
            assert_eq!(rt.recompiled_slides, 1);
            assert!(
                rt.overall_text_retention_pct >= 95.0,
                "mode {mode:?} text retention too low: {}",
                rt.overall_text_retention_pct
            );
            if mode == LayoutMode::Exact || mode == LayoutMode::HybridWithExactOverrides {
                assert!(
                    rt.overall_mean_pos_drift_pt < 5.0,
                    "mode {mode:?} drift too high: {}",
                    rt.overall_mean_pos_drift_pt
                );
            }
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }

    #[test]
    fn test_roundtrip_chart_and_table() {
        let src = r##"<!doctype html>
<deck title="Data Slide" size="16:9">
  <slide name="Metrics">
    <h1>Quarterly Results</h1>
    <chart kind="column" title="Revenue" show-values="true">
      <categories>Q1, Q2, Q3, Q4</categories>
      <series name="2026" color="#0F62FE" values="10, 20, 35, 50">
        <error-bars type="custom" plus="1, 2, 3, 4" minus="0.5, 1, 1.5, 2" />
      </series>
      <series name="2025" values="8, 15, 20, 30">
        <error-bars type="percentage" value="5" />
      </series>
      <data-table />
    </chart>
    <table borders="horizontal" header-fill="#0F62FE" zebra="true">
      <tr><th>Region</th><th>Sales</th></tr>
      <tr><td>North</td><td>120</td></tr>
      <tr><td>South</td><td>95</td></tr>
    </table>
  </slide>
</deck>"##;

        let deck = parse_deck_str(src, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let pptx = render_pptx_bytes(&laid, None).unwrap();

        let proj = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert_eq!(proj.report.stats.charts, 1);
        assert_eq!(proj.report.stats.tables, 1);
        assert!(proj.files.data_js.is_some());
        assert!(proj.files.deck_html.contains("<chart"));
        assert!(proj.files.deck_html.contains("<error-bars type=\"custom\""));
        assert!(proj.files.deck_html.contains("plus=\"1,2,3,4\""));
        assert!(proj.files.deck_html.contains("minus=\"0.5,1,1.5,2\""));
        assert!(
            proj.files
                .deck_html
                .contains("<error-bars type=\"percentage\" value=\"5\"")
        );
        assert!(proj.files.deck_html.contains("<data-table />"));
        assert!(proj.files.deck_html.contains("<table"));
    }

    #[test]
    fn rowspan_zero_survives_native_table_decompile_and_rebuild() {
        let src = r#"<deck><slide><table>
          <tbody>
            <tr><td rowspan="0">Group</td><td colspan="2">First row</td></tr>
            <tr><td colspan="2">Second row</td></tr>
          </tbody>
        </table></slide></deck>"#;
        let original = compile_source(src);
        let original_xml = slide_xml(&original, 1);
        assert!(original_xml.contains("rowSpan=\"2\""), "{original_xml}");
        assert!(original_xml.contains("gridSpan=\"2\""), "{original_xml}");

        let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
        assert!(project.files.deck_html.contains("rowspan=\"2\""));
        let html = project
            .files
            .deck_html
            .lines()
            .filter(|line| !line.trim_start().starts_with("<link") && !line.contains("<script src"))
            .collect::<Vec<_>>()
            .join("\n");
        let rebuilt = compile_source(&html);
        let rebuilt_xml = slide_xml(&rebuilt, 1);
        assert!(rebuilt_xml.contains("rowSpan=\"2\""), "{rebuilt_xml}");
        assert!(rebuilt_xml.contains("gridSpan=\"2\""), "{rebuilt_xml}");
    }

    #[test]
    fn test_roundtrip_native_chartex_kinds_and_waterfall_totals() {
        use std::io::Read;
        let src = r##"<!doctype html><deck title="ChartEx"><slide name="Ex">
          <chart kind="waterfall" title="Cash Flow"><item label="Opening" value="100" total="true"></item><item label="Gain" value="25"></item><item label="Closing" value="125" total="true"></item></chart>
          <chart kind="funnel"><item label="Lead" value="100"></item><item label="Won" value="30"></item></chart>
          <chart kind="treemap"><item label="A" value="3" path="Group/West/A"></item><item label="B" value="5" path="Group/B"></item></chart>
        </slide></deck>"##;
        let deck = parse_deck_str(src, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let pptx = render_pptx_bytes(&laid, None).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&pptx)).unwrap();
        let mut types = String::new();
        zip.by_name("[Content_Types].xml")
            .unwrap()
            .read_to_string(&mut types)
            .unwrap();
        assert_eq!(
            types
                .matches("application/vnd.ms-office.chartex+xml")
                .count(),
            3
        );
        for i in 1..=3 {
            let mut xml = String::new();
            zip.by_name(&format!("ppt/charts/chartEx{i}.xml"))
                .unwrap()
                .read_to_string(&mut xml)
                .unwrap();
            assert!(xml.contains("/chartex") && xml.contains("<cx:externalData"));
            assert!(zip.by_name(&format!("ppt/charts/style{i}.xml")).is_ok());
            assert!(zip.by_name(&format!("ppt/charts/colors{i}.xml")).is_ok());
            if i == 3 {
                assert!(xml.contains(r#"<cx:pt idx="0">A</cx:pt><cx:pt idx="1"></cx:pt>"#));
                assert!(xml.contains(r#"<cx:pt idx="0">West</cx:pt><cx:pt idx="1">B</cx:pt>"#));
                assert!(
                    xml.contains(r#"<cx:pt idx="0">Group</cx:pt><cx:pt idx="1">Group</cx:pt>"#)
                );
            }
            let mut workbook = Vec::new();
            zip.by_name(&format!("ppt/embeddings/chart{i}.xlsx"))
                .unwrap()
                .read_to_end(&mut workbook)
                .unwrap();
            assert!(!workbook.is_empty());
        }
        let proj = decompile_pptx_bytes(
            &pptx,
            &DecompileOptions {
                extract_data_js: false,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(proj.report.stats.charts, 3);
        assert!(proj.files.deck_html.contains("kind=\"waterfall\""));
        assert!(proj.files.deck_html.contains("title=\"Cash Flow\""));
        assert!(proj.files.deck_html.contains("total=\"true\""));
        assert!(proj.files.deck_html.contains("path=\"Group/West/A\""));
        assert!(proj.files.deck_html.contains("path=\"Group/B\""));
        assert!(
            proj.files.deck_html.contains("kind=\"funnel\"")
                && proj.files.deck_html.contains("kind=\"treemap\"")
        );

        let source_dir =
            std::env::temp_dir().join(format!("presentlib_chartex_rt_{}", std::process::id()));
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::write(source_dir.join("styles.css"), &proj.files.styles_css).unwrap();
        let rebuilt_deck = parse_deck_str(&proj.files.deck_html, Some(&source_dir)).unwrap();
        let rebuilt_layout = layout_deck(&style_deck(&rebuilt_deck));
        let rebuilt_pptx = render_pptx_bytes(&rebuilt_layout, None).unwrap();
        let rebuilt = decompile_pptx_bytes(&rebuilt_pptx, &DecompileOptions::default()).unwrap();
        assert_eq!(rebuilt.report.stats.charts, 3);
        assert!(rebuilt.files.deck_html.contains("total=\"true\""));
        assert!(rebuilt.files.deck_html.contains("path=\"Group/West/A\""));
        std::fs::remove_dir_all(source_dir).unwrap();
    }

    #[test]
    fn test_roundtrip_smartart() {
        let src = r##"<!doctype html>
<deck title="SmartArt Deck" size="16:9">
  <slide name="Flow" padding="24pt" gap="12pt">
    <h1>Architecture</h1>
    <smartart type="chevron" height="120pt">
      <item title="Ingest">Parse HTML &amp; CSS</item>
      <item title="Layout">Compute geometry</item>
      <item title="Export">Emit OOXML</item>
    </smartart>
    <smartart type="org-chart" height="220pt">
      <item title="CEO">
        <item title="CTO" />
        <item title="CPO" />
      </item>
    </smartart>
  </slide>
</deck>"##;

        let deck = parse_deck_str(src, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let pptx = render_pptx_bytes(&laid, None).unwrap();

        let proj = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert_eq!(proj.report.stats.smartart, 2);
        assert!(proj.files.deck_html.contains("<smartart type=\"chevron\""));
        assert!(
            proj.files
                .deck_html
                .contains("<smartart type=\"org-chart\"")
        );
        assert!(proj.files.deck_html.contains("Ingest"));
        assert!(proj.files.deck_html.contains("CEO"));
        assert!(proj.files.deck_html.contains("CTO"));
    }

    #[test]
    fn test_roundtrip_v02_features() {
        let src = r##"<!doctype html>
<deck title="v0.2 Roundtrip" size="16:9">
  <style>
    .dashed { border: 1.5pt dashed #333333; padding: 10pt; }
    .spaced { letter-spacing: 1.5pt; }
  </style>
  <slide name="Overview" transition="morph" padding="24pt" gap="12pt">
    <p class="spaced" animate="fade"><s>Old</s> <mark>New</mark> <a href="#slide-2">Next</a></p>
    <p class="dashed" animate="fly-in" animate-dir="right" animate-trigger="with-previous" animate-delay="150ms">Animated text</p>
    <chart kind="combo" categories="Q1, Q2, Q3" height="220pt">
      <series name="Rev" kind="column" values="10, 25, 40">
        <trendline type="linear" display-r2 />
      </series>
      <series name="Pct" kind="line" axis="right" values="5, 12, 18" />
    </chart>
  </slide>
  <slide name="Details" padding="24pt">
    <p>Second slide</p>
  </slide>
</deck>"##;

        let deck = parse_deck_str(src, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let pptx = render_pptx_bytes(&laid, None).unwrap();

        let proj = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(proj.files.deck_html.contains("transition=\"morph\""));
        assert!(proj.files.deck_html.contains("<s>Old</s>"));
        assert!(proj.files.deck_html.contains("<mark bg="));
        assert!(proj.files.deck_html.contains("href=\"#slide-2\""));
        assert!(proj.files.deck_html.contains("<chart kind=\"combo\""));
        assert!(proj.files.deck_html.contains("axis=\"right\""));
        assert!(proj.files.deck_html.contains("<trendline type=\"linear\""));
        assert!(proj.files.styles_css.contains("dashed"));
        assert!(proj.files.styles_css.contains("letter-spacing: 1.5pt"));
        assert!(
            proj.files
                .deck_html
                .contains("animate-trigger=\"with-previous\"")
        );
    }

    #[test]
    fn text_warp_presets_and_adjustments_survive_roundtrip() {
        for (preset, drawingml) in [("arch-up", "textArchUp"), ("arch-down", "textArchDown")] {
            let source = format!(
                r#"<deck><slide><p text-warp="{preset}" text-warp-adjustment="adj=42%">Warped title</p></slide></deck>"#
            );
            let original = compile_source(&source);
            let original_xml = slide_xml(&original, 1);
            assert!(original_xml.contains(&format!(r#"<a:prstTxWarp prst="{drawingml}">"#)));
            assert!(original_xml.contains(r#"<a:gd name="adj" fmla="val 42000"/>"#));

            let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
            let warp_attr = format!(r#"text-warp="{preset}""#);
            let adjustment_attr = r#"text-warp-adjustment="adj=42%""#;
            assert_eq!(project.files.deck_html.matches(&warp_attr).count(), 1);
            assert_eq!(project.files.deck_html.matches(adjustment_attr).count(), 1);

            let rebuilt_xml = slide_xml(&rebuild(&project), 1);
            assert!(rebuilt_xml.contains(&format!(r#"<a:prstTxWarp prst="{drawingml}">"#)));
            assert!(rebuilt_xml.contains(r#"<a:gd name="adj" fmla="val 42000"/>"#));
        }
    }

    #[test]
    fn test_roundtrip_sections_notes_and_metadata() {
        let src = r##"<!doctype html>
<deck title="Meta Deck" author="Bob" company="Widgets Inc" subject="Roadmap" size="16:9">
  <section name="Part A">
    <slide name="S1" padding="24pt">
      <h1>First</h1>
      <notes>
        <p>Intro <b>bold</b> note</p>
        <ul><li>Bullet A</li></ul>
      </notes>
    </slide>
  </section>
  <section name="Part B">
    <slide name="S2" padding="24pt">
      <h1>Second</h1>
    </slide>
  </section>
</deck>"##;
        let deck = parse_deck_str(src, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let pptx = render_pptx_bytes(&laid, None).unwrap();

        let proj = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(proj.files.deck_html.contains("author=\"Bob\""));
        assert!(proj.files.deck_html.contains("company=\"Widgets Inc\""));
        assert!(proj.files.deck_html.contains("subject=\"Roadmap\""));
        assert!(proj.files.deck_html.contains("<section name=\"Part A\">"));
        assert!(proj.files.deck_html.contains("<section name=\"Part B\">"));
        assert!(proj.files.deck_html.contains("<b>bold</b>"));
        assert!(proj.files.deck_html.contains("<li>Bullet A</li>"));
    }

    #[test]
    fn test_roundtrip_visuals_svg_gradients_rounded_img_and_media() {
        let dir = std::env::temp_dir().join(format!("presentlib-v021-dec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.png"), TEST_PNG).unwrap();
        std::fs::write(dir.join("v.mp4"), b"fake-video").unwrap();

        let src = r##"<!doctype html>
<deck title="Visuals RT" size="16:9">
  <style>
    .rad { background: radial-gradient(circle at 50% 50%, #ff0000 0%, #0000ff 100%); }
    .rnd { border-radius: 12pt; }
  </style>
  <slide padding="24pt" gap="12pt">
    <box class="rad" width="120pt" height="60pt"><p>R</p></box>
    <img class="rnd" src="p.png" width="80pt" height="60pt" />
    <icon name="rocket" width="32pt" height="32pt" />
    <video src="v.mp4" width="160pt" height="90pt" />
  </slide>
</deck>"##;

        let deck = parse_deck_str(src, Some(&dir)).unwrap();
        let styled = style_deck(&deck);
        let laid = presentlib_layout::layout_deck_with(
            &styled,
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let pptx = render_pptx_bytes(&laid, Some(&dir)).unwrap();
        let proj = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(proj.files.styles_css.contains("radial-gradient("));
        assert!(proj.files.styles_css.contains("border-radius: 12pt"));
        assert!(proj.files.deck_html.contains("<video "));
        assert!(proj.assets.iter().any(|a| a.rel_path.ends_with(".svg")));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn literal_template_braces_survive_decompile_and_a_scripted_rebuild() {
        // The emitter writes `{{` in text as `&#123;&#123;`. A rebuild with the script engine on
        // must show it, not evaluate it.
        let src = r#"<deck size="16:9"><slide>
            <p>Hello &#123;{ r.name }}</p>
            <codeblock>Code {{ r.name }}</codeblock>
        </slide></deck>"#;
        let pptx = render_pptx_bytes(
            &layout_deck(&style_deck(&parse_deck_str(src, None).unwrap())),
            None,
        )
        .unwrap();
        let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        let html = &project.files.deck_html;
        assert!(html.contains("&#123;&#123; r.name }}"), "{html}");
        // Parse from memory: drop the links to the emitted styles.css and data.js files.
        let html = html
            .lines()
            .filter(|line| !line.trim_start().starts_with("<link") && !line.contains("<script src"))
            .collect::<Vec<_>>()
            .join("\n");
        let rebuilt = parse_deck_str(&html, None).unwrap();
        let rebuilt = render_pptx_bytes(&layout_deck(&style_deck(&rebuilt)), None).unwrap();
        let xml = slide_xml(&rebuilt, 1);
        assert!(xml.contains("Hello {{ r.name }}"), "{xml}");
        assert!(xml.contains("Code {{ r.name }}"), "{xml}");
    }

    fn compile_source(html: &str) -> Vec<u8> {
        let deck = parse_deck_str(html, None).unwrap();
        render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).unwrap()
    }

    #[test]
    fn imported_text_warp_and_adjustments_round_trip_from_independent_ooxml_fixture() {
        use std::io::Write;
        let entries = [
            (
                "[Content_Types].xml",
                r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/><Override PartName="/ppt/slides/slide1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/></Types>"#,
            ),
            (
                "_rels/.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/></Relationships>"#,
            ),
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst><p:sldSz cx="9144000" cy="5143500"/></p:presentation>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide1.xml"/></Relationships>"#,
            ),
            (
                "ppt/slides/slide1.xml",
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr><p:sp><p:nvSpPr><p:cNvPr id="2" name="Arched title"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="914400" y="914400"/><a:ext cx="3657600" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr wrap="square"><a:prstTxWarp prst="textArchDown"><a:avLst><a:gd name="adj" fmla="val 42000"/><a:gd name="adj2" fmla="val 77000"/></a:avLst></a:prstTxWarp></a:bodyPr><a:lstStyle/><a:p><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Imported curve</a:t></a:r><a:endParaRPr lang="en-US"/></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#,
            ),
        ];
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, contents) in entries {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(contents.as_bytes()).unwrap();
        }
        let original = zip.finish().unwrap().into_inner();
        let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
        assert!(
            project.files.deck_html.contains(r#"text-warp="arch-down""#),
            "{}",
            project.files.deck_html
        );
        assert!(
            project
                .files
                .deck_html
                .contains(r#"text-warp-adjustment="adj=42%,adj2=77%""#),
            "{}",
            project.files.deck_html
        );
        let rebuilt = rebuild(&project);
        let xml = slide_xml(&rebuilt, 1);
        assert!(xml.contains(r#"<a:prstTxWarp prst="textArchDown"><a:avLst><a:gd name="adj" fmla="val 42000"/><a:gd name="adj2" fmla="val 77000"/></a:avLst></a:prstTxWarp>"#), "{xml}");
    }

    fn slide_xml(pptx: &[u8], slide: usize) -> String {
        use std::io::Read;

        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(pptx)).unwrap();
        let mut xml = String::new();
        zip.by_name(&format!("ppt/slides/slide{slide}.xml"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    }

    fn rebuild(project: &DecompiledProject) -> Vec<u8> {
        let html = project.files.deck_html.replace(
            r#"<link rel="stylesheet" href="styles.css" />"#,
            &format!("<style>{}</style>", project.files.styles_css),
        );
        compile_source(&html)
    }

    #[test]
    fn aligned_slot_preserves_native_tabs_and_paragraph_spacing() {
        let bytes = compile_source(
            r#"<deck><slide>
          <p style="font-size:20pt"><p>Before</p>
            <math size="26" margin-top="7pt" margin-bottom="9pt">\begin{aligned}A_0&amp;=x\\A_{k+1}&amp;=y\\&amp;\quad+q\end{aligned}</math>
            <p>After</p></p>
        </slide></deck>"#,
        );
        let project = decompile_pptx_bytes(
            &bytes,
            &DecompileOptions {
                layout_mode: LayoutMode::Exact,
                ..Default::default()
            },
        )
        .unwrap();
        let html = &project.files.deck_html;
        let equation = html
            .split_once("<math")
            .unwrap()
            .1
            .split_once("</math>")
            .unwrap()
            .0;
        assert_eq!(
            equation,
            r#" size="26" margin-top="7pt" margin-bottom="9pt">\begin{aligned}{A }_{0 } &amp;= x  \\ {A }_{k + 1 } &amp;= y  \\ &amp;\quad  + q \end{aligned}"#
        );
        for data in [&bytes, &rebuild(&project)] {
            let xml = slide_xml(data, 1);
            assert_eq!(xml.matches("<m:t>&amp;</m:t>").count(), 3, "{xml}");
            assert!(xml.contains(r#"<a:spcBef><a:spcPts val="700"/>"#));
            assert!(xml.contains(r#"<a:spcAft><a:spcPts val="900"/>"#));
        }
    }

    #[test]
    fn freeform_native_paths_survive_hybrid_and_exact_roundtrips() {
        let source = r##"<deck><slide>
            <shape id="freeform" width="180pt" height="100pt" bg="#102030" line="#405060" freeform-geometry='{"paths":[{"width":200,"height":100,"commands":[{"move":[-5,10]},{"line":[20,20]},{"quadratic":[[30,10],[40,50]]},{"cubic":[[50,10],[90,40],[100,0]]},"close"]},{"width":200,"height":100,"no_fill":true,"no_stroke":true,"commands":[{"move":[100,50]},{"line":[200,100]}]}]}'/>
            <p x="20pt" y="40pt" width="80pt">Above shape</p>
        </slide></deck>"##;
        let original = compile_source(source);
        let before = slide_xml(&original, 1);
        let geom = |xml: &str| {
            let start = xml
                .find("<a:custGeom>")
                .unwrap_or_else(|| panic!("Missing custom geometry: {xml}"));
            let end = xml[start..]
                .find("</a:custGeom>")
                .unwrap_or_else(|| panic!("Missing custom geometry end: {xml}"))
                + "</a:custGeom>".len();
            xml[start..start + end].to_owned()
        };
        let expected = geom(&before);
        for layout_mode in [LayoutMode::Hybrid, LayoutMode::Exact] {
            let project = decompile_pptx_bytes(
                &original,
                &DecompileOptions {
                    layout_mode,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                project
                    .report
                    .warnings
                    .iter()
                    .all(|warning| warning.ooxml_tag != "a:custGeom")
            );
            assert!(project.files.deck_html.contains("freeform-geometry="));
            let after = slide_xml(&rebuild(&project), 1);
            assert_eq!(geom(&after), expected);
            for color in ["102030", "405060"] {
                assert!(before.contains(color) && after.contains(color));
            }
        }
    }

    #[test]
    fn unsupported_optional_custom_geometry_metadata_warns_but_keeps_the_path() {
        let source = r##"<deck><slide>
            <shape id="path" width="120pt" height="80pt" bg="#123456"
              freeform-geometry='{"paths":[{"width":200,"height":100,"commands":[{"move":[0,0]},{"quadratic":[[100,0],[200,100]]},"close"]}]}' />
        </slide></deck>"##;
        let original = compile_source(source);
        let modified = edit_slide_xml(&original, |xml| {
            xml.replace(
                "<a:rect",
                "<a:cxnLst><a:cxn unsupported=\"true\"><a:pos x=\"0\" y=\"0\"/></a:cxn></a:cxnLst><a:rect",
            )
        });
        let project = decompile_pptx_bytes(&modified, &DecompileOptions::default()).unwrap();
        let warning = project
            .report
            .warnings
            .iter()
            .find(|warning| warning.ooxml_tag == "a:custGeom")
            .expect("unsupported optional geometry metadata is diagnosed");
        assert!(warning.message.contains("valid path geometry was retained"));
        assert!(project.files.deck_html.contains("freeform-geometry="));
        let rebuilt = rebuild(&project);
        assert!(slide_xml(&rebuilt, 1).contains("<a:quadBezTo>"));
    }

    fn edit_slide_xml(pptx: &[u8], edit: impl FnOnce(String) -> String) -> Vec<u8> {
        use std::io::{Read, Write};

        let mut source = zip::ZipArchive::new(std::io::Cursor::new(pptx)).unwrap();
        let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut edit = Some(edit);
        for index in 0..source.len() {
            let mut entry = source.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "ppt/slides/slide1.xml" {
                bytes = edit.take().unwrap()(String::from_utf8(bytes).unwrap()).into_bytes();
            }
            output
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            output.write_all(&bytes).unwrap();
        }
        output.finish().unwrap().into_inner()
    }

    #[test]
    fn custom_geometry_guides_and_adjustment_handles_survive_roundtrip() {
        let source = r##"<deck><slide>
            <shape id="guided" width="180pt" height="100pt"
                freeform-geometry='{"paths":[{"width":200,"height":100,"commands":[{"move":[0,0]},{"line":[200,0]},{"line":[200,100]},"close"]}]}'
                native-geometry='{"adjustments":[{"name":"adj1","formula":"val 50000"}],"guides":[{"name":"x1","formula":"*/ w adj1 100000"}],"handles":[{"kind":"xy","gd_ref_x":"adj1","min_x":"0","max_x":"100000","gd_ref_y":"adj1","position":{"x":"x1","y":"50"}},{"kind":"polar","gd_ref_r":"adj1","min_r":"0","max_r":"200","gd_ref_ang":"adj1","min_ang":"0","max_ang":"21600000","position":{"x":"100","y":"50"}}]}' />
        </slide></deck>"##;
        let original = compile_source(source);
        let geom = |xml: &str| {
            let start = xml
                .find("<a:custGeom>")
                .unwrap_or_else(|| panic!("Missing custom geometry: {xml}"));
            let end = xml[start..]
                .find("</a:custGeom>")
                .unwrap_or_else(|| panic!("Missing custom geometry end: {xml}"))
                + "</a:custGeom>".len();
            xml[start..start + end].to_owned()
        };
        let expected = geom(&slide_xml(&original, 1));
        let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
        assert!(
            project
                .report
                .warnings
                .iter()
                .all(|warning| warning.ooxml_tag != "a:custGeom"),
            "{:?}",
            project.report.warnings
        );
        assert!(project.files.deck_html.contains("native-geometry="));
        assert_eq!(geom(&slide_xml(&rebuild(&project), 1)), expected);
    }

    #[test]
    fn polygon_picture_roundtrip_keeps_crop_and_editable_geometry() {
        let dir =
            std::env::temp_dir().join(format!("presentlib-picture-polygon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("picture.png"), TEST_PNG).unwrap();
        let html = r#"<deck><slide><img src="picture.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-polygon="200,100 100,0 200,50 100,100 0,50"/><img src="picture.png" x="300pt" y="60pt" width="100pt" height="100pt" style="border-radius:50pt"/></slide></deck>"#;
        let deck = parse_deck_str(html, Some(&dir)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let original = render_pptx_bytes(&layout, Some(&dir)).unwrap();
        let project = decompile_pptx_bytes(
            &original,
            &DecompileOptions {
                layout_mode: LayoutMode::Exact,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            !project
                .report
                .warnings
                .iter()
                .any(|w| w.ooxml_tag == "a:custGeom"),
            "{:?}",
            project.report.warnings
        );
        assert!(
            project
                .files
                .deck_html
                .contains("mask-polygon=\"200,100 100,0 200,50 100,100 0,50\"")
        );
        for asset in &project.assets {
            let path = dir.join(&asset.rel_path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &asset.bytes).unwrap();
        }
        let source = project.files.deck_html.replace(
            r#"<link rel="stylesheet" href="styles.css" />"#,
            &format!("<style>{}</style>", project.files.styles_css),
        );
        let deck = parse_deck_str(&source, Some(&dir)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let rebuilt = render_pptx_bytes(&layout, Some(&dir)).unwrap();
        let xml = slide_xml(&rebuilt, 1);
        assert!(
            xml.contains(r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#),
            "{xml}"
        );
        assert!(xml.contains(r#"<a:path w="200" h="100">"#), "{xml}");
        assert!(xml.contains(r#"<a:prstGeom prst="ellipse""#), "{xml}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn numeric_picture_arc_masks_round_trip_sweep_crop_and_native_editability() {
        let dir =
            std::env::temp_dir().join(format!("presentlib-picture-arcto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("picture.png"), TEST_PNG).unwrap();
        let html = r#"<deck><slide><img src="picture.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 100,0 A 100,50,0,5400000 L 0,50 L 0,0 Z"/><img src="picture.png" x="300pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 200,50 A 100,50,0,-5400000 L 100,0 L 100,100 Z"/><img src="picture.png" x="550pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 200,50 A 100,50,0,21600000 Z"/></slide></deck>"#;
        let deck = parse_deck_str(html, Some(&dir)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let original = render_pptx_bytes(&layout, Some(&dir)).unwrap();
        let original_xml = slide_xml(&original, 1);
        assert!(original_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="5400000"/>"#));
        assert!(original_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="-5400000"/>"#));
        assert!(original_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="21600000"/>"#));

        let project = decompile_pptx_bytes(
            &original,
            &DecompileOptions {
                layout_mode: LayoutMode::Exact,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            !project
                .report
                .warnings
                .iter()
                .any(|warning| warning.ooxml_tag == "a:custGeom"),
            "{:?}",
            project.report.warnings
        );
        assert!(project.files.deck_html.contains("A 100,50,0,5400000"));
        assert!(project.files.deck_html.contains("A 100,50,0,-5400000"));
        assert!(project.files.deck_html.contains("A 100,50,0,21600000"));

        for asset in &project.assets {
            let path = dir.join(&asset.rel_path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &asset.bytes).unwrap();
        }
        let source = project.files.deck_html.replace(
            r#"<link rel="stylesheet" href="styles.css" />"#,
            &format!("<style>{}</style>", project.files.styles_css),
        );
        let deck = parse_deck_str(&source, Some(&dir)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&dir),
                ..Default::default()
            },
        );
        let rebuilt = render_pptx_bytes(&layout, Some(&dir)).unwrap();
        let rebuilt_xml = slide_xml(&rebuilt, 1);
        assert_eq!(rebuilt_xml.matches("<p:pic>").count(), 3, "{rebuilt_xml}");
        assert!(rebuilt_xml.contains(r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#));
        assert!(rebuilt_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="5400000"/>"#));
        assert!(rebuilt_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="-5400000"/>"#));
        assert!(rebuilt_xml.contains(r#"<a:arcTo wR="100" hR="50" stAng="0" swAng="21600000"/>"#));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn editable_equations_keep_their_native_animation_targets() {
        let original = compile_source(
            r#"<deck><slide>
                <math width="328pt" height="84pt" style="
                     font-size: 32pt; color: #126464;
                     animation: pptx-entrance-zoom 220ms 100ms, pptx-exit-fade 290ms;
                     animation-trigger: with-previous, after-previous">
                   x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
                </math>
                <p animate="fade">Yield <m>r_{i+1}</m>, adjusted.</p>
                <math animate="appear">\sum_{i=1}^{N} x_i + 1</math>
            </slide></deck>"#,
        );
        let project = decompile_pptx_bytes(
            &original,
            &DecompileOptions {
                layout_mode: LayoutMode::Exact,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            project.report.warnings.is_empty(),
            "{:?}",
            project.report.warnings
        );
        assert_eq!(project.report.stats.animations, 4);
        assert!(project.files.deck_html.contains("<math "));
        assert!(project.files.deck_html.contains("<m>"));
        let rebuilt = rebuild(&project);
        let original_xml = slide_xml(&original, 1);
        let rebuilt_xml = slide_xml(&rebuilt, 1);
        let native_math = |xml: &str| {
            xml.match_indices("<m:oMath>")
                .map(|(start, _)| xml[start..].split_once("</m:oMath>").unwrap().0.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(native_math(&original_xml), native_math(&rebuilt_xml));

        let root = parse_xml(&rebuilt_xml).unwrap();
        let shapes = root.child("cSld").unwrap().child("spTree").unwrap();
        let equation_id = shapes
            .children_named("sp")
            .map(|sp| sp.child("nvSpPr").unwrap().child("cNvPr").unwrap())
            .find(|props| props.attr("name") == Some("math"))
            .unwrap()
            .attr("id")
            .unwrap();
        let timeline = animations::parse_timeline(&root, (960.0, 540.0));
        let equation_steps = &timeline.effects[&equation_id.parse().unwrap()];
        assert_eq!(equation_steps.len(), 2);
        assert_eq!(equation_steps[0].effect, "entrance-zoom");
        assert_eq!(equation_steps[0].duration_ms, Some(220));
        assert_eq!(equation_steps[0].delay_ms, Some(100));
        assert_eq!(equation_steps[1].effect, "exit-fade");
        assert_eq!(equation_steps[1].duration_ms, Some(290));
        assert!(
            animations::parse_animations(&root)
                .values()
                .any(|animation| animation.kind == presentlib_ir::AnimationKind::Appear)
        );
    }

    #[test]
    fn round_trip_keeps_small_preset_and_independent_corner_radii() {
        let original = compile_source(
            r#"<deck><slide>
                <box x="0pt" y="0pt" width="960pt" height="540pt" bg="white"
                     style="border-radius: 12pt 4pt 0pt 30pt / 6pt 15pt 0pt 20pt" />
                <shape kind="rounded" x="60pt" y="30pt" width="85pt" height="37pt"
                       bg="red" corner-adjustment="1%" />
                <shape kind="rounded" x="160pt" y="30pt" width="85pt" height="37pt"
                       bg="red" corner-adjustment="0%" />
                <p x="60pt" y="90pt" style="width: 90pt; height: 42pt;
                    background: red; border-radius: 0.1pt">Label</p>
            </slide></deck>"#,
        );
        for layout_mode in [LayoutMode::Exact, LayoutMode::Hybrid] {
            let project = decompile_pptx_bytes(
                &original,
                &DecompileOptions {
                    layout_mode,
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                project
                    .files
                    .styles_css
                    .contains("border-radius: 12pt 4pt 0pt 30pt / 6pt 15pt 0pt 20pt"),
                "{layout_mode:?}"
            );
            if layout_mode == LayoutMode::Exact {
                let rebuilt = rebuild(&project);
                let root = parse_xml(&slide_xml(&rebuilt, 1)).unwrap();
                let mut guides = Vec::new();
                root.find_all_descendants("gd", &mut guides);
                let adjustments: Vec<_> = guides.iter().filter_map(|gd| gd.attr("fmla")).collect();
                assert_eq!(adjustments, ["val 1000", "val 0", "val 238"]);
            }
        }
    }

    #[test]
    fn decompile_hardening_guards_hostile_inputs() {
        // 1. Non-ASCII 6-byte hex in parse_hex6 does not panic
        assert_eq!(theme::parse_hex6("€€"), None);
        assert_eq!(theme::parse_hex6("a€bb"), None);

        // 2. html_attr_escape neutralizes {{ expr }} and css_escape strips newlines
        assert_eq!(
            emit::format::html_attr_escape("{{ 1 + 1 }}"),
            "&#123;&#123; 1 + 1 }}"
        );
        assert_eq!(emit::format::css_escape("a\nb\"c\\d"), "a b\\\"c\\\\d");

        // 3. XML depth limit rejects deep nesting instead of stack overflowing
        let deep = format!("{}<x/>{}", "<a>".repeat(400), "</a>".repeat(400));
        assert!(parse_xml(&deep).is_err());

        // 4. Huge ptCount in ChartEx is capped without OOM
        let cx_xml = parse_xml(
            r#"<chartData><data><strDim><lvl ptCount="9223372036854775807"><pt idx="0">A</pt></lvl></strDim><numDim><lvl ptCount="9223372036854775807"><pt idx="0">10</pt></lvl></numDim></data></chartData>"#,
        )
        .unwrap();
        let _ = cx_xml;

        // 5. Cross-run `{{ ... }}` split across adjacent OOXML runs is neutralized
        let spans = vec![
            presentlib_ir::RichSpan::plain("{"),
            presentlib_ir::RichSpan::plain("{ loadJSON('secret.json') }}"),
        ];
        let rendered = emit::rich_text_preview(&spans);
        assert!(!rendered.contains("{{"));
        assert!(rendered.contains("&#123;&#123;"));

        // 6. verify_roundtrip disables script execution even when compiled output contains scripts
        let dir =
            std::env::temp_dir().join(format!("presentlib_verify_noscript_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let deck_path = dir.join("deck.html");
        std::fs::write(
            &deck_path,
            "<deck><script>throw new Error('scripts must be off');</script><slide><p>ok</p></slide></deck>",
        )
        .unwrap();
        let report = verify_roundtrip(&deck_path, &[]);
        assert!(report.compile_ok, "{:?}", report.error);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
