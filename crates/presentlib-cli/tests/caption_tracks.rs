use std::io::{Cursor, Read};
use std::path::Path;

use presentlib_decompile::{DecompileOptions, decompile_pptx_bytes, decompile_pptx_file};
use presentlib_ir::captions::{TRACK_NAMESPACE, TRACK_RELATIONSHIP};
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with};
use presentlib_parse::{parse_deck_file, parse_deck_str};
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{
    SvgOptions,
    playback::{LayerMode, PlaybackSettings, prepare_playback_slide},
};

const VTT: &[u8] = b"WEBVTT\n\n00:00:00.000 --> 00:00:01.000\nLift-off\n";
const DECK: &str = r#"<deck><slide><video src="clip.mp4">
  <track kind="captions" src="english.vtt" srclang="en" label="English &amp; captions" default>
  <track kind="subtitles" src="french.vtt" srclang="fr" label="Français">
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

fn assert_native_tracks(bytes: &[u8]) {
    let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut part = |path: &str| {
        let mut text = String::new();
        package
            .by_name(path)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    };
    let types = part("[Content_Types].xml");
    assert!(types.contains(r#"Extension="vtt" ContentType="text/vtt""#));
    let slide = part("ppt/slides/slide1.xml");
    let slide_rels = part("ppt/slides/_rels/slide1.xml.rels");
    let rels = roxmltree::Document::parse(&slide_rels).unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    let list = doc
        .descendants()
        .find(|n| n.has_tag_name((TRACK_NAMESPACE, "tracksInfo")))
        .unwrap();
    assert_eq!(list.attribute("displayLoc"), Some("media"));
    assert_eq!(
        list.parent().unwrap().parent().unwrap().tag_name().name(),
        "extLst"
    );
    assert_eq!(
        list.parent()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .tag_name()
            .name(),
        "media"
    );
    let tracks: Vec<_> = list
        .descendants()
        .filter(|node| node.has_tag_name((TRACK_NAMESPACE, "track")))
        .collect();
    assert_eq!(tracks.len(), 2);
    assert_ne!(tracks[0].attribute("id"), tracks[1].attribute("id"));
    for (track, language, label) in [
        (tracks[0], "en", "English & captions"),
        (tracks[1], "fr", "Français"),
    ] {
        assert_eq!(track.attribute("label"), Some(label));
        assert_eq!(track.attribute("lang"), Some(language));
        let rid = track.attribute((
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
            "embed",
        ));
        let rel = rels
            .descendants()
            .find(|relation| {
                relation.has_tag_name("Relationship") && relation.attribute("Id") == rid
            })
            .unwrap();
        assert_eq!(rel.attribute("Type"), Some(TRACK_RELATIONSHIP));
        let path = rel.attribute("Target").unwrap().replacen("..", "ppt", 1);
        assert_eq!(part(&path).as_bytes(), VTT);
    }
}

#[test]
fn captions_are_selectable_media_tracks_and_survive_rebuild() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::write(root.join("clip.mp4"), b"fixture media").unwrap();
    std::fs::write(root.join("english.vtt"), VTT).unwrap();
    std::fs::write(root.join("french.vtt"), VTT).unwrap();
    let deck = parse_deck_str(DECK, Some(root)).unwrap();
    let laid = layout(&deck, root);
    let original = render_pptx_bytes(&laid, Some(root)).unwrap();
    assert_native_tracks(&original);

    let source = root.join("original.pptx");
    std::fs::write(&source, &original).unwrap();
    let project = root.join("decompiled");
    let report = decompile_pptx_file(&source, &project, &DecompileOptions::default()).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let deck = parse_deck_file(&project.join("deck.html")).unwrap();
    let presentlib_ir::NodeKind::Media { tracks, .. } = &deck.slides[0].root.children()[0].kind
    else {
        panic!("expected decompiled media");
    };
    assert_eq!(tracks.len(), 2);
    assert_eq!(
        tracks[0].kind,
        presentlib_ir::captions::CaptionKind::Captions
    );
    assert!(tracks[0].default);
    assert_eq!(
        tracks[1].kind,
        presentlib_ir::captions::CaptionKind::Subtitles
    );
    assert!(!tracks[1].default);

    let rebuilt = render_pptx_bytes(&layout(&deck, &project), Some(&project)).unwrap();
    assert_native_tracks(&rebuilt);
    let recovered = decompile_pptx_bytes(&rebuilt, &DecompileOptions::default()).unwrap();
    assert!(
        recovered
            .assets
            .iter()
            .any(|asset| asset.rel_path.ends_with(".vtt") && asset.bytes == VTT)
    );

    assert!(PlaybackSettings::for_slide(&laid.slides[0]).has_animations);
    let artwork = prepare_playback_slide(
        &laid,
        0,
        LayerMode::Animation,
        &mut presentlib_fonts::bundled_font_system(),
        &SvgOptions {
            base_dir: Some(root.to_path_buf()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(artwork.svg.contains(r#"data-pl-target="1""#));
    let playback = serde_json::to_value(artwork).unwrap();
    let caption = &playback["animation"]["media"]["1"]["tracks"][0];
    assert_eq!(caption["kind"], "captions");
    assert_eq!(caption["default"], true);
    assert_eq!(caption["label"], "English & captions");
    assert_eq!(caption["language"], "en");
    assert_eq!(caption["data"], presentlib_ir::text::base64_encode(VTT));
}

#[test]
fn invalid_and_missing_tracks_have_diagnostics() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::write(root.join("clip.mp4"), b"fixture media").unwrap();
    std::fs::write(root.join("english.vtt"), b"invalid captions").unwrap();
    let laid = layout(&parse_deck_str(DECK, Some(root)).unwrap(), root);
    assert!(
        laid.diagnostics
            .iter()
            .any(|d| d.message.contains("invalid WebVTT header"))
    );
    assert!(laid.diagnostics.iter().any(|d| {
        d.message
            .contains("missing-asset: WebVTT track 'french.vtt'")
    }));
    let bad = DECK.replace(
        r#"src="english.vtt""#,
        r#"src="https://example.com/caption.vtt""#,
    );
    assert!(
        parse_deck_str(&bad, Some(root))
            .unwrap_err()
            .to_string()
            .contains("requires a local .vtt src")
    );
}
