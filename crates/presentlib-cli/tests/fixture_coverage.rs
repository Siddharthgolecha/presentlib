//! End-to-end coverage fixture: one deck that exercises the node kinds and options the example
//! decks do not (tables, video/audio, cropped and rounded images, inline SVG, connectors,
//! groups, animations, and every codeblock variant).
//!
//! Layout depends on installed fonts, so this test asserts structure (which OOXML and SVG
//! elements appear, and that output is deterministic) instead of byte hashes.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

fn deck_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coverage/deck.html")
}

struct Rendered {
    pptx: Vec<u8>,
    svgs: Vec<String>,
    svgs_with_boxes: Vec<String>,
}

fn render() -> Rendered {
    let path = deck_path();
    let deck = parse_deck_file(&path).expect("fixture deck parses");
    let styled = style_deck(&deck);
    let base_dir = path.parent();
    let laid = layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );
    let svg_with = |show_boxes| {
        render_deck_svgs(
            &laid,
            SvgOptions {
                show_boxes,
                base_dir: base_dir.map(PathBuf::from),
            },
        )
    };
    Rendered {
        pptx: render_pptx_bytes(&laid, base_dir).expect("fixture deck renders to pptx"),
        svgs: svg_with(false),
        svgs_with_boxes: svg_with(true),
    }
}

fn zip_text(pptx: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).expect("valid pptx zip");
    let mut text = String::new();
    archive
        .by_name(name)
        .unwrap_or_else(|_| panic!("missing {name}"))
        .read_to_string(&mut text)
        .expect("utf-8 part");
    text
}

fn zip_names(pptx: &[u8]) -> Vec<String> {
    let archive = zip::ZipArchive::new(Cursor::new(pptx)).expect("valid pptx zip");
    archive.file_names().map(str::to_string).collect()
}

fn count(haystack: &str, needle: &str) -> usize {
    haystack.matches(needle).count()
}

#[test]
fn fixture_output_is_deterministic() {
    let (a, b) = (render(), render());
    assert_eq!(a.pptx, b.pptx);
    assert_eq!(a.svgs, b.svgs);
    assert_eq!(a.svgs_with_boxes, b.svgs_with_boxes);
}

#[test]
fn fixture_renders_one_svg_per_slide_and_debug_boxes_add_output() {
    let r = render();
    assert_eq!(r.svgs.len(), 6);
    assert_eq!(r.svgs_with_boxes.len(), 6);
    assert!(r.svgs.iter().all(|s| s.contains("<svg")));
    let plain: usize = r.svgs.iter().map(String::len).sum();
    let boxed: usize = r.svgs_with_boxes.iter().map(String::len).sum();
    assert!(boxed > plain, "show_boxes should add debug rectangles");
}

#[test]
fn fixture_pptx_contains_the_expected_parts_and_media() {
    let r = render();
    let names = zip_names(&r.pptx);
    for part in [
        "ppt/slides/slide1.xml",
        "ppt/slides/slide6.xml",
        "ppt/charts/chart1.xml",
        "ppt/diagrams/data1.xml",
    ] {
        assert!(names.iter().any(|n| n == part), "missing {part}");
    }
    assert!(names.iter().any(|n| n.starts_with("ppt/media/image")));
}

#[test]
fn fixture_slides_use_the_expected_ooxml_constructs() {
    let r = render();
    let slide = |n: usize| zip_text(&r.pptx, &format!("ppt/slides/slide{n}.xml"));

    let s1 = slide(1);
    assert!(count(&s1, "<p:pic>") >= 1, "icon / svg pictures");
    assert!(s1.contains("<p:timing"), "animations on slide 1");

    let s2 = slide(2);
    assert!(count(&s2, "<p:pic>") >= 5, "images and media posters");
    assert!(s2.contains("videoFile"), "video");
    assert!(s2.contains("audioFile"), "audio");

    let s3 = slide(3);
    assert!(count(&s3, "<a:tbl>") >= 2, "both tables");
    assert!(s3.contains("gridSpan"), "colspan");
    assert!(count(&s3, "<p:cxnSp>") >= 3, "three connectors");
    assert!(s3.contains("<p:grpSp>"), "grouped container");

    let s4 = slide(4);
    assert!(count(&s4, "name=\"codeblock") >= 10, "codeblock shapes");
    assert!(s4.contains("codeblock-text"));
    assert!(s4.contains("codeblock-title"));

    let s6 = slide(6);
    assert!(s6.contains("codeblock-highlight"), "highlighted lines");
    assert!(
        s6.contains("<a:prstGeom prst=\"roundRect\">"),
        "rounded card"
    );
}
