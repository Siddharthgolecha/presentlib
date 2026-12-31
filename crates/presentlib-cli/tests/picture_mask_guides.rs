use std::io::{Cursor, Read, Write};

use presentlib_decompile::{DecompileOptions, decompile_pptx_bytes};
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

fn slide_xml(pptx: &[u8]) -> String {
    let mut zip = ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

fn write_assets(project: &presentlib_decompile::DecompiledProject, root: &std::path::Path) {
    for asset in &project.assets {
        let path = root.join(&asset.rel_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &asset.bytes).unwrap();
    }
}

fn with_guided_metadata(pptx: &[u8]) -> Vec<u8> {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_geometry_v012/guided-mask-metadata.xml");
    let fragment = std::fs::read_to_string(fixture).unwrap();
    let mut input = ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == "ppt/slides/slide1.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            assert!(xml.contains("<a:avLst/><a:gdLst/><a:ahLst/>"), "{xml}");
            xml = xml.replacen("<a:avLst/><a:gdLst/><a:ahLst/>", &fragment, 1);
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

fn with_formula_vertex(pptx: &[u8]) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == "ppt/slides/slide1.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            assert!(xml.contains(r#"<a:pt x="200" y="50"/>"#), "{xml}");
            xml = xml.replacen(r#"<a:pt x="200" y="50"/>"#, r#"<a:pt x="x1" y="50"/>"#, 1);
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

fn fixture_deck(root: &std::path::Path) -> presentlib_ir::Deck {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_geometry_v012/guided-picture-mask.html");
    let html = std::fs::read_to_string(fixture).unwrap();
    parse_deck_str(&html, Some(root)).unwrap()
}

fn layout(deck: &presentlib_ir::Deck, root: &std::path::Path) -> presentlib_layout::LayoutDeck {
    layout_deck_with(
        &style_deck(deck),
        LayoutOptions {
            base_dir: Some(root),
            ..Default::default()
        },
    )
}

#[test]
fn guided_picture_mask_and_crop_survive_powerpoint_fixture_round_trip() {
    let fixture_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_geometry_v012");
    let deck = fixture_deck(&fixture_root);
    let generated = render_pptx_bytes(&layout(&deck, &fixture_root), Some(&fixture_root)).unwrap();
    let original = with_guided_metadata(&generated);
    let original_xml = slide_xml(&original);
    for retained in [
        "<p:pic>",
        r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#,
        r#"<a:gd name="adj1" fmla="val 50000"/>"#,
        r#"<a:gd name="x1" fmla="*/ w adj1 100000"/>"#,
        r#"<a:ahXY gdRefX="adj1" minX="0" maxX="100000" gdRefY="adj1" minY="0" maxY="100000"><a:pos x="x1" y="50"/></a:ahXY>"#,
        r#"<a:ahPolar gdRefR="adj1" minR="0" maxR="200" gdRefAng="adj1" minAng="0" maxAng="21600000"><a:pos x="100" y="50"/></a:ahPolar>"#,
        "<a:quadBezTo>",
    ] {
        assert!(
            original_xml.contains(retained),
            "Missing {retained}: {original_xml}"
        );
    }

    let rendered_svg = presentlib_svg::render_deck_svgs(
        &layout(&deck, &fixture_root),
        presentlib_svg::SvgOptions {
            base_dir: Some(fixture_root.clone()),
            ..Default::default()
        },
    );
    assert!(rendered_svg[0].contains("clip-path=\"url(#img-clip-"));
    assert!(
        rendered_svg[0].contains("Q 230 160 180 160"),
        "{}",
        rendered_svg[0]
    );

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
    assert!(project.files.deck_html.contains("mask-path=\"200,100|"));
    assert!(
        project
            .files
            .deck_html
            .contains("crop=\"0.05 0.23 0.07 0.12\"")
    );

    let temp = tempfile::tempdir().unwrap();
    write_assets(&project, temp.path());
    let html = project.files.deck_html.replace(
        r#"<link rel="stylesheet" href="styles.css" />"#,
        &format!("<style>{}</style>", project.files.styles_css),
    );
    let rebuilt_deck = parse_deck_str(&html, Some(temp.path())).unwrap();
    let rebuilt =
        render_pptx_bytes(&layout(&rebuilt_deck, temp.path()), Some(temp.path())).unwrap();
    let rebuilt_xml = slide_xml(&rebuilt);
    for retained in [
        "<p:pic>",
        r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#,
        r#"<a:gd name="adj1" fmla="val 50000"/>"#,
        r#"<a:gd name="x1" fmla="*/ w adj1 100000"/>"#,
        "<a:ahXY ",
        "<a:ahPolar ",
        "<a:quadBezTo>",
    ] {
        assert!(
            rebuilt_xml.contains(retained),
            "Missing {retained}: {rebuilt_xml}"
        );
    }
    assert_eq!(rebuilt_xml.matches("<p:pic>").count(), 1, "{rebuilt_xml}");
}

#[test]
fn formula_driven_mask_vertices_report_loss_and_preserve_picture_crop() {
    let fixture_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_geometry_v012");
    let deck = fixture_deck(&fixture_root);
    let generated = render_pptx_bytes(&layout(&deck, &fixture_root), Some(&fixture_root)).unwrap();
    let guided = with_guided_metadata(&generated);
    let invalid = with_formula_vertex(&guided);
    let project = decompile_pptx_bytes(&invalid, &DecompileOptions::default()).unwrap();
    assert!(
        project.report.warnings.iter().any(|warning| {
            warning.ooxml_tag == "a:custGeom"
                && warning.message.contains("formula reference")
                && warning.message.contains("vertices are unsupported")
        }),
        "{:?}",
        project.report.warnings
    );
    assert!(!project.files.deck_html.contains("mask-path="));
    assert!(
        project
            .files
            .deck_html
            .contains("crop=\"0.05 0.23 0.07 0.12\"")
    );

    let temp = tempfile::tempdir().unwrap();
    write_assets(&project, temp.path());
    let html = project.files.deck_html.replace(
        r#"<link rel="stylesheet" href="styles.css" />"#,
        &format!("<style>{}</style>", project.files.styles_css),
    );
    let rebuilt_deck = parse_deck_str(&html, Some(temp.path())).unwrap();
    let rebuilt =
        render_pptx_bytes(&layout(&rebuilt_deck, temp.path()), Some(temp.path())).unwrap();
    let rebuilt_xml = slide_xml(&rebuilt);
    assert_eq!(rebuilt_xml.matches("<p:pic>").count(), 1, "{rebuilt_xml}");
    assert!(
        rebuilt_xml.contains(r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#),
        "{rebuilt_xml}"
    );
}

#[test]
fn malformed_picture_native_geometry_is_diagnosed() {
    let html = r#"<deck><slide><img src="missing.png" native-geometry='{"handles":[{"kind":"unknown"}]}' /></slide></deck>"#;
    let deck = parse_deck_str(html, None).unwrap();
    let diagnostics = &layout(&deck, std::path::Path::new(".")).diagnostics;
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("Invalid native-geometry on picture")),
        "{diagnostics:?}"
    );
}
