//! End-to-end coverage fixture: one deck that exercises the node kinds and options the example
//! decks do not (tables, video/audio, cropped and rounded images, inline SVG, connectors,
//! groups, animations, and every codeblock variant).
//!
//! Layout depends on installed fonts, so this test asserts structure (which OOXML and SVG
//! elements appear, and that output is deterministic) instead of byte hashes.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_ir::units::pt_to_emu;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::{parse_deck_file, parse_deck_str};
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
                ..Default::default()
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
    archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect()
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

#[test]
fn nested_svg_stays_vector_artwork_and_previews_as_an_image() {
    let source = r#"<deck><slide>
        <svg viewBox="0 0 100 100">
            <!-- An SVG closing tag inside this comment: </svg> -->
            <svg width="50" height="50"><circle cx="20" cy="20" r="10"/></svg>
            <rect id="authored-marker" x="50" y="50" width="30" height="30"/>
        </svg>
        <p>After graphic</p>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    assert_eq!(deck.slides[0].root.children().len(), 2);
    let laid = presentlib_layout::layout_deck(&style_deck(&deck));
    let pptx = render_pptx_bytes(&laid, None).unwrap();
    let embedded = zip_names(&pptx)
        .into_iter()
        .find(|name| name.ends_with(".svg"))
        .unwrap();
    let artwork = zip_text(&pptx, &embedded);
    assert!(artwork.contains("authored-marker"));
    assert!(artwork.contains("</svg>\n            <rect"));

    let preview = &render_deck_svgs(&laid, SvgOptions::default())[0];
    let encoded = presentlib_ir::text::base64_encode(artwork.as_bytes());
    assert!(preview.contains(&format!("href=\"data:image/svg+xml;base64,{encoded}\"")));
    assert!(!preview.contains("authored-marker"));
    assert!(preview.contains("After graphic"));
}

#[test]
fn video_autoplay_uses_a_slide_entry_command_and_survives_decompile() {
    let source = r#"<deck>
        <slide><video src="clip.mp4" autoplay loop muted /></slide>
        <slide>
            <video src="clip.mp4" autoplay />
            <p style="animation:pptx-entrance-fade 400ms; animation-trigger:with-previous">Intro</p>
        </slide>
        <slide><video src="clip.mp4" muted /></slide>
    </deck>"#;
    let path = deck_path();
    let base_dir = path.parent();
    let deck = parse_deck_str(source, base_dir).unwrap();
    let laid = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );
    let pptx = render_pptx_bytes(&laid, base_dir).unwrap();
    for slide in 1..=3 {
        let xml = zip_text(&pptx, &format!("ppt/slides/slide{slide}.xml"));
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let media = doc
            .descendants()
            .find(|node| node.has_tag_name("cMediaNode"))
            .unwrap();
        let root = media.ancestors().nth(3).unwrap();
        assert_eq!(root.attribute("nodeType"), Some("tmRoot"));
        let delay = media
            .descendants()
            .find(|node| node.has_tag_name("cond"))
            .unwrap();
        assert_eq!(delay.attribute("delay"), Some("indefinite"));

        let play = doc
            .descendants()
            .find(|node| node.attribute("cmd") == Some("playFrom(0.0)"));
        if slide == 3 {
            assert!(play.is_none());
            continue;
        }
        let play = play.unwrap();
        let target_id = |node: roxmltree::Node<'_, '_>| {
            node.descendants()
                .find_map(|node| node.attribute("spid").map(str::to_owned))
                .unwrap()
        };
        assert_eq!(target_id(media), target_id(play));
        let entry = play
            .ancestors()
            .find(|node| node.attribute("nodeType") == Some("mainSeq"))
            .unwrap();
        assert!(entry.descendants().any(|node| {
            node.attribute("evt") == Some("onBegin")
                && node.descendants().any(|target| {
                    target.has_tag_name("tn") && target.attribute("val") == entry.attribute("id")
                })
        }));
    }

    let rebuilt = presentlib_decompile::decompile_pptx_bytes(&pptx, &Default::default()).unwrap();
    let videos: Vec<_> = rebuilt
        .files
        .deck_html
        .lines()
        .filter(|line| line.contains("<video "))
        .collect();
    assert_eq!(videos.len(), 3);
    assert!(videos[0].contains(" autoplay loop muted"));
    assert!(videos[1].contains(" autoplay"));
    assert!(videos[2].contains(" muted") && !videos[2].contains(" autoplay"));
}

