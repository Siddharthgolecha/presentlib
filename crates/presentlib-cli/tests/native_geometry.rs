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
