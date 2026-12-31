use std::io::{Cursor, Read};
use std::path::Path;

use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

const DECK: &str = r##"
<deck>
  <style>
    slide { padding: 0; gap: 0; align-items: start }
    :root { --theme-ink: #17428b }
    @media (min-width: 900pt) and (orientation: landscape) {
      .layout { --unit: 10pt; --accent: var(--theme-ink); width: 50vw }
    }
    @media (max-width: 750pt) { .layout { width: 80pt } }
    .layout { display: grid; height: 150pt; grid-template-columns: minmax(80pt, 1fr) 2fr;
              grid-template-rows: calc(var(--unit) * 4) 80pt;
              grid-template-areas: "main badge" "main below"; gap: 10pt 2% }
    .card { grid-area: main; font-size: 20pt; padding: 1em }
    .card:not([data-level='BASE' i]) { width: 10pt }
    .card:hover, .card { width: 10pt }
    .card::before { content: attr(data-label) " "; color: #981530 }
    .card:where(#card) .tag { color: #ffeedd }
    .card :is(.tag, .other):first-child { color: var(--accent, rgb(0, 0, 0)); font-size: 1.5em }
    .tag + .tag { color: var(--missing, rgb(16, 27, 38)) }
    .tag ~ .tag:nth-child(2n + 1) { color: #228833 }
    .badge { grid-area: badge; width: 52pt; height: 30pt; background: #389575;
             border-radius: 8pt 2pt 0 5pt / 4pt 2pt 0 5pt; box-shadow: 1pt 1pt 2pt #111, inset 1pt 1pt 2pt #444;
             transform-origin: left top; transform: translateX(5pt) rotate(90deg) scale(-1, 1) }
    .below { grid-area: below; font-size: 12pt; line-height: 18pt; white-space: pre-wrap }
    .strip { width: 300pt; height: 50pt; display: flex }
    .strip > shape { height: 35pt; min-width: 0; flex: 0 0 40pt }
    #later { order: 2; margin-left: auto }
    table { width: 300pt; height: 90pt; font-size: 12pt }
    tbody > tr:nth-child(even) { background-color: #54a2da }
    tbody > tr:nth-child(even) > td:first-child > span { color: #a5236f }
    .card { backdrop-filter: blur(3pt) }
  </style>
  <slide>
    <grid class="layout" id="layout">
      <p id="card" class="card" data-level="base" data-label="Native"><span class="tag">Alpha</span><span class="tag">Beta</span><span class="tag">Gamma</span></p>
      <shape id="badge" class="badge" type="rect"/>
      <p id="below" class="below">first  line
second line</p>
    </grid>
    <row class="strip"><shape id="later" type="rect"/><shape id="earlier" type="rect"/></row>
    <table><tbody>
      <tr><td colspan="2">Merged header</td></tr>
      <tr><td><span>Native cell</span></td><td>Second</td></tr>
    </tbody></table>
  </slide>
</deck>
"##;

const INTRINSIC_SINGLE_LINE: &str = r##"
<deck>
  <style>
    p { position: absolute; top: 20pt; font-size: 18pt }
    .center { left: 20pt; text-align: center }
    .right { left: 220pt; text-align: right }
  </style>
<slide>
  <p class="center">arrow-process</p>
  <p class="right">arrow-process</p>
</slide></deck>
"##;

fn part(pptx: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).expect("PPTX package");
    let mut xml = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn intrinsic_absolute_text_does_not_wrap_and_keeps_alignment() {
    let deck = parse_deck_str(INTRINSIC_SINGLE_LINE, None).unwrap();
    let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let shapes: Vec<_> = doc
        .descendants()
        .filter(|node| {
            node.has_tag_name("sp")
                && node
                    .descendants()
                    .any(|n| n.has_tag_name("t") && n.text() == Some("arrow-process"))
        })
        .collect();
    assert_eq!(shapes.len(), 2);
    for (shape, expected_align) in shapes.into_iter().zip(["ctr", "r"]) {
        let body_pr = shape
            .descendants()
            .find(|node| node.has_tag_name("bodyPr"))
            .unwrap();
        assert_eq!(body_pr.attribute("wrap"), Some("none"));
        let ppr = shape
            .descendants()
            .find(|node| node.has_tag_name("pPr"))
            .unwrap();
        assert_eq!(ppr.attribute("algn"), Some(expected_align));
    }
}

#[test]
fn svg_and_pptx_geometry_match_browser_reference() {
    let html = include_str!("fixtures/css-browser-geometry.html");
    let deck = parse_deck_str(html, None).unwrap();
    let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let slide = part(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&slide).unwrap();
    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    let svg = roxmltree::Document::parse(&svgs[0]).unwrap();

    // Chrome at a 1280 × 720 CSS pixel viewport, converted to points and rounded to 0.01 pt.
    let browser_bounds = [
        ("primary", "#317569", [0.0, 0.0, 151.99, 109.99]),
        ("top", "#705631", [175.99, 0.0, 304.01, 40.0]),
        ("bottom", "#573470", [175.99, 49.99, 304.01, 60.0]),
        ("later", "#313f70", [260.0, 139.99, 40.0, 30.0]),
        ("earlier", "#703144", [0.0, 139.99, 40.0, 30.0]),
        ("card-start", "#2e6c48", [0.0, 199.98, 274.99, 49.99]),
        ("card-end", "#305b83", [284.99, 199.98, 275.0, 49.99]),
        ("reverse-middle", "#246530", [70.02, 319.97, 19.99, 19.99]),
        ("reverse-last", "#76513a", [0.0, 319.97, 19.99, 19.99]),
        ("rtl-middle", "#236530", [210.01, 319.97, 19.99, 19.99]),
        ("rtl-last", "#3a5167", [139.99, 319.97, 19.99, 19.99]),
        (
            "rtl-reverse-middle",
            "#226530",
            [309.97, 319.97, 19.99, 19.99],
        ),
        (
            "rtl-reverse-last",
            "#37513a",
            [379.99, 319.97, 19.99, 19.99],
        ),
        ("column-middle", "#216530", [469.98, 299.95, 19.99, 19.99]),
        ("column-last", "#51463a", [469.98, 369.97, 19.99, 19.99]),
        (
            "column-reverse-middle",
            "#206530",
            [609.97, 339.98, 19.99, 19.99],
        ),
        (
            "column-reverse-last",
            "#71465a",
            [609.97, 269.96, 19.99, 19.99],
        ),
        ("offset", "#785437", [49.99, 444.95, 64.99, 19.99]),
        ("subgrid-a", "#426b8c", [458.0, 480.0, 100.0, 20.0]),
        ("subgrid-b", "#8c5b42", [566.0, 480.0, 130.0, 20.0]),
    ];
    let numeric = |element: roxmltree::Node<'_, '_>, name: &str| {
        element.attribute(name).unwrap().parse::<f64>().unwrap()
    };
    for (name, fill, bounds) in browser_bounds {
        let rect = svg
            .descendants()
            .find(|node| node.has_tag_name("rect") && node.attribute("fill") == Some(fill))
            .unwrap();
        let svg_bounds = ["x", "y", "width", "height"].map(|attr| numeric(rect, attr));
        let shape = doc
            .descendants()
            .find(|node| {
                node.has_tag_name("sp")
                    && node.descendants().any(|property| {
                        property.has_tag_name("cNvPr") && property.attribute("name") == Some(name)
                    })
            })
            .unwrap();
        let transform = shape
            .descendants()
            .find(|node| node.has_tag_name("xfrm"))
            .unwrap();
        let origin = transform
            .children()
            .find(|node| node.has_tag_name("off"))
            .unwrap();
        let size = transform
            .children()
            .find(|node| node.has_tag_name("ext"))
            .unwrap();
        let pptx_bounds = [
            numeric(origin, "x"),
            numeric(origin, "y"),
            numeric(size, "cx"),
            numeric(size, "cy"),
        ]
        .map(|emu| emu / 12700.0);
        for (format, actual) in [("SVG", svg_bounds), ("PPTX", pptx_bounds)] {
            for (coordinate, reference) in actual.into_iter().zip(bounds) {
                assert!(
                    (coordinate - reference).abs() <= 0.07,
                    "{format} {name}: {actual:?}, browser: {bounds:?}"
                );
            }
        }
    }
}

#[test]
fn static_css_resolves_to_objects_with_editable_text_and_geometry() {
    let deck = parse_deck_str(DECK, None).unwrap();
    let styled = style_deck(&deck);
    let layout = layout_deck_with(&styled, LayoutOptions::default());
    let root = &layout.slides[0].root;
    let grid = &root.children[0];
    let card = &grid.children[0];
    let badge = &grid.children[1];
    let white_space = &grid.children[2];
    let strip = &root.children[1];

    assert_eq!(grid.rect.width, 480.0);
    assert!(
        card.rect.width > 100.0,
        "unsupported selector narrowed card"
    );
    assert_eq!(card.style.padding.left, 20.0);
    assert_eq!(white_space.rect.y - grid.rect.y, 50.0);
    assert_eq!(badge.rect.width, 52.0);
    assert!(badge.style.flip_v);
    assert_eq!(strip.children[0].node.id.as_deref(), Some("later"));
    assert!(strip.children[0].rect.x > strip.children[1].rect.x);
    assert_eq!(strip.children[1].rect.width, 40.0);
    for expected in ["unsupported or invalid CSS selector", "backdrop-filter"] {
        assert!(
            layout.diagnostics.iter().any(|d| {
                d.level == presentlib_ir::DiagnosticLevel::Advisory
                    && d.span.is_some()
                    && d.message.contains(expected)
            }),
            "missing advisory for {expected}: {:?}",
            layout.diagnostics
        );
    }

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let slide = part(&pptx, "ppt/slides/slide1.xml");
    for native in [
        "Native ",
        "<a:t>Alpha</a:t>",
        "<a:t>Beta</a:t>",
        "<a:t>Gamma</a:t>",
        "val=\"17428B\"",
        "val=\"101B26\"",
        "val=\"228833\"",
        "sz=\"3000\"",
        "<a:custGeom>",
        "<a:cubicBezTo>",
        "<a:outerShdw",
        "<a:innerShdw",
        "flipV=\"1\"",
        "rot=\"16200000\"",
        "<a:spcPts val=\"1800\"",
        "first  line",
        "second line",
        "<a:tbl>",
        "gridSpan=\"2\"",
        "val=\"54A2DA\"",
        "val=\"A5236F\"",
    ] {
        assert!(slide.contains(native), "missing {native}: {slide}");
    }
    assert!(!slide.contains("<p:pic>"), "CSS generated a picture");
    let project = presentlib_decompile::decompile_pptx_bytes(
        &pptx,
        &presentlib_decompile::DecompileOptions::default(),
    )
    .unwrap();
    for expected in [
        "border-radius: 8pt 2pt 0pt 5pt / 4pt 2pt 0pt 5pt",
        "scale(1, -1)",
        "inset 1pt 1pt 2pt",
        "line-height: 18pt",
    ] {
        assert!(
            project.files.styles_css.contains(expected),
            "missing {expected} after decompiling: {}",
            project.files.styles_css
        );
    }
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    for expected in [
        "#17428b",
        "#101b26",
        "#228833",
        "<path",
        "rotate(270.0000)",
        "xml:space=\"preserve\"",
    ] {
        assert!(svg.contains(expected), "SVG missing {expected}: {svg}");
    }
}

#[test]
fn css_picture_crop_and_connector_endpoints_remain_native() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let html = r##"
      <deck><style>
        slide { padding: 0 }
        #image { width: 40pt; height: 40pt; object-fit: cover; object-position: right bottom; clip-path: inset(5pt 0) }
        #a { width: 80pt; height: 40pt; transform: translate(20pt, 0pt) rotate(90deg) }
      </style><slide>
        <image id="image" src="assets/sample.png" />
        <shape id="a" type="rect" x="150pt" y="100pt" />
        <shape id="b" type="rect" x="300pt" y="100pt" width="40pt" height="40pt" />
        <connector from="#a" from-anchor="right" to="#b" to-anchor="left" />
      </slide></deck>
    "##;
    let deck = parse_deck_str(html, Some(&base)).unwrap();
    let layout = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir: Some(&base),
            ..Default::default()
        },
    );
    let slide = &layout.slides[0].root;
    let image = &slide.children[0];
    let [top, right, bottom, left] = image.image_src_rect.expect("cover crop");
    assert!(right.abs() < 0.00001 && left > 0.0);
    assert!((top - 0.125).abs() < 0.00001 && (bottom - 0.125).abs() < 0.00001);
    assert_eq!(image.image_content_rect.unwrap().height, 30.0);
    let (sx, sy, _, _) = slide.children[3].connector_points.unwrap();
    assert!((sx - 210.0).abs() < 0.001 && (sy - 160.0).abs() < 0.001);
    let pptx = render_pptx_bytes(&layout, Some(&base)).unwrap();
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    for native in [
        "<p:pic>",
        "<a:srcRect",
        "<p:cxnSp>",
        "<a:stCxn",
        "<a:endCxn",
    ] {
        assert!(xml.contains(native), "missing native {native}");
    }
}

#[test]
fn edge_relative_picture_position_keeps_asymmetric_crop_in_svg_and_pptx() {
    let assets = tempfile::tempdir().unwrap();
    // Asymmetric source dimensions make the crop from the requested edge offsets visible.
    let image = image::RgbImage::new(240, 120);
    image.save(assets.path().join("asymmetric.png")).unwrap();
    let html = r#"<deck><slide padding="0">
      <img src="asymmetric.png" style="width:100pt;height:70pt;object-fit:none;
           object-position:right 12pt bottom 8pt" />
    </slide></deck>"#;
    let deck = parse_deck_str(html, Some(assets.path())).unwrap();
    let layout = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir: Some(assets.path()),
            ..Default::default()
        },
    );
    let image_node = &layout.slides[0].root.children[0];
    assert_eq!(image_node.image_content_rect.unwrap().x, 0.0);
    assert_eq!(image_node.image_content_rect.unwrap().y, 0.0);
    let [top, right, bottom, left] = image_node.image_src_rect.expect("edge crop");
    assert!(
        (left - 0.51111114).abs() < 0.0001,
        "crop {top} {right} {bottom} {left}"
    );
    assert!(
        (top - 0.31111112).abs() < 0.0001,
        "crop {top} {right} {bottom} {left}"
    );
    assert!(right.abs() < 0.0001 && bottom.abs() < 0.0001);

    let previews = render_deck_svgs(
        &layout,
        SvgOptions {
            base_dir: Some(assets.path().to_path_buf()),
            ..Default::default()
        },
    );
    assert!(previews[0].contains("<image "), "{}", previews[0]);
    assert!(
        previews[0].contains("x=\"-92.00\" y=\"-28.00\" width=\"180.00\" height=\"90.00\""),
        "{}",
        previews[0]
    );

    let pptx = render_pptx_bytes(&layout, Some(assets.path())).unwrap();
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    assert!(
        xml.contains(r#"<a:srcRect l="51111" t="31111" r="0" b="0"/>"#),
        "{xml}"
    );
}

#[test]
fn narrow_picture_crop_uses_the_same_source_region_in_svg_and_powerpoint() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let html = r#"
      <deck><slide padding="0">
        <image src="assets/sample.png" width="80pt" height="60pt" fit="stretch" crop="0 49% 0 49%" />
        <image src="assets/sample.png" width="80pt" height="60pt" fit="contain" crop="0 49% 0 49%" />
      </slide><slide padding="0">
        <image src="assets/sample.png" width="100pt" height="60pt"
               style="object-fit: fill; clip-path: inset(0 0 0 99.5%)" />
      </slide></deck>
    "#;
    let deck = parse_deck_str(html, Some(&base)).unwrap();
    let layout = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir: Some(&base),
            ..Default::default()
        },
    );
    let contained = layout.slides[0].root.children[1].picture_frame();
    assert!((contained.width - 1.92).abs() < 0.001);
    assert_eq!(contained.height, 60.0);

    let pptx = render_pptx_bytes(&layout, Some(&base)).unwrap();
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"<a:srcRect l="49000" t="0" r="49000" b="0"/>"#));
    let edge_xml = part(&pptx, "ppt/slides/slide2.xml");
    assert!(edge_xml.contains(r#"<a:srcRect l="99500" t="0" r="0" b="0"/>"#));

    let previews = render_deck_svgs(
        &layout,
        SvgOptions {
            base_dir: Some(base),
            ..Default::default()
        },
    );
    // The 80pt frame shows the middle 2% of a 4000pt-wide image.
    assert!(previews[0].contains(r#"<image x="-1960.00" y="0.00" width="4000.00" height="60.00""#));
    assert!(previews[0].contains(r#"clip-path="url(#img-clip-"#));
    assert!(previews[1].contains(r#"<rect x="99.50" y="0.00" width="0.50" height="60.00""#));
    assert!(previews[1].contains(r#"width="100.00" height="60.00" href="#));
}

#[test]
fn css_layout_preserves_native_group_children_and_animation_targets() {
    let html = r##"
      <deck><style>
        slide { padding: 0; gap: 20pt }
        group { display: flex; flex-direction: row; width: 240pt; height: 60pt;
                transform: translate(15pt, 5pt) }
        group > shape { flex: 0 0 60pt; height: 40pt; background: #168472 }
        #first { order: 1; margin-left: -20pt; transform: rotate(10deg) }
        chart, smartart { width: 260pt; height: 100pt }
      </style><slide>
        <group id="native-group">
          <shape id="first" animate="fade">First in source</shape>
          <shape id="second">Second in source</shape>
        </group>
        <chart kind="column" categories="Q1, Q2"><series name="Sales" values="10, 20"/></chart>
        <smartart type="chevron"><item>Design</item><item>Build</item></smartart>
      </slide></deck>
    "##;
    let deck = parse_deck_str(html, None).unwrap();
    let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    let group = &layout.slides[0].root.children[0];
    assert!(group.children[0].rect.x > group.children[1].rect.x);
    assert!(layout.diagnostics.iter().any(|diagnostic| {
        diagnostic.message.contains("reading order")
            && diagnostic.level == presentlib_ir::DiagnosticLevel::Advisory
    }));

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let group = doc
        .descendants()
        .find(|node| node.has_tag_name("grpSp"))
        .unwrap();
    let shape_ids: Vec<_> = group
        .children()
        .filter(|node| node.has_tag_name("sp"))
        .map(|shape| {
            let properties = shape
                .descendants()
                .find(|node| node.has_tag_name("cNvPr"))
                .unwrap();
            (
                properties.attribute("name").unwrap(),
                properties.attribute("id").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shape_ids.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        ["second", "first"]
    );
    assert!(doc.descendants().any(|node| {
        node.has_tag_name("spTgt") && node.attribute("spid") == Some(shape_ids[1].1)
    }));
    assert!(doc.descendants().any(|node| node.has_tag_name((
        "http://schemas.openxmlformats.org/drawingml/2006/chart",
        "chart"
    ))));
    assert!(doc.descendants().any(|node| node.has_tag_name((
        "http://schemas.openxmlformats.org/drawingml/2006/diagram",
        "relIds"
    ))));
    assert!(!doc.descendants().any(|node| node.has_tag_name("pic")));
}

#[test]
fn linked_css_uses_its_own_directory_and_advisories_pass_strict_mode() {
    let dir = tempfile::tempdir().unwrap();
    let styles = dir.path().join("styles");
    std::fs::create_dir(&styles).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets/sample.png"),
        styles.join("picture).png"),
    )
    .unwrap();
    std::fs::write(
        styles.join("deck.css"),
        "/* line one\nline two */\n.card/**/.wide { background: url(\"picture).png\") }\n.card:hover { width: 1pt }\n.card { filter: invert(1) }",
    ).unwrap();
    let source = dir.path().join("deck.html");
    std::fs::write(&source, r#"<deck><link rel="stylesheet" href="styles/deck.css"><slide><box class="card wide" width="160pt" height="90pt"/></slide></deck>"#).unwrap();
    let output = dir.path().join("deck.pptx");
    let previews = dir.path().join("svg");
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["build", "--strict", "--svg"])
        .arg(&previews)
        .arg("-o")
        .arg(&output)
        .arg(&source)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(result.status.success(), "{stderr}");
    assert!(stderr.contains("advisory [4:1]") && stderr.contains("deck.css"));
    assert!(stderr.contains("filter: invert(1)"));
    let xml = part(&std::fs::read(output).unwrap(), "ppt/slides/slide1.xml");
    assert!(xml.contains("<a:blipFill") && !xml.contains("<p:pic>"));
    let preview = std::fs::read_dir(previews)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let svg = std::fs::read_to_string(preview).unwrap();
    assert!(svg.contains("data:image/png;base64,"));
}

#[test]
fn nested_includes_resolve_from_the_including_file_within_the_project() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    let slides = project.join("slides");
    std::fs::create_dir_all(&slides).unwrap();
    std::fs::write(project.join("footer.html"), "<p>Project footer</p>").unwrap();
    std::fs::write(
        dir.path().join("outside.html"),
        "<p>Outside the project</p>",
    )
    .unwrap();
    let slide = slides.join("first.html");
    let html = r#"<deck><slide src="slides/first.html"/></deck>"#;

    std::fs::write(&slide, r#"<include src="../footer.html"/>"#).unwrap();
    assert!(parse_deck_str(html, Some(&project)).is_ok());

    std::fs::write(&slide, r#"<include src="../../outside.html"/>"#).unwrap();
    let err = parse_deck_str(html, Some(&project)).unwrap_err();
    assert!(err.to_string().contains("outside.html"));
}

#[test]
fn html_percentage_font_size_uses_the_parent_after_an_earlier_css_rule() {
    let source = r#"<deck><style>.child { font-size: 40pt }</style>
        <slide><box style="font-size: 20pt"><p class="child" size="150%">Text</p></box></slide></deck>"#;
    let deck = style_deck(&parse_deck_str(source, None).unwrap());
    assert_eq!(
        deck.slides[0].root.children[0].children[0].style.font_size,
        30.0
    );
}

#[test]
fn line_height_lands_on_the_baselines_powerpoint_draws() {
    // PowerPoint's single spacing is 1.2 times the font size, so `line-height: 1.35` is written as
    // 112.5% and the extra leading PowerPoint puts above the first line stays close to CSS
    // half-leading. Baselines below each shape's top were measured from PowerPoint for Mac's PDF
    // export of these exact shapes (66 pt bold Arial, zero insets).
    let source = r#"<deck size="16:9"><style>
        .s { position: absolute; left: 500pt; width: 200pt; background: #172D38; color: #FFFFFF;
             font-family: Arial; font-weight: bold; font-size: 66pt; text-align: center }
        .m { top: 30pt; height: 92pt; vertical-align: middle }
        .t { top: 140pt; height: 250pt; vertical-align: top; line-height: 1.5 }
        .b { top: 395pt; height: 140pt; vertical-align: bottom }
    </style><slide>
        <shape kind="rect" class="s m">HHH</shape>
        <shape kind="rect" class="s t">HHH</shape>
        <shape kind="rect" class="s b">HHH</shape>
    </slide></deck>"#;
    let layout = layout_deck_with(
        &style_deck(&parse_deck_str(source, None).unwrap()),
        LayoutOptions::default(),
    );
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let slide = part(&pptx, "ppt/slides/slide1.xml");
    assert_eq!(
        slide.matches(r#"<a:spcPct val="112500"/>"#).count(),
        2,
        "{slide}"
    );
    assert_eq!(
        slide.matches(r#"<a:spcPct val="125000"/>"#).count(),
        1,
        "{slide}"
    );

    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    let svg = roxmltree::Document::parse(&svgs[0]).unwrap();
    let baselines: Vec<f64> = svg
        .descendants()
        .filter(|node| node.has_tag_name("text"))
        .filter(|node| node.descendants().any(|text| text.text() == Some("HHH")))
        .map(|node| node.attribute("y").unwrap().parse().unwrap())
        .collect();
    let powerpoint = [30.0 + 72.0, 140.0 + 74.0, 395.0 + 125.0];
    assert_eq!(baselines.len(), powerpoint.len(), "{}", svgs[0]);
    for (preview, measured) in baselines.iter().zip(powerpoint) {
        assert!(
            (preview - measured).abs() <= 1.0,
            "preview baseline {preview} vs PowerPoint {measured}"
        );
    }

    let project = presentlib_decompile::decompile_pptx_bytes(
        &pptx,
        &presentlib_decompile::DecompileOptions::default(),
    )
    .unwrap();
    assert!(
        project.files.styles_css.contains("line-height: 1.5"),
        "{}",
        project.files.styles_css
    );
}

#[test]
fn css_font_lists_select_an_installed_face_and_fall_back_by_glyph() {
    let source = r#"<deck><style>
      .fonts { font-family: "Absent, Brand", Caladea, "Liberation Sans"; }
    </style><slide><box class="fonts">
      <p>Latin Ω<em style="font-family: absent, Carlito">Inline</em></p>
      <table><tr><td>Cell Ω</td></tr></table>
    </box></slide></deck>"#;
    let mut fonts = presentlib_fonts::bundled_font_system();
    let resolver = presentlib_fonts::FontCatalog::bundled();
    let styled = style_deck(&parse_deck_str(source, None).unwrap());
    let layout = layout_deck_with(
        &styled,
        LayoutOptions {
            font_system: Some(&mut fonts),
            font_resolver: Some(&resolver),
            ..Default::default()
        },
    );
    assert!(
        layout
            .diagnostics
            .iter()
            .all(|d| !d.message.contains("Absent, Brand"))
    );

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let slide_xml = part(&pptx, "ppt/slides/slide1.xml");
    let slide = roxmltree::Document::parse(&slide_xml).unwrap();
    let font_of_native_run = |text: &str| {
        slide
            .descendants()
            .find(|node| {
                node.has_tag_name("r")
                    && node
                        .children()
                        .any(|c| c.has_tag_name("t") && c.text() == Some(text))
            })
            .unwrap_or_else(|| panic!("missing run {text:?} in {slide_xml}"))
            .descendants()
            .find(|node| node.has_tag_name("latin"))
            .unwrap()
            .attribute("typeface")
            .unwrap()
    };
    assert_eq!(font_of_native_run("Latin "), "Caladea");
    assert_eq!(font_of_native_run("Ω"), "Liberation Sans");
    assert_eq!(font_of_native_run("Inline"), "Carlito");
    assert_eq!(font_of_native_run("Cell "), "Caladea");

    let svgs = render_deck_svgs(
        &layout,
        SvgOptions {
            font_resolver: Some(std::sync::Arc::new(resolver)),
            ..Default::default()
        },
    );
    let svg = roxmltree::Document::parse(&svgs[0]).unwrap();
    for (text, font) in [
        ("Latin ", "Caladea"),
        ("Ω", "Liberation Sans"),
        ("Inline", "Carlito"),
        ("Cell ", "Caladea"),
    ] {
        assert!(
            svg.descendants()
                .filter(|node| node.is_text()
                    && node.text().map(str::trim_end) == Some(text.trim_end()))
                .any(|node| {
                    node.ancestors()
                        .find_map(|ancestor| ancestor.attribute("font-family"))
                        .is_some_and(|stack| stack.starts_with(font))
                }),
            "{text:?} did not select {font}: {}",
            svgs[0]
        );
    }
}

#[test]
fn css_font_lists_keep_template_theme_references_for_selected_faces() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-support/templates");
    let source = r#"<deck template="fixture-rev1.potx"><slide>
      <p style="font-family: absent, heading, Caladea">Major face</p>
      <p style="font-family: Caladea"><em style="font-family: body, Caladea">Minor face</em></p>
    </slide></deck>"#;
    let mut fonts = presentlib_fonts::bundled_font_system();
    let resolver = presentlib_fonts::FontCatalog::bundled();
    let deck = parse_deck_str(source, Some(&base)).unwrap();
    let layout = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            font_system: Some(&mut fonts),
            font_resolver: Some(&resolver),
            ..Default::default()
        },
    );
    let pptx = render_pptx_bytes(&layout, Some(&base)).unwrap();
    let slide = part(&pptx, "ppt/slides/slide1.xml");
    let xml = roxmltree::Document::parse(&slide).unwrap();
    for (text, font) in [("Major face", "+mj-lt"), ("Minor face", "+mn-lt")] {
        let run = xml
            .descendants()
            .find(|node| {
                node.has_tag_name("r")
                    && node
                        .children()
                        .any(|child| child.has_tag_name("t") && child.text() == Some(text))
            })
            .unwrap();
        assert!(
            run.descendants().any(|node| {
                node.has_tag_name("latin") && node.attribute("typeface") == Some(font)
            }),
            "{text:?} did not retain {font}: {slide}"
        );
    }
}
