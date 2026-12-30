use std::io::{Cursor, Read, Write};
use std::path::Path;

use presentlib_decompile::{DecompileOptions, decompile_pptx_bytes};
use presentlib_ir::captions::{CaptionPlacement, TRACK_NAMESPACE};
use presentlib_ir::{DiagnosticLevel, NodeKind};
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with};
use presentlib_parse::{parse_deck_file, parse_deck_str};
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const VTT: &[u8] = b"WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nLift-off\n";
const DECK: &str = r#"<deck><slide><video src="clip.mp4" caption-placement="slide">
  <track kind="captions" src="english.vtt" srclang="en" label="English" default>
</video></slide></deck>"#;

fn layout(deck: &presentlib_ir::Deck, base_dir: &Path) -> LayoutDeck {
    layout_deck_with(
        &style_deck(deck),
        LayoutOptions {
            base_dir: Some(base_dir),
            ..Default::default()
        },
    )
}

fn media_placement(bytes: &[u8]) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut slide = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let document = roxmltree::Document::parse(&slide).unwrap();
    document
        .descendants()
        .find(|node| node.has_tag_name((TRACK_NAMESPACE, "tracksInfo")))
        .and_then(|node| node.attribute("displayLoc"))
        .unwrap()
        .to_owned()
}

fn replace_display_location(bytes: &[u8], value: &str) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == "ppt/slides/slide1.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let xml = xml.replace(r#"displayLoc="slide""#, &format!(r#"displayLoc="{value}""#));
            output
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn write_project_assets(project: &presentlib_decompile::DecompiledProject, root: &Path) {
    for asset in &project.assets {
        let path = root.join(&asset.rel_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &asset.bytes).unwrap();
    }
}

#[test]
fn slide_caption_placement_survives_native_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::write(root.join("clip.mp4"), b"fixture media").unwrap();
    std::fs::write(root.join("english.vtt"), VTT).unwrap();

    let deck = parse_deck_str(DECK, Some(root)).unwrap();
    let NodeKind::Media {
        caption_placement, ..
    } = &deck.slides[0].root.children()[0].kind
    else {
        panic!("expected video media");
    };
    assert_eq!(*caption_placement, CaptionPlacement::Slide);

    let laid = layout(&deck, root);
    assert!(laid.diagnostics.iter().any(|diagnostic| {
        diagnostic.level == DiagnosticLevel::Advisory
            && diagnostic.message.contains("caption-placement=\"slide\"")
    }));
    let original = render_pptx_bytes(&laid, Some(root)).unwrap();
    assert_eq!(media_placement(&original), "slide");

    let project = decompile_pptx_bytes(&original, &DecompileOptions::default()).unwrap();
    assert!(
        project.report.warnings.is_empty(),
        "{:?}",
        project.report.warnings
    );
    assert!(
        project
            .files
            .deck_html
            .contains(r#"caption-placement="slide""#)
    );
    write_project_assets(&project, root);
    std::fs::write(root.join("deck.html"), &project.files.deck_html).unwrap();
    std::fs::write(root.join("styles.css"), &project.files.styles_css).unwrap();
    let rebuilt_deck = parse_deck_file(&root.join("deck.html")).unwrap();
    let rebuilt = render_pptx_bytes(&layout(&rebuilt_deck, root), Some(root)).unwrap();
    assert_eq!(media_placement(&rebuilt), "slide");
}

#[test]
fn unsupported_native_caption_placement_warns_and_falls_back_to_media() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::write(root.join("clip.mp4"), b"fixture media").unwrap();
    std::fs::write(root.join("english.vtt"), VTT).unwrap();
    let original = render_pptx_bytes(
        &layout(&parse_deck_str(DECK, Some(root)).unwrap(), root),
        Some(root),
    )
    .unwrap();
    let unsupported = replace_display_location(&original, "window");

    let project = decompile_pptx_bytes(&unsupported, &DecompileOptions::default()).unwrap();
    let warning = project
        .report
        .warnings
        .iter()
        .find(|warning| warning.ooxml_tag == "p173:tracksInfo/@displayLoc")
        .unwrap();
    assert_eq!(
        warning.message,
        "Unsupported caption placement value `window`; expected `media` or `slide`; rebuilt tracks with `displayLoc=\"media\"`"
    );
    assert!(!project.files.deck_html.contains("caption-placement="));
    write_project_assets(&project, root);
    std::fs::write(root.join("deck.html"), &project.files.deck_html).unwrap();
    std::fs::write(root.join("styles.css"), &project.files.styles_css).unwrap();
    let rebuilt_deck = parse_deck_file(&root.join("deck.html")).unwrap();
    let rebuilt = render_pptx_bytes(&layout(&rebuilt_deck, root), Some(root)).unwrap();
    assert_eq!(media_placement(&rebuilt), "media");
}

#[test]
fn caption_placement_html_accepts_only_normative_values() {
    let invalid =
        r#"<deck><slide><video src="clip.mp4" caption-placement="window" /></slide></deck>"#;
    let error = parse_deck_str(invalid, None).unwrap_err().to_string();
    assert!(error.contains("caption-placement must be `media` or `slide`, got `window`"));
}