#[test]
fn pptx_preserves_background_fits_and_manual_mute() {
    let source = r#"<deck size="400x200">
        <slide style="background-image: url(poster.png); background-size: contain">
            <video src="clip.mp4" muted width="60pt" height="40pt"></video>
        </slide>
        <slide>
            <box style="width:400pt; height:200pt; background-image:url(poster.png); background-size: cover"></box>
        </slide>
        <slide style="background-image: url(poster.png); background-size: stretch" />
    </deck>"#;
    let path = deck_path();
    let base_dir = path.parent();
    let deck = parse_deck_str(source, base_dir).unwrap();
    let laid = layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );
    let pptx = render_pptx_bytes(&laid, base_dir).unwrap();

    // The 320×200 image has 10% insets on either side of a 400×200 box,
    // or a 10% crop from the top and bottom when used as cover.
    let contain = zip_text(&pptx, "ppt/slides/slide1.xml");
    assert!(contain.contains(r#"<a:fillRect l="10000" t="0" r="10000" b="0"/>"#));
    assert!(contain.contains(r#"<p:cMediaNode mute="1">"#));
    assert!(contain.contains(r#"<p:cond delay="indefinite"/>"#));

    let cover = zip_text(&pptx, "ppt/slides/slide2.xml");
    assert!(cover.contains(r#"<a:srcRect l="0" t="10000" r="0" b="10000"/>"#));
    assert!(cover.contains("<a:fillRect/>"));

    let stretch = zip_text(&pptx, "ppt/slides/slide3.xml");
    assert!(stretch.contains("<a:fillRect/>"));
    assert!(!stretch.contains("<a:srcRect"));
}

#[test]
fn accessibility_metadata_survives_native_export_and_decompile() {
    let deck = parse_deck_str(
        r#"<deck><slide layout="row">
        <shape width="120pt" height="60pt" bg="primary" alt="A &amp; B" />
        <shape width="60pt" height="60pt" bg="primary" decorative />
        <diagram width="240pt" height="90pt" alt="Two stages">
        flowchart LR
        A --> B
        </diagram>
        </slide></deck>"#,
        None,
    )
    .expect("accessible deck parses");
    let styled = style_deck(&deck);
    let layout = layout_deck_with(&styled, LayoutOptions::default());
    let pptx = render_pptx_bytes(&layout, None).expect("native output");
    let xml = zip_text(&pptx, "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"descr="A &amp; B""#));
    assert!(xml.contains(r#"descr="Two stages""#) && xml.contains("<p:grpSp>"));
    assert!(xml.contains("<adec:decorative") && xml.contains(r#"val="1""#));

    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains(r#"aria-label="A &amp; B""#));
    assert!(svg.contains(r#"aria-hidden="true""#));

    let decompiled = presentlib_decompile::decompile_pptx_bytes(
        &pptx,
        &presentlib_decompile::DecompileOptions::default(),
    )
    .expect("accessibility roundtrip");
    assert!(
        decompiled.files.deck_html.contains(r#"alt="A &amp; B""#),
        "{}",
        decompiled.files.deck_html
    );
    assert!(decompiled.files.deck_html.contains(r#"alt="Two stages""#));
    assert!(decompiled.files.deck_html.contains(" decorative"));
}

#[test]
fn native_connectors_bind_at_shape_sites_and_keep_their_targets_after_decompile() {
    let source = r##"<deck><slide>
      <shape id="origin" bg="primary" width="90pt" height="60pt" animate="fade">From</shape>
      <shape id="target" bg="primary" width="80pt" height="70pt" kind="ellipse">To</shape>
      <connector from="#origin" to="#target" from-anchor="right" to-anchor="left" />
      <diagram width="250pt" height="120pt">flowchart LR
      A --> B
      </diagram>
    </slide></deck>"##;
    let render = |source| {
        let deck = parse_deck_str(source, None).unwrap();
        let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        render_pptx_bytes(&laid, None).unwrap()
    };
    let initial = render(source);
    let slide = zip_text(&initial, "ppt/slides/slide1.xml");
    assert!(slide.contains(r#"<a:stCxn id="2" idx="3"/>"#), "{slide}");
    assert!(slide.contains(r#"<a:endCxn id="3" idx="2"/>"#), "{slide}");
    assert!(slide.contains(r#"<p:spTgt spid="2"/>"#), "{slide}");
    assert_eq!(slide.matches("<a:stCxn ").count(), 2, "{slide}");

    let decompiled = presentlib_decompile::decompile_pptx_bytes(
        &initial,
        &presentlib_decompile::DecompileOptions::default(),
    )
    .unwrap();
    let html = decompiled.files.deck_html;
    assert!(
        html.contains(r##"from="#shape-2" from-anchor="right""##),
        "{html}"
    );
    assert!(
        html.contains(r##"to="#shape-3" to-anchor="left""##),
        "{html}"
    );
}

#[test]
fn standard_css_aligns_and_distributes_editable_shapes_in_both_outputs() {
    let source = r##"
    <deck>
      <style>
        slide { padding: 0pt; }
        .process-row {
          display: flex;
          flex-direction: row;
          align-items: center;
          justify-content: space-between;
          width: 360pt;
          height: 100pt;
        }
        .process-label { background: #32685c; text-align: center; }
        #sales { width: 60pt; height: 36pt; }
        #forecast { width: 90pt; height: 64pt; }
        #review { width: 70pt; height: 48pt; }
      </style>
      <slide>
        <box class="process-row">
          <shape id="sales" class="process-label">Sales</shape>
          <shape id="forecast" class="process-label">Forecast</shape>
          <shape id="review" class="process-label">Review</shape>
        </box>
        <connector from="#sales" to="#forecast" from-anchor="right" to-anchor="left"
                   routing="straight" />
      </slide>
    </deck>"##;
    let deck = parse_deck_str(source, None).expect("CSS alignment fixture parses");
    let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    assert!(layout.diagnostics.is_empty(), "{:?}", layout.diagnostics);

    let pptx = render_pptx_bytes(&layout, None).expect("fixture generates editable PPTX");
    let slide = zip_text(&pptx, "ppt/slides/slide1.xml");
    let xml = roxmltree::Document::parse(&slide).expect("valid PPTX slide XML");
    let native_shapes: Vec<_> = xml.descendants().filter(|n| n.has_tag_name("sp")).collect();
    assert_eq!(native_shapes.len(), 3, "one native shape per process step");

    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    let svg = roxmltree::Document::parse(&svgs[0]).expect("valid slide SVG");
    let svg_shapes: Vec<_> = svg
        .descendants()
        .filter(|n| n.has_tag_name("rect") && n.attribute("fill") == Some("#32685c"))
        .collect();
    assert_eq!(
        svg_shapes.len(),
        3,
        "one painted rectangle per process step"
    );

    // All three centers are at y=50pt, with 70pt between adjacent rectangles.
    let expected_rects = [
        [0.0, 32.0, 60.0, 36.0],
        [130.0, 18.0, 90.0, 64.0],
        [290.0, 26.0, 70.0, 48.0],
    ];
    for ((native, svg_shape), (label, rect)) in native_shapes.iter().zip(svg_shapes).zip(
        ["Sales", "Forecast", "Review"]
            .into_iter()
            .zip(expected_rects),
    ) {
        assert_eq!(ooxml_rect(*native), rect.map(pt_to_emu), "{label} PPTX");
        let svg_rect = ["x", "y", "width", "height"]
            .map(|name| svg_shape.attribute(name).unwrap().parse::<f32>().unwrap());
        assert_eq!(svg_rect, rect, "{label} SVG");
        let paragraph = native.descendants().find(|n| n.has_tag_name("p")).unwrap();
        assert_eq!(
            paragraph
                .children()
                .find(|n| n.has_tag_name("pPr"))
                .and_then(|n| n.attribute("algn")),
            Some("ctr"),
            "{label} has native paragraph centering"
        );
        assert_eq!(
            paragraph
                .descendants()
                .find(|n| n.has_tag_name("t"))
                .and_then(|n| n.text()),
            Some(label),
            "{label} has editable text"
        );
    }

    let connector = xml.descendants().find(|n| n.has_tag_name("cxnSp")).unwrap();
    assert_eq!(
        ooxml_rect(connector),
        [60.0, 50.0, 70.0, 0.0].map(pt_to_emu)
    );
    for (shape, tag, site) in [
        (native_shapes[0], "stCxn", "3"),
        (native_shapes[1], "endCxn", "1"),
    ] {
        let properties = shape
            .descendants()
            .find(|n| n.has_tag_name("cNvPr"))
            .unwrap();
        let attachment = connector
            .descendants()
            .find(|n| n.has_tag_name(tag))
            .unwrap();
        assert_eq!(attachment.attribute("id"), properties.attribute("id"));
        assert_eq!(attachment.attribute("idx"), Some(site));
    }
    assert!(svg.descendants().any(
        |n| n.has_tag_name("path") && n.attribute("d") == Some("M 60.00 50.00 L 130.00 50.00")
    ));
}

fn ooxml_rect(shape: roxmltree::Node<'_, '_>) -> [i64; 4] {
    let xfrm = shape
        .descendants()
        .find(|n| n.has_tag_name("xfrm"))
        .unwrap();
    let offset = xfrm.children().find(|n| n.has_tag_name("off")).unwrap();
    let size = xfrm.children().find(|n| n.has_tag_name("ext")).unwrap();
    [(offset, "x"), (offset, "y"), (size, "cx"), (size, "cy")]
        .map(|(node, name)| node.attribute(name).unwrap().parse().unwrap())
}

#[test]
fn chart_callout_remains_an_editable_shape_and_matches_the_svg_overlay() {
    let html = r#"<deck><slide><chart kind="column" width="500pt" height="320pt" categories="A,B">
      <series name="Demand" values="4,8" />
      <callout series="0" point="1" dx="12pt" dy="-20pt">Peak demand</callout>
    </chart></slide></deck>"#;
    let deck = parse_deck_str(html, None).unwrap();
    let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = zip_text(&pptx, "ppt/slides/slide1.xml");
    assert!(
        xml.contains("<p:graphicFrame>") && xml.contains("<p:cxnSp>"),
        "{xml}"
    );
    assert!(xml.contains("chart-callout-label") && xml.contains("<a:t>Peak demand</a:t>"));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains(r#"class="chart-callout""#) && svg.contains("Peak demand"));
    assert!(parse_deck_str(&html.replace(r#"point="1""#, r#"point="3""#), None).is_err());
}
