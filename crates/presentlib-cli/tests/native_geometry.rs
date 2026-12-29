use std::io::{Cursor, Read};

use presentlib_decompile::{DecompileOptions, LayoutMode, decompile_pptx_bytes};
use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

fn slide_xml(pptx: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn native_verify_keeps_fractional_connector_paths() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    std::fs::write(&source, r#"<deck><slide><group x="100.17pt" y="40.37pt" width="50pt" height="50pt"><connector points="1.23,15.92 2.07,11.12 4.31,7.28 8.54,4.61 12.39,3.81 16.29,4.61 20.85,7.28 22.86,11.12 23.45,15.92" arrow="none" line="text" /></group></slide></deck>"#).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--fail-on-loss", "-o"])
        .arg(dir.path().join("verify"))
        .arg(source)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success(),
        "{report}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        report
            .lines()
            .filter(|line| line.contains("custGeom path[") && line.ends_with("1 / 1 / 0"))
            .count(),
        9,
        "{report}"
    );
}

#[test]
fn native_group_rotation_rebases_its_origin_and_preserves_children() {
    let html = r#"<deck><slide>
      <group x="240pt" y="100pt" width="200pt" height="100pt" bg="primary"
             style="transform-origin: left top; transform: rotate(90deg);">
        <shape x="5pt" y="10pt" width="20pt" height="30pt" bg="primary"/>
        <connector x1="0pt" y1="5pt" x2="30pt" y2="5pt" arrow="none" />
      </group>
    </slide></deck>"#;
    let compile = |html: &str| layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    let layout = compile(html);
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(
        svg.contains(r#"translate(-150.0000 50.0000) rotate(90.0000 340.0000 150.0000)"#),
        "{svg}"
    );
    let doc = render_pptx_bytes(&layout, None).unwrap();
    let xml = slide_xml(&doc);
    assert!(
        xml.contains(r#"<a:xfrm rot="5400000"><a:off x="1143000" y="1905000""#),
        "{xml}"
    );
    assert!(xml.contains(r#"<a:chOff x="3048000" y="1270000""#), "{xml}");
    assert_eq!(xml.matches(r#"rot="5400000""#).count(), 1, "{xml}");

    for layout_mode in [LayoutMode::Hybrid, LayoutMode::Exact] {
        let project = decompile_pptx_bytes(
            &doc,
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
                .contains("transform: rotate(90deg);")
        );
        let html = project.files.deck_html.replace(
            r#"<link rel="stylesheet" href="styles.css" />"#,
            &format!("<style>{}</style>", project.files.styles_css),
        );
        let rebuilt = render_pptx_bytes(&compile(&html), None).unwrap();
        let xml = slide_xml(&rebuilt);
        assert!(
            xml.contains(r#"<a:xfrm rot="5400000"><a:off x="1143000" y="1905000""#),
            "{xml}"
        );
        assert_eq!(xml.matches(r#"rot="5400000""#).count(), 1, "{xml}");
        assert!(xml.contains("<p:cxnSp>"), "{xml}");
    }
}

#[test]
fn native_literal_freeform_renders_the_same_path_in_preview() {
    let source = r#"<deck><slide>
        <shape x="10pt" y="10pt" width="50pt" height="50pt" bg="primary" freeform-geometry='{"paths":[{"width":100,"height":100,"commands":[{"move":[0,0]},{"line":[100,0]},{"quadratic":[[100,30],[75,45]]},{"cubic":[[40,100],[20,100],[0,75]]},"close"]}]}' />
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(
        svg.contains(
            "M 10.0000 10.0000 L 60.0000 10.0000 Q 60.0000 25.0000 47.5000 32.5000 C 30.0000 60.0000 20.0000 60.0000 10.0000 47.5000 Z"
        ),
        "{svg}"
    );
}

#[test]
fn custom_sites_text_bounds_and_quadratic_picture_masks_round_trip() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_geometry_v011/deck.html");
    let base = fixture.parent().unwrap();
    let source = std::fs::read_to_string(&fixture).unwrap();
    let deck = parse_deck_str(&source, Some(base)).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    assert!(
        layout
            .diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.message.contains("Invalid native-geometry")),
        "{:?}",
        layout.diagnostics
    );
    let svg = &render_deck_svgs(
        &layout,
        SvgOptions {
            base_dir: Some(base.to_path_buf()),
            ..SvgOptions::default()
        },
    )[0];
    assert!(svg.contains("Q 480 20 453 45"), "{svg}");

    let original = render_pptx_bytes(&layout, Some(base)).unwrap();
    let xml = slide_xml(&original);
    assert!(
        xml.contains(r#"<a:cxn ang="0"><a:pos x="0" y="vc"/></a:cxn>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<a:cxn ang="5400000"><a:pos x="rightInset" y="bottomInset"/></a:cxn>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<a:rect l="20" t="10" r="rightInset" b="bottomInset"/>"#),
        "{xml}"
    );
    assert!(
        xml.contains(r#"<a:gd name="rightInset" fmla="+- r 0 20"/>"#)
            && xml.contains(r#"<a:gd name="bottomInset" fmla="+- b 0 10"/>"#),
        "{xml}"
    );
    assert!(xml.contains("<a:quadBezTo>"), "{xml}");
    assert!(xml.contains(r#"<a:stCxn id="2" idx="4"/>"#), "{xml}");
    assert!(xml.contains(r#"<a:endCxn id="2" idx="0"/>"#), "{xml}");
    assert!(
        xml.contains(r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#),
        "{xml}"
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
    assert!(project.files.deck_html.contains("connection_sites"));
    let connector = project
        .files
        .deck_html
        .lines()
        .find(|line| line.contains("<connector"))
        .unwrap();
    assert!(connector.contains("from-site=\"4\""), "{connector}");
    assert!(!connector.contains("from-anchor="), "{connector}");
    assert!(project.files.deck_html.contains("to-site=\"0\""));
    assert!(
        project
            .files
            .deck_html
            .contains("mask-path=\"200,100| M 0,0 L 200,0 Q 200,20 170,45")
    );

    let temp = tempfile::tempdir().unwrap();
    for asset in &project.assets {
        let path = temp.path().join(&asset.rel_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &asset.bytes).unwrap();
    }
    let html = project.files.deck_html.replace(
        r#"<link rel="stylesheet" href="styles.css" />"#,
        &format!("<style>{}</style>", project.files.styles_css),
    );
    let rebuilt_deck = parse_deck_str(&html, Some(temp.path())).unwrap();
    let rebuilt_layout = layout_deck(&style_deck(&rebuilt_deck));
    let rebuilt = render_pptx_bytes(&rebuilt_layout, Some(temp.path())).unwrap();
    let rebuilt_xml = slide_xml(&rebuilt);
    for retained in [
        r#"<a:cxn ang="0"><a:pos x="0" y="vc"/></a:cxn>"#,
        r#"<a:cxn ang="5400000"><a:pos x="rightInset" y="bottomInset"/></a:cxn>"#,
        r#"<a:rect l="20" t="10" r="rightInset" b="bottomInset"/>"#,
        r#"<a:gd name="rightInset" fmla="+- r 0 20"/>"#,
        r#"<a:gd name="bottomInset" fmla="+- b 0 10"/>"#,
        "<a:quadBezTo>",
        r#"<a:stCxn id="2" idx="4"/>"#,
        r#"<a:endCxn id="2" idx="0"/>"#,
        r#"<a:srcRect l="12000" t="5000" r="23000" b="7000"/>"#,
        r#"<a:path w="200" h="100">"#,
    ] {
        assert!(
            rebuilt_xml.contains(retained),
            "Missing {retained}: {rebuilt_xml}"
        );
    }

    let verified = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("verify")
        .arg(&fixture)
        .args(["--native", "--fail-on-loss", "--json"])
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&verified.stdout),
        String::from_utf8_lossy(&verified.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&verified.stdout).unwrap();
    assert_eq!(report["lost"], serde_json::json!({}));
}
