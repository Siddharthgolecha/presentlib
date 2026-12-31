mod template_fixture;
mod template_placeholders;

use super::*;
use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;
use std::io::{Cursor, Read};
use std::path::Path;
use template_fixture::corporate_template_bytes;

type Archive = zip::ZipArchive<Cursor<Vec<u8>>>;

fn lay_out(html: &str) -> LayoutDeck {
    let deck = parse_deck_str(html, None).unwrap();
    layout_deck(&style_deck(&deck))
}

#[test]
fn drop_shadow_exports_as_native_effect_and_rejects_unsupported_filters() {
    let html = r#"<deck><style>
        shape { width:100pt; height:40pt; background:#fff; }
        #good { filter:drop-shadow(3pt 4pt 2pt); color:#123456; }
        #chain { filter:drop-shadow(3pt 4pt) blur(2pt); }
        #transparent { filter:drop-shadow(3pt 4pt); background:transparent; }
        img { filter:drop-shadow(3pt 4pt); }
    </style><slide><shape id="good"/><shape id="chain"/>
        <shape id="transparent"/><img id="image" src="unused.png"/></slide></deck>"#;
    let layout = lay_out(html);
    for diagnostic in ["drop-shadow() requires an opaque solid shape", "blur(2pt)"] {
        assert!(
            layout
                .diagnostics
                .iter()
                .any(|item| item.message.contains(diagnostic)),
            "{diagnostic}: {:?}",
            layout.diagnostics
        );
    }
    let mut archive = render_archive(html);
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert_eq!(xml.matches("<a:outerShdw").count(), 1, "{xml}");
    assert!(
        xml.contains(r#"<a:outerShdw blurRad="50800" dist="63500""#),
        "{xml}"
    );
    assert!(
        !layout.diagnostics.iter().any(|item| {
            item.node_id.as_deref() == Some("image") && item.message.contains("drop-shadow")
        }),
        "image drop-shadow should be accepted: {:?}",
        layout.diagnostics
    );
    let svg = presentlib_svg::render_deck_svgs(&layout, Default::default());
    assert!(
        svg[0].contains(r#"stdDeviation="2.0000""#)
            && svg[0].contains(r##"flood-color="#123456""##)
    );
}

#[test]
fn transparent_cropped_png_drop_shadow_filters_clipped_alpha_and_stays_a_picture() {
    let dir = std::env::temp_dir().join(format!(
        "presentlib-pptx-picture-drop-shadow-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("transparent-crop.png"),
        include_bytes!("../../testdata/transparent-crop.png"),
    )
    .unwrap();
    let html = r##"<deck><slide><img src="transparent-crop.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.1 0.2 0.1 0.2" style="filter:drop-shadow(3pt 4pt 2pt #123456)"/></slide></deck>"##;
    let deck = parse_deck_str(html, Some(&dir)).unwrap();
    let layout = presentlib_layout::layout_deck_with(
        &style_deck(&deck),
        presentlib_layout::LayoutOptions {
            base_dir: Some(&dir),
            ..Default::default()
        },
    );
    let svg = presentlib_svg::render_deck_svgs(
        &layout,
        presentlib_svg::SvgOptions {
            base_dir: Some(dir.clone()),
            ..Default::default()
        },
    )
    .remove(0);
    let filter_group = svg.find("<g filter=\"url(#shadow-").unwrap();
    let clip_group = svg.find("<g clip-path=\"url(#img-clip-").unwrap();
    let image = svg.find("<image ").unwrap();
    assert!(
        filter_group < clip_group && clip_group < image,
        "shadow must filter the already-clipped image: {svg}"
    );
    assert!(svg.contains("in=\"SourceAlpha\""), "{svg}");
    assert!(svg.contains("flood-color=\"#123456\""), "{svg}");

    let mut archive = open_zip(render_pptx_bytes(&layout, Some(&dir)).unwrap());
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert_eq!(xml.matches("<p:pic>").count(), 1, "{xml}");
    assert!(xml.contains("<a:effectLst><a:outerShdw"), "{xml}");
    assert!(
        xml.contains(r#"<a:srcRect l="20000" t="10000" r="20000" b="10000"/>"#),
        "{xml}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn custom_shows_emit_native_membership_in_requested_order() {
    let mut archive = render_archive(
        r#"<deck><slide name="intro"/><slide name="kpis"/><slide name="decision"/><custom-show name="Executive" slides="3,1,2" /></deck>"#,
    );
    let pres = read_entry(&mut archive, "ppt/presentation.xml");
    let rels = read_entry(&mut archive, "ppt/_rels/presentation.xml.rels");
    assert!(
        pres.contains("<p:custShowLst><p:custShow name=\"Executive\" id=\"1\">")
            && pres.contains("<p:sldLst>")
            && !pres.contains("p14:custShow"),
        "{pres}"
    );
    assert_eq!(pres.matches("<p:sld r:id=").count(), 3, "{pres}");
    let custom_show_at = pres.find("<p:custShowLst").unwrap();
    if let Some(font_at) = pres.find("<p:embeddedFontLst") {
        assert!(font_at < custom_show_at, "{pres}");
    }
    if let Some(ext_at) = pres.find("<p:extLst") {
        assert!(custom_show_at < ext_at, "{pres}");
    }
    let positions: Vec<_> = [3, 1, 2]
        .iter()
        .filter_map(|number| {
            let target = format!("Target=\"slides/slide{number}.xml\"");
            let at = rels.find(&target)?;
            let id_start = rels[..at].rfind("Id=\"")? + 4;
            let id_end = rels[id_start..].find('\"')? + id_start;
            pres.find(&format!("<p:sld r:id=\"{}\"", &rels[id_start..id_end]))
        })
        .collect();
    assert_eq!(positions.len(), 3);
    assert!(
        positions[0] < positions[1] && positions[1] < positions[2],
        "{pres}"
    );
}

#[test]
fn custom_show_links_emit_native_actions_for_shapes_and_text() {
    let mut archive = render_archive(
        r##"<deck>
          <slide name="agenda">
            <a href="#show:Executive?return=true"><shape kind="rect" width="100pt" height="40pt" background="#005A9C">Menu</shape></a>
            <p><a href="#show:executive">Run subset</a></p>
          </slide>
          <slide name="decision"/>
          <custom-show name="Executive" slides="decision" />
        </deck>"##,
    );
    let slide = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(
        slide.contains(r#"action="ppaction://customshow?id=1&amp;return=true""#),
        "{slide}"
    );
    assert!(
        slide.contains(r#"action="ppaction://customshow?id=1""#),
        "{slide}"
    );
    assert_eq!(slide.matches("r:id=\"\"").count(), 2, "{slide}");
    let rels = read_entry(&mut archive, "ppt/slides/_rels/slide1.xml.rels");
    assert!(!rels.contains("/hyperlink"), "{rels}");
}

#[test]
fn native_corner_gradient_uses_slide_and_codeblock_dimensions() {
    for (corner, expected_angle) in [
        ("bottom right", 63.435_f32),
        ("bottom left", 116.565),
        ("top left", 243.435),
        ("top right", 296.565),
    ] {
        let html = format!(
            r#"<deck size="400x200"><style>
            slide {{ padding: 0; background: linear-gradient(to {corner}, #ff0000, #0000ff); }}
            codeblock {{ width: 240pt; height: 120pt; flex-shrink: 0;
                         background: linear-gradient(to {corner}, #ff0000, #0000ff); }}
        </style><slide><codeblock>let value = 1;</codeblock></slide></deck>"#
        );
        let deck = lay_out(&html);
        assert_eq!((deck.width_pt, deck.height_pt), (400.0, 200.0));
        let xml = read_entry(
            &mut open_zip(render_pptx_bytes(&deck, None).unwrap()),
            "ppt/slides/slide1.xml",
        );
        let doc = roxmltree::Document::parse(&xml).unwrap();
        for scope in ["bg", "sp"] {
            let angles: Vec<f32> = doc
                .descendants()
                .filter(|node| {
                    node.tag_name().name() == "lin"
                        && node
                            .ancestors()
                            .any(|ancestor| ancestor.tag_name().name() == scope)
                })
                .map(|node| node.attribute("ang").unwrap().parse::<f32>().unwrap() / 60_000.0)
                .collect();
            assert_eq!(angles.len(), 1, "{corner} {scope}: {angles:?}");
            assert!(
                (angles[0] - expected_angle).abs() < 0.01,
                "{corner} {scope}: {angles:?}"
            );
        }

        let codeblock = doc
            .descendants()
            .find(|node| {
                node.tag_name().name() == "sp"
                    && node.descendants().any(|descendant| {
                        descendant.tag_name().name() == "cNvPr"
                            && descendant.attribute("name") == Some("codeblock")
                    })
                    && node
                        .descendants()
                        .any(|descendant| descendant.tag_name().name() == "gradFill")
            })
            .expect("editable codeblock gradient shape");
        let ext = codeblock
            .descendants()
            .find(|node| node.tag_name().name() == "ext")
            .expect("codeblock shape extent");
        assert_eq!(
            ext.attribute("cx").unwrap().parse::<i64>().unwrap(),
            240 * 12_700
        );
        assert_eq!(
            ext.attribute("cy").unwrap().parse::<i64>().unwrap(),
            120 * 12_700
        );
    }
}

fn open_zip(bytes: Vec<u8>) -> Archive {
    zip::ZipArchive::new(Cursor::new(bytes)).unwrap()
}

#[test]
fn circular_and_elliptical_clips_preserve_native_picture_crop() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for (clip, geometry) in [
        ("circle(22% at 50% 50%)", "cubicBezTo"),
        ("ellipse(60% 35pt at right 10pt top 35pt)", "lnTo"),
    ] {
        let html = format!(
            r#"<deck><style>img {{ width:140pt; height:70pt; object-fit:cover; clip-path:{clip}; }}</style>
            <slide><img src="assets/sample.png"/></slide></deck>"#
        );
        let deck = parse_deck_str(&html, Some(&base)).unwrap();
        let layout = presentlib_layout::layout_deck_with(
            &style_deck(&deck),
            presentlib_layout::LayoutOptions {
                base_dir: Some(&base),
                ..Default::default()
            },
        );
        let node = &layout.slides[0].root.children[0];
        assert!(
            node.picture_mask().is_some(),
            "{clip}: {:?}",
            layout.diagnostics
        );
        assert!(
            node.image_src_rect
                .unwrap()
                .iter()
                .any(|value| *value > 0.0)
        );
        let mut archive = open_zip(render_pptx_bytes(&layout, Some(&base)).unwrap());
        let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
        assert!(
            xml.contains("<p:pic>")
                && xml.contains("<a:srcRect")
                && xml.contains(&format!("<a:{geometry}>")),
            "{clip}: {xml}"
        );
    }
}

fn read_entry(archive: &mut Archive, path: &str) -> String {
    let mut text = String::new();
    archive
        .by_name(path)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// Parse, style, lay out and render `html` to an opened `.pptx` archive.
fn render_archive(html: &str) -> Archive {
    open_zip(render_pptx_bytes(&lay_out(html), None).unwrap())
}

fn assert_no_diagnostics(laid: &LayoutDeck) {
    assert!(
        laid.diagnostics.is_empty(),
        "diagnostics: {:?}",
        laid.diagnostics
    );
}

#[test]
fn emits_valid_pptx_zip_archive() {
    let html = r#"
        <deck title="Test Deck" theme="default">
          <slide name="Slide 1" padding="24pt" gap="12pt">
            <h1>Hello <b>presentlib</b></h1>
            <p>Native OOXML from Rust.</p>
          </slide>
        </deck>
        "#;
    let mut archive = render_archive(html);
    assert!(archive.by_name("[Content_Types].xml").is_ok());
    assert!(archive.by_name("ppt/presentation.xml").is_ok());
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(xml.contains("Hello "));
    assert!(xml.contains("presentlib"));
    assert!(xml.contains("Native OOXML from Rust."));
}

#[test]
fn authored_text_warp_emits_editable_drawingml_and_preview_advisory() {
    let laid = lay_out(
        r#"<deck><style>.warp { text-warp:arch-up; text-warp-adjustment:adj=42%,adj2=77%; }</style><slide><p class="warp" width="240pt" height="80pt">Curved title</p><p text-warp-adjustment="adj=50%">Unwarped</p></slide></deck>"#,
    );
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"<a:prstTxWarp prst="textArchUp"><a:avLst><a:gd name="adj" fmla="val 42000"/><a:gd name="adj2" fmla="val 77000"/></a:avLst></a:prstTxWarp>"#), "{xml}");
    assert!(xml.contains("</a:prstTxWarp><a:noAutofit/>"), "{xml}");
    assert!(
        laid.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("without a text-warp preset"))
    );
    assert!(
        laid.diagnostics
            .iter()
            .any(|d| d.message.contains("SVG previews do not warp text")),
        "{:?}",
        laid.diagnostics
    );
    let svg = presentlib_svg::render_deck_svgs(&laid, Default::default()).join("\n");
    assert!(svg.contains("Curved title"), "{svg}");
}

#[test]
fn identical_images_share_a_part_across_slides_and_keep_their_crop() {
    let dir = tempfile::tempdir().unwrap();
    let square = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    let tall = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 40"><rect width="10" height="40"/></svg>"#;
    for (name, svg) in [
        ("square.svg", square),
        ("copy.svg", square),
        ("tall.svg", tall),
    ] {
        std::fs::write(dir.path().join(name), svg).unwrap();
    }
    let source = r#"<deck>
      <style>
        .picture { width: 200pt; height: 100pt; background-size: cover; }
        .square { background-image: url("square.svg"); }
        .copy { background-image: url("copy.svg"); }
        .tall { background-image: url("tall.svg"); }
      </style>
      <slide><box class="picture square"/><box class="picture tall"/></slide>
      <slide><box class="picture copy"/></slide>
    </deck>"#;
    let deck = parse_deck_str(source, Some(dir.path())).unwrap();
    let laid = layout_deck(&style_deck(&deck));
    let mut archive = open_zip(render_pptx_bytes(&laid, Some(dir.path())).unwrap());

    assert_eq!(
        archive
            .file_names()
            .map(Result::unwrap)
            .filter(|p| p.starts_with("ppt/media/"))
            .count(),
        2
    );
    assert_eq!(read_entry(&mut archive, "ppt/media/image1.svg"), square);
    assert_eq!(read_entry(&mut archive, "ppt/media/image2.svg"), tall);
    let rels = read_entry(&mut archive, "ppt/slides/_rels/slide2.xml.rels");
    assert!(rels.contains(r#"Target="../media/image1.svg""#), "{rels}");
    let slide = read_entry(&mut archive, "ppt/slides/slide2.xml");
    assert!(
        slide.contains(r#"<a:srcRect l="0" t="25000" r="0" b="25000"/>"#),
        "{slide}"
    );
}

#[test]
fn emits_native_smartart_from_tag_attr_and_css() {
    let html = r##"
        <deck title="SmartArt Test" theme="default">
          <style>
            :root { --hl: #6929C4; }
            .accent { background: var(--hl); color: #FFFFFF; }
            .css-mat { smartart: matrix; }
          </style>
          <slide name="SmartArt" padding="24pt" gap="12pt">
            <smartart type="chevron" height="100pt">
              <item title="Step A">First</item>
              <item title="Step B" class="accent">Second</item>
            </smartart>
            <ul smartart="arrow-process" height="100pt">
              <li>Alpha</li>
              <li>Beta</li>
            </ul>
            <div class="css-mat" height="140pt">
              <box><p>Q1</p></box>
              <box><p>Q2</p></box>
              <box><p>Q3</p></box>
              <box><p>Q4</p></box>
            </div>
          </slide>
        </deck>
        "##;
    let laid = lay_out(html);
    assert!(
        laid.diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        laid.diagnostics
    );
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());

    // All 3 SmartArt diagrams should emit all 5 native OOXML parts
    for n in 1..=3 {
        for part in ["data", "layout", "colors", "quickStyle", "drawing"] {
            let path = format!("ppt/diagrams/{part}{n}.xml");
            assert!(archive.by_name(&path).is_ok(), "missing {path}");
        }
    }

    let ct = read_entry(&mut archive, "[Content_Types].xml");
    assert!(ct.contains("/ppt/diagrams/data3.xml"));
    assert!(ct.contains("diagramDrawing+xml"));

    let data1 = read_entry(&mut archive, "ppt/diagrams/data1.xml");
    assert!(data1.contains("chevron1"));
    assert!(data1.contains("6929C4"));
    assert!(data1.contains("dsp:dataModelExt"));

    let rels = read_entry(&mut archive, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("relationships/diagramData"));
    assert!(rels.contains("relationships/diagramDrawing"));

    let draw1 = read_entry(&mut archive, "ppt/diagrams/drawing1.xml");
    assert!(draw1.contains("<a:gd name=\"adj\""));
}

#[test]
fn smartart_picture_is_bound_to_the_data_model() {
    let dir = tempfile::tempdir().unwrap();
    let image = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;
    std::fs::write(dir.path().join("sample.svg"), image).unwrap();
    let html = r#"
        <deck><slide>
          <smartart type="captioned-pictures" height="180pt">
            <item img="sample.svg" title="With a picture" />
            <item title="Without a picture" />
          </smartart>
        </slide></deck>
    "#;
    let deck = parse_deck_str(html, Some(dir.path())).unwrap();
    let laid = layout_deck(&style_deck(&deck));
    let mut archive = open_zip(render_pptx_bytes(&laid, Some(dir.path())).unwrap());

    let data = read_entry(&mut archive, "ppt/diagrams/data1.xml");
    let relationships = read_entry(&mut archive, "ppt/diagrams/_rels/data1.xml.rels");
    let layout = read_entry(&mut archive, "ppt/diagrams/layout1.xml");
    let drawing = read_entry(&mut archive, "ppt/diagrams/drawing1.xml");
    assert_eq!(data.matches(r#"<a:blip r:embed="rId1""#).count(), 1);
    assert!(relationships.contains(r#"Target="../media/image1.svg""#));
    assert_eq!(layout.matches(r#"blipPhldr="1""#).count(), 1);
    assert!(!layout.contains("r:blip"));
    assert!(drawing.contains(r#"<a:blip r:embed="rId1""#));
}

#[test]
fn emits_rich_math_and_sup_inside_table_cells() {
    let html = r#"
        <deck title="Table Rich">
          <slide padding="24pt">
            <table>
              <thead><tr><th>Ref</th><th>Bound</th></tr></thead>
              <tbody>
                <tr><td>Cleve</td><td><m>N^{1/2 + o(1)}</m> and 2<sup>10</sup></td></tr>
              </tbody>
            </table>
          </slide>
        </deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.contains("<m:oMath>"));
    assert!(s1.contains("baseline=\"30000\""));
}

#[test]
fn emits_styled_multi_paragraph_native_table_cells() {
    let html = r##"<deck><slide><table col-widths="auto"><tr><td valign="top" padding="3pt 7pt" border-left-color="#ff0000"><p>First</p><p>Second</p></td><td>Other</td></tr></table></slide></deck>"##;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.contains("<a:tbl>"));
    assert!(s1.contains("marL=\"88900\""));
    assert!(s1.contains("anchor=\"t\""));
    assert!(s1.matches("<a:p>").count() >= 2);
    assert!(s1.contains("<a:lnL w=\""));
    assert!(s1.contains("First") && s1.contains("Second"));
}

#[test]
fn suppresses_inherited_borders_on_borderless_native_tables() {
    let html = r#"<deck><slide><table borders="none"><tr><td>One</td></tr></table></slide></deck>"#;
    let slide = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    for edge in ["lnL", "lnR", "lnT", "lnB"] {
        assert!(slide.contains(&format!("<a:{edge}><a:noFill/></a:{edge}>")));
    }
}

#[test]
fn table_overlays_and_build_time_conditional_fill_stay_editable() {
    let html = r##"<deck><script>export const useGood = true;</script><slide><table col-widths="auto"><tr>
      <td colspan="2" p-if="true" bg="{{ useGood ? '#ffeecc' : '#000000' }}">Conditional
        <data-bar value="0.7" color="#0f62fe" track="#eeeeee"/>
        <sparkline values="1,4,2,5" color="#ff0000"/>
        <box><shape kind="ellipse" color="#00aa00"/></box>
      </td><td p-if="false" bg="#000000">Not shown</td>
    </tr></table></slide></deck>"##;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.contains("<a:tbl>"));
    assert!(s1.contains("Conditional"));
    assert!(!s1.contains("Not shown"));
    assert!(s1.contains("FFEECC"));
    assert!(s1.contains("<p:sp>"));
    assert!(s1.matches("<p:sp>").count() >= 3);
    assert!(s1.contains("<a:prstGeom prst=\"ellipse\""));
    assert!(s1.matches("prst=\"straightConnector1\"").count() >= 3);
    assert!(s1.contains("gridSpan=\"2\""));
}

#[test]
fn table_overlays_animate_with_their_table() {
    // A sparkline is drawn as connector shapes beside the table frame, so each table effect
    // must also target those shapes or the line would sit on the slide before the table enters.
    for table in [
        r#"<table animate-sequence='[{"effect":"entrance-fade","trigger":"after-previous","durationMs":400}]'>"#,
        r#"<table animate="fade">"#,
    ] {
        let html = format!(
            r##"<deck><slide>{table}<tr><td>Row</td><td><sparkline values="1,4,2,5" color="#ff0000"/></td></tr></table></slide></deck>"##
        );
        let s1 = read_entry(&mut render_archive(&html), "ppt/slides/slide1.xml");
        let connectors: Vec<&str> = s1
            .split("<p:cxnSp>")
            .skip(1)
            .filter_map(|shape| shape.split("<p:cNvPr id=\"").nth(1)?.split('"').next())
            .collect();
        assert_eq!(connectors.len(), 3, "{table}");
        for id in connectors {
            assert!(
                s1.contains(&format!("<p:spTgt spid=\"{id}\"")),
                "{table}: sparkline segment {id} is not animated"
            );
        }
    }
}

#[test]
fn chart_builds_play_one_part_after_another() {
    // PowerPoint plays a chart build only from one effect per part. With a single effect on
    // the whole chart it wipes the chart in at once, whatever the build list says.
    let html = r##"<deck><slide>
        <chart kind="stacked_column" categories="A, B, C" animate-sequence='[{"effect":"entrance-wipe","trigger":"with-previous","delayMs":300,"durationMs":500,"build":"series"}]'>
          <series name="One" values="1,2,3"/><series name="Two" values="2,3,4"/>
        </chart>
        <chart kind="line" categories="A, B, C" animate-sequence='[{"effect":"entrance-fade","trigger":"after-previous","durationMs":200,"build":"category"}]'>
          <series name="Line" values="1,2,3"/>
        </chart>
      </slide></deck>"##;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    let effects: Vec<(&str, &str)> = s1
        .split(r#"presetClass="entr""#)
        .skip(1)
        .map(|effect| {
            let delay = effect.split(r#"<p:cond delay=""#).nth(1).unwrap();
            let part = effect.split("<a:chart ").nth(1).unwrap();
            (
                delay.split('"').next().unwrap(),
                part.split("/>").next().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        effects,
        [
            (
                "300",
                r#"seriesIdx="-3" categoryIdx="-3" bldStep="gridLegend""#
            ),
            ("300", r#"seriesIdx="0" categoryIdx="-4" bldStep="series""#),
            ("800", r#"seriesIdx="1" categoryIdx="-4" bldStep="series""#),
            // A line builds by segment, so its first category appears with the second.
            (
                "0",
                r#"seriesIdx="-3" categoryIdx="-3" bldStep="gridLegend""#
            ),
            ("0", r#"seriesIdx="-4" categoryIdx="1" bldStep="category""#),
            (
                "200",
                r#"seriesIdx="-4" categoryIdx="2" bldStep="category""#
            ),
        ]
    );
    // The line chart's block waits for every part of the first build: 300 + 2 × 500 ms.
    assert!(s1.contains(r#"<p:cond delay="1300"/>"#), "{s1}");
    assert_eq!(s1.matches(r#"<a:bldChart bld="series"/>"#).count(), 1);
    assert_eq!(s1.matches(r#"<a:bldChart bld="category"/>"#).count(), 1);
}

#[test]
fn table_paragraph_marks_use_the_cell_text_size() {
    // PowerPoint sizes an empty paragraph by its paragraph mark, which defaults to 18 pt. An
    // empty cell (here the one holding a sparkline) would make its row taller than the layout,
    // push every later row down, and leave the overlay shapes out of line with their rows.
    let html = r##"<deck><slide><table style="font-size: 9pt; font-family: Georgia"><tr><th>Line</th><th>Trend</th></tr><tr><td>Row</td><td><sparkline values="1,4,2,5" color="#ff0000"/></td></tr></table></slide></deck>"##;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    let table = s1
        .split("<a:tbl>")
        .nth(1)
        .and_then(|t| t.split("</a:tbl>").next())
        .unwrap();
    let paragraphs: Vec<&str> = table.split("<a:p>").skip(1).collect();
    assert_eq!(paragraphs.len(), 4);
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let mark = paragraph
            .split("<a:endParaRPr ")
            .nth(1)
            .unwrap_or_else(|| panic!("paragraph {index} has no paragraph mark properties"));
        assert!(mark.contains(r#"sz="900""#), "paragraph {index}: {mark}");
        assert!(
            mark.contains(r#"<a:latin typeface="Georgia"/>"#),
            "paragraph {index}: {mark}"
        );
        let header = index < 2;
        assert!(
            mark.contains(if header { r#"b="1""# } else { r#"b="0""# }),
            "paragraph {index}: {mark}"
        );
    }
}

#[test]
fn emits_connectors_braces_and_image_src_rect() {
    let html = r##"
        <deck title="P1 Features">
          <slide padding="24pt" gap="12pt">
            <row gap="40pt">
              <box id="a" width="80pt" height="40pt"><p>A</p></box>
              <box id="b" width="80pt" height="40pt"><p>B</p></box>
            </row>
            <shape kind="brace-down" width="200pt" height="20pt" />
            <connector from="#a" to="#b" routing="curved" arrow="both" dashed="true" label="flow" />
            <img src="examples/assets/sample.png" width="120pt" height="60pt" crop="0,10%,0,10%" />
          </slide>
        </deck>
        "##;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.contains("<p:cxnSp>"));
    assert!(s1.contains("curvedConnector3"));
    assert!(s1.contains("<a:prstDash val=\"dash\"/>"));
    assert!(s1.contains("rightBrace"));
    assert!(s1.contains("rot=\"5400000\""));
    assert!(s1.contains("conn-label"));
}

#[test]
fn emits_nested_merged_tables_and_custom_slide_layouts() {
    let html = r##"
        <deck title="P2 Test" transition="fade">
          <layout name="divider">
            <box width="80pt" height="4pt" bg="primary" />
            <slot />
          </layout>
          <slide layout="divider" padding="24pt">
            <h1>Section</h1>
          </slide>
          <slide transition="none" padding="24pt">
            <table borders="all">
              <thead><tr><th>Root</th><th colspan="2">Cases</th></tr></thead>
              <tbody>
                <tr>
                  <td>1</td>
                  <td colspan="2">
                    <table>
                      <tr><td>0</td><td>T=1</td></tr>
                      <tr><td>-inf</td><td>T=0</td></tr>
                    </table>
                  </td>
                </tr>
              </tbody>
            </table>
          </slide>
        </deck>
        "##;
    let laid = lay_out(html);
    assert_no_diagnostics(&laid);
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    assert!(archive.by_name("ppt/slideLayouts/slideLayout2.xml").is_ok());

    let s1_rels = read_entry(&mut archive, "ppt/slides/_rels/slide1.xml.rels");
    assert!(s1_rels.contains("slideLayout2.xml"));

    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<p:transition"));

    let s2 = read_entry(&mut archive, "ppt/slides/slide2.xml");
    assert!(!s2.contains("<p:transition"));
    assert!(s2.contains("gridSpan=\"2\""));
    assert!(s2.contains("rowSpan=\"2\""));
    assert!(s2.contains("hMerge=\"1\""));
    assert!(s2.contains("vMerge=\"1\""));
}

#[test]
fn slot_layout_places_slide_content_inside_the_band() {
    let html = r##"
        <deck>
          <style> slide { padding: 20pt; } </style>
          <layout name="divider">
            <box height="200pt" bg="primary"><slot /></box>
          </layout>
          <slide layout="divider" no-header no-footer><h1>Inside</h1></slide>
        </deck>
        "##;
    let laid = lay_out(html);
    assert_no_diagnostics(&laid);
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());

    let layout_xml = read_entry(&mut archive, "ppt/slideLayouts/slideLayout2.xml");
    assert!(layout_xml.contains(r#"cy="2540000""#), "band is 200pt tall");

    // The slide text starts at (20pt, 20pt) = 254000 EMU, which is inside the 200pt band.
    let slide_xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(slide_xml.contains("Inside"));
    assert!(
        slide_xml.contains(r#"<a:off x="254000" y="254000"/>"#),
        "slide text not placed at the band's padded origin: {slide_xml}"
    );
}

#[test]
fn emits_codeblocks_inline_formatting_and_internal_slide_links() {
    let html = r##"
        <deck title="v0.2 Authoring">
          <slide name="TOC" padding="24pt" gap="12pt">
            <p>Jump to <a href="#Code Slide">Code</a> or <a href="#slide-2">Slide 2</a> or <s>old</s> <mark>highlight</mark> <code>fn()</code></p>
          </slide>
          <slide name="Code Slide" padding="24pt" gap="12pt">
            <codeblock lang="rust" title="lib.rs" line-numbers highlight="2">
              fn add(a: i32, b: i32) -> i32 {
                  a + b
              }
            </codeblock>
          </slide>
        </deck>
        "##;
    let mut archive = render_archive(html);

    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("ppaction://hlinksldjump"));
    assert!(s1.contains("strike=\"sngStrike\""));
    assert!(s1.contains("<a:highlight>"));
    assert!(s1.contains("Menlo"));

    let s1_rels = read_entry(&mut archive, "ppt/slides/_rels/slide1.xml.rels");
    assert!(s1_rels.contains("Target=\"slide2.xml\""));
    assert!(!s1_rels.contains("TargetMode=\"External\""));

    let s2 = read_entry(&mut archive, "ppt/slides/slide2.xml");
    assert!(s2.contains("codeblock-title"));
    assert!(s2.contains("codeblock-highlight"));
    assert!(s2.contains("codeblock-text"));
    assert!(s2.contains("lib.rs"));
    assert!(s2.contains("xml:space=\"preserve\""));
}

#[test]
fn emits_z_index_order_per_side_and_dashed_borders_and_css_typography() {
    let html = r#"
        <deck title="CSS Polish">
          <style>
            .front { position: absolute; left: 20pt; top: 20pt; z-index: 10; }
            .back { position: absolute; left: 20pt; top: 20pt; z-index: 1; }
            .callout { border-left: 4pt solid #0F62FE; padding: 12pt; }
            .dashed { border: 1.5pt dashed #333333; padding: 8pt; }
            .kicker { text-transform: uppercase; letter-spacing: 1.2pt; text-decoration: underline; }
            .css-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10pt; }
            .span2 { grid-column: span 2; }
          </style>
          <slide padding="24pt" gap="12pt">
            <box class="front"><p>Front</p></box>
            <box class="back"><p>Back</p></box>
            <box class="callout"><p class="kicker">section title</p></box>
            <box class="dashed"><p>Dashed box</p></box>
            <div class="css-grid">
              <box class="span2"><p>Wide</p></box>
              <box><p>Narrow</p></box>
            </div>
          </slide>
        </deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    // Back (z-index: 1) must appear before Front (z-index: 10)
    assert!(s1.find("Back").unwrap() < s1.find("Front").unwrap());
    assert!(s1.contains("border-side"));
    assert!(s1.contains("<a:prstDash val=\"dash\"/>"));
    assert!(s1.contains("SECTION TITLE"));
    assert!(s1.contains("spc=\"120\""));
    assert!(s1.contains("u=\"sng\""));
}

#[test]
fn emits_nested_z_index_contexts_as_atomic_editable_groups() {
    let html = r#"
        <deck><slide>
          <box id="outer-low" group style="position:absolute;left:40pt;top:40pt;width:240pt;height:120pt;z-index:2">
            <box id="inner-high" style="position:absolute;left:20pt;top:20pt;width:100pt;height:40pt;z-index:99"><p>InnerHigh</p></box>
          </box>
          <box id="outer-mid" style="position:absolute;left:40pt;top:40pt;width:240pt;height:120pt;z-index:3"><p>OuterMid</p></box>
        </slide></deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.find("InnerHigh").unwrap() < s1.find("OuterMid").unwrap());
    assert_eq!(s1.matches("<p:grpSp>").count(), 3, "{s1}");
    assert!(s1.contains("name=\"outer-low\""));
    assert!(s1.contains("name=\"inner-high\""));
    assert!(s1.contains("name=\"outer-mid\""));
}

#[test]
fn emits_z_index_order_for_static_flex_items() {
    let html = r#"
        <deck><slide><row>
          <box id="front" style="z-index:5"><p>FlexFront</p></box>
          <box id="back" style="z-index:1"><p>FlexBack</p></box>
        </row></slide></deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.find("FlexBack").unwrap() < s1.find("FlexFront").unwrap());
    assert_eq!(s1.matches("<p:grpSp>").count(), 2, "{s1}");
}

#[test]
fn emits_transformed_containers_as_atomic_stacking_contexts() {
    let html = r#"
        <deck><slide><box style="display:block">
          <box id="translated" style="transform:translate(5pt,0pt)"><p>Translated</p></box>
          <p>Flow</p>
        </box></slide></deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    assert!(s1.find("Flow").unwrap() < s1.find("Translated").unwrap());
    assert!(s1.contains("name=\"translated\""));
    assert!(s1.contains("<p:grpSp>"));
}

#[test]
fn emits_uniform_explicit_group_scale_with_native_child_coordinate_space() {
    let html = r#"
        <deck><slide>
          <box id="scaled" group width="200pt" height="100pt"
               style="transform:scale(1.5);transform-origin:0 0">
            <p>Editable text</p>
            <shape kind="rect" width="20pt" height="20pt"/>
            <connector x1="0pt" y1="0pt" x2="40pt" y2="20pt" arrow="none"/>
          </box>
        </slide></deck>
        "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    let group_name = s1.find("name=\"scaled\"").unwrap();
    let group = &s1[group_name..];
    assert!(
        group.contains("<a:ext cx=\"3810000\" cy=\"1905000\"/>"),
        "{group}"
    );
    assert!(
        group.contains("<a:chExt cx=\"2540000\" cy=\"1270000\"/>"),
        "{group}"
    );
    assert!(group.contains("Editable text"));
    assert!(group.contains("<p:sp>"));
    assert!(group.contains("<p:cxnSp>"));
}

#[test]
fn emits_morph_transition_and_triggered_animations() {
    let html = r#"
        <deck title="Animations">
          <slide transition="morph" padding="24pt" gap="12pt">
            <h1 animate="fly-in" animate-dir="right" animate-order="1">Title</h1>
            <p animate="fade" animate-trigger="with-previous" animate-delay="200ms" animate-order="2">Sub</p>
            <p animate="grow" animate-trigger="after-previous" animate-order="3">Grow</p>
            <p animate="fade-out" animate-order="4">Exit</p>
          </slide>
          <slide transition="cover" transition-dir="up" padding="24pt">
            <p>Next</p>
          </slide>
        </deck>
        "#;
    let mut archive = render_archive(html);

    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<mc:AlternateContent"));
    assert!(s1.contains("<p159:morph option=\"byObject\"/>"));
    assert!(s1.contains("slide(fromRight)"));
    assert!(s1.contains("nodeType=\"withEffect\""));
    assert!(s1.contains("delay=\"200\""));
    assert!(s1.contains("nodeType=\"afterEffect\""));
    assert!(s1.contains("<p:animScale>"));
    assert!(s1.contains("presetClass=\"exit\""));

    let s2 = read_entry(&mut archive, "ppt/slides/slide2.xml");
    assert!(s2.contains("<p:cover dir=\"u\"/>"));
}

#[test]
fn emits_sections_rich_notes_and_metadata() {
    let html = r#"
        <deck title="Enterprise Deck" author="Alice" subject="Q4 Plan" company="Acme Corp" description="Quarterly review" keywords="q4,finance">
          <section name="Overview">
            <slide name="Intro" padding="24pt">
              <h1>Welcome</h1>
              <notes>
                <p>Remember to <b>emphasize</b> <a href="https://example.com">key metrics</a>.</p>
                <ul>
                  <li>Point <i>one</i></li>
                  <li>Point two</li>
                </ul>
              </notes>
            </slide>
          </section>
          <section name="Details">
            <slide name="Deep Dive" padding="24pt">
              <h1>Details</h1>
            </slide>
          </section>
        </deck>
        "#;
    let deck = parse_deck_str(html, None).unwrap();
    assert_eq!(deck.sections.len(), 2);
    let laid = layout_deck(&style_deck(&deck));
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());

    let core = read_entry(&mut archive, "docProps/core.xml");
    assert!(core.contains("<dc:creator>Alice</dc:creator>"));
    assert!(core.contains("<dc:subject>Q4 Plan</dc:subject>"));
    assert!(core.contains("<dc:description>Quarterly review</dc:description>"));
    assert!(core.contains("<cp:keywords>q4,finance</cp:keywords>"));

    let app = read_entry(&mut archive, "docProps/app.xml");
    assert!(app.contains("<Company>Acme Corp</Company>"));

    let pres = read_entry(&mut archive, "ppt/presentation.xml");
    assert!(pres.contains("<p14:sectionLst"));
    assert!(pres.contains("name=\"Overview\""));
    assert!(pres.contains("name=\"Details\""));

    let notes1 = read_entry(&mut archive, "ppt/notesSlides/notesSlide1.xml");
    assert!(notes1.contains("emphasize"));
    assert!(notes1.contains("b=\"1\""));
    assert!(notes1.contains("<a:buChar char=\"•\"/>"));
    assert!(notes1.contains("<a:hlinkClick"));

    let ct = read_entry(&mut archive, "[Content_Types].xml");
    assert!(ct.contains("/ppt/notesSlides/notesSlide1.xml"));
}

#[test]
fn emits_native_slide_section_and_summary_zooms_with_fallbacks() {
    let html = r#"<deck>
      <slide name="Contents"><zoom target="Deep dive" width="220pt" height="124pt"/><zoom type="section" target="Details"/></slide>
      <section name="Overview"><slide name="Intro"><h1>Overview cover</h1></slide></section>
      <section name="Details"><slide name="Deep dive"><h1>Details cover</h1></slide></section>
      <slide name="Summary"><zoom type="summary"><zoom target="section:Overview"/><zoom target="section:Details"/></zoom></slide>
    </deck>"#;
    let mut archive = render_archive(html);
    let contents = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(contents.contains("mc:AlternateContent"));
    assert!(contents.contains("pslz:sldZm"));
    assert!(contents.contains("psez:sectionZm"));
    assert!(contents.contains("p:pic"));
    assert!(contents.contains("hlinksldjump"));
    assert!(contents.contains("returnToParent=\"1\""));
    let presentation = read_entry(&mut archive, "ppt/presentation.xml");
    assert_eq!(presentation.matches(r#"name="Default Section""#).count(), 2);
    for slide_id in 256..=259 {
        assert_eq!(
            presentation
                .matches(&format!(r#"<p14:sldId id="{slide_id}"/>"#))
                .count(),
            1
        );
    }
    let overview = "{00000001-0000-4000-8000-000000000001}";
    let details = "{00000001-0000-4000-8000-000000000002}";
    assert!(presentation.contains(&format!("name=\"Overview\" id=\"{overview}\"")));
    assert!(presentation.contains(&format!("name=\"Details\" id=\"{details}\"")));
    assert!(contents.contains(&format!("sectionId=\"{details}\"")));
    let summary = read_entry(&mut archive, "ppt/slides/slide4.xml");
    assert!(summary.contains("psuz:summaryZm"));
    assert!(summary.contains("psuz:summaryZmObj"));
    assert!(summary.contains("fixedLayout"));
    assert!(summary.contains("<psuz:zmPr"));
    assert!(summary.contains("<p166:blipFill>"));
    assert_eq!(summary.matches("ppaction://hlinksldjump").count(), 2);
    assert!(summary.contains(&format!("sectionId=\"{overview}\"")));
    assert!(summary.contains(&format!("sectionId=\"{details}\"")));
    assert!(archive.by_name("ppt/media/image1.png").is_ok());
}

#[test]
fn zoom_tiles_are_relative_to_the_frame_but_fallback_pictures_stay_on_the_slide() {
    let html = r#"<deck>
      <slide padding="40pt">
        <zoom target="One" width="200pt" height="110pt"/>
        <zoom type="section" target="Second" width="200pt" height="110pt"/>
        <zoom type="summary" width="406pt" height="110pt">
          <zoom target="section:First"/><zoom target="section:Second"/>
        </zoom>
      </slide>
      <section name="First"><slide name="One"><p>First</p></slide></section>
      <section name="Second"><slide name="Two"><p>Second</p></slide></section>
    </deck>"#;
    let mut archive = render_archive(html);
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let frames: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("AlternateContent"))
        .collect();
    assert_eq!(frames.len(), 3);
    for frame in frames {
        let offsets: Vec<_> = frame
            .descendants()
            .filter(|n| n.has_tag_name("off"))
            .map(|n| {
                (
                    n.attribute("x").unwrap().parse::<i64>().unwrap(),
                    n.attribute("y").unwrap().parse::<i64>().unwrap(),
                )
            })
            .collect();
        let (x, y) = offsets[0];
        assert!(x > 0 && y > 0);
        // Frame, native tiles, optional fallback group, fallback pictures.
        if frame.descendants().any(|n| n.has_tag_name("summaryZm")) {
            let step = presentlib_ir::units::pt_to_emu(206.0);
            assert_eq!(
                offsets,
                [(x, y), (0, 0), (step, 0), (x, y), (x, y), (x + step, y)]
            );
        } else {
            assert_eq!(offsets, [(x, y), (0, 0), (x, y)]);
        }
    }
}

#[test]
fn rejects_missing_zoom_targets() {
    let laid = lay_out(r#"<deck><slide><zoom target="Missing"/></slide></deck>"#);
    assert!(matches!(
        render_pptx_bytes(&laid, None),
        Err(PptxError::InvalidZoom(_))
    ));
}

#[test]
fn default_export_has_no_zoom_parts_or_extensions() {
    let mut archive = render_archive("<deck><slide><h1>Plain</h1></slide></deck>");
    let slide = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(!slide.contains("AlternateContent"));
    assert!(archive.by_name("ppt/media/image1.png").is_err());
}

#[test]
fn balanced_headings_export_as_native_soft_breaks() {
    let source = "alpha bravo charlie delta echo foxtrot golf hotel";
    let html = format!(
        r#"<deck><style>
            h1 {{ width:220pt; height:100pt; font-family:monospace; font-size:16pt;
                 line-height:20pt; text-wrap:balance; }}
        </style><slide><h1>{source}</h1></slide></deck>"#
    );
    let mut archive = render_archive(&html);
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    let document = roxmltree::Document::parse(&xml).unwrap();
    let heading = document
        .descendants()
        .find(|node| {
            node.has_tag_name(("p", "sp"))
                && node.descendants().any(|child| {
                    child.has_tag_name(("a", "t"))
                        && child.text().is_some_and(|text| text.contains("alpha"))
                })
        })
        .expect("editable heading shape");
    let mut exported_text = String::new();
    let mut breaks = 0;
    for node in heading.descendants() {
        if node.has_tag_name(("a", "t")) {
            exported_text.push_str(node.text().unwrap_or_default());
        } else if node.has_tag_name(("a", "br")) {
            exported_text.push('\n');
            breaks += 1;
        }
    }
    assert_eq!(breaks, 2);
    assert_eq!(exported_text.replace('\n', ""), source);
}

#[test]
fn embeds_custom_fonts_and_respects_font_embed_none() {
    let html = r#"
        <deck title="Font Embed">
          <slide padding="24pt"><h1>Custom</h1></slide>
        </deck>
        "#;
    let mut laid = lay_out(html);
    laid.loaded_fonts.push(presentlib_layout::LoadedFont {
        family: "Brand Sans".to_string(),
        weight: presentlib_ir::Weight::Regular,
        italic: false,
        embed: true,
        ext: "ttf".to_string(),
        bytes: vec![0, 1, 0, 0, 0, 0],
    });
    laid.loaded_fonts.push(presentlib_layout::LoadedFont {
        family: "Preview Only".to_string(),
        weight: presentlib_ir::Weight::Bold,
        italic: false,
        embed: false,
        ext: "otf".to_string(),
        bytes: vec![b'O', b'T', b'T', b'O'],
    });

    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());

    let pres = read_entry(&mut archive, "ppt/presentation.xml");
    assert!(pres.contains("<p:embeddedFontLst>"));
    assert!(pres.contains("typeface=\"Brand Sans\""));
    assert!(!pres.contains("Preview Only"));

    assert!(archive.by_name("ppt/fonts/font1.fntdata").is_ok());
    assert!(archive.by_name("ppt/fonts/font2.fntdata").is_err());

    let ct = read_entry(&mut archive, "[Content_Types].xml");
    assert!(ct.contains("Extension=\"fntdata\""));
    assert!(ct.contains("application/x-fontdata"));
}

#[test]
fn template_override_is_loaded_before_the_deck_attribute() {
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("presentlib-template-{}-{id}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("deck.html");
    let template = dir.join("brand.pptx");
    std::fs::write(&path, r#"<deck template="missing.pptx"><slide/></deck>"#).unwrap();
    std::fs::write(&template, corporate_template_bytes()).unwrap();
    let original = presentlib_parse::parse_deck_file(&path);
    let overridden = presentlib_parse::parse_deck_file_with_template(&path, Some(&template));
    std::fs::remove_dir_all(&dir).unwrap();

    assert!(matches!(
        original,
        Err(presentlib_parse::ParseError::Template(_))
    ));
    let template = overridden.unwrap().template_pkg.unwrap();
    assert_eq!(template.heading_font.as_deref(), Some("Georgia"));
}

fn corporate_template() -> std::sync::Arc<presentlib_ir::TemplatePackage> {
    let bytes = corporate_template_bytes();
    std::sync::Arc::new(presentlib_parse::parse_template(&bytes).unwrap())
}

#[test]
fn drawingml_theme_tokens_round_trip_through_a_template() {
    let html = r##"<deck>
      <style>:root {
        --text: #010101; --background: #020202; --muted: #030303; --surface: #040404;
        --primary: #050505; --purple: #060606; --teal: #070707; --navy: #080808;
        --red: #090909; --orange: #d9822b; --neutral: #dcdcdc;
        --font-heading: Georgia; --font-body: Calibri;
      }</style>
      <slide><p>Template source</p></slide>
    </deck>"##;
    let original = lay_out(html);
    let bytes = render_pptx_bytes(&original, None).unwrap();
    let mut deck = parse_deck_str(
        "<deck><slide><p>Template destination</p></slide></deck>",
        None,
    )
    .unwrap();
    deck.template_pkg = Some(std::sync::Arc::new(
        presentlib_parse::parse_template(&bytes).unwrap(),
    ));
    let styled = style_deck(&deck);
    for (slot, token, hex) in [
        ("dk1", "text", "#010101"),
        ("lt1", "background", "#020202"),
        ("dk2", "muted", "#030303"),
        ("lt2", "surface", "#040404"),
        ("accent1", "primary", "#050505"),
        ("accent2", "purple", "#060606"),
        ("accent3", "teal", "#070707"),
        ("accent4", "navy", "#080808"),
        ("accent5", "red", "#090909"),
        ("accent6", "orange", "#d9822b"),
    ] {
        let expected = presentlib_ir::Color::from_hex(hex);
        assert_eq!(styled.theme.resolve_color(slot), expected, "{slot}");
        assert_eq!(styled.theme.resolve_color(token), expected, "{token}");
    }
    assert_eq!(styled.theme.heading_font, "Georgia");
    assert_eq!(styled.theme.body_font, "Calibri");
}

#[test]
fn transparent_box_keeps_a_native_body_binding() {
    let mut deck = parse_deck_str(
        r#"<deck><slide layout="Title and Content"><box placeholder="body"><p>Child</p></box></slide></deck>"#,
        None,
    ).unwrap();
    let bytes = template_fixture::corporate_template_bytes_with_slots(&["body"]);
    deck.template_pkg = Some(std::sync::Arc::new(
        presentlib_parse::parse_template(&bytes).unwrap(),
    ));
    let laid = layout_deck(&style_deck(&deck));
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert_eq!(xml.matches(r#"<p:ph type="body" idx="3"/>"#).count(), 1);
    assert!(xml.contains(">Child</a:t>"));
}

#[test]
fn corporate_defaults_use_the_layout_that_supplies_the_placeholders() {
    let mut deck = parse_deck_str(
        r#"<deck><slide><h1 placeholder="title">Title</h1></slide></deck>"#,
        None,
    )
    .unwrap();
    deck.template_pkg = Some(corporate_template());
    let laid = layout_deck(&style_deck(&deck));
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let slide = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(slide.contains(r#"<p:ph type="title" idx="42"/>"#));
    let rels = read_entry(&mut archive, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains(r#"Target="../slideLayouts/slideLayout2.xml""#));
}

#[test]
fn corporate_chart_table_and_media_keep_their_native_placeholder_ids() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("video.mp4"), b"test media bytes").unwrap();
    let html = r#"<deck><slide show-master-artwork="false">
        <chart placeholder="chart" kind="column" categories="Q1,Q2">
          <series name="Orders" values="9,12" />
        </chart>
        <table placeholder="table"><tr><td>Q4</td><td>12</td></tr></table>
        <video placeholder="media" src="video.mp4"/>
        <p placeholder="chart">Invalid chart binding stays in flow</p>
      </slide></deck>"#;
    let mut deck = parse_deck_str(html, Some(dir.path())).unwrap();
    let bytes = template_fixture::corporate_template_bytes_with_slots(&["chart", "tbl", "media"]);
    deck.template_pkg = Some(std::sync::Arc::new(
        presentlib_parse::parse_template(&bytes).unwrap(),
    ));
    let styled = style_deck(&deck);
    assert_ne!(
        styled.slides[0].root.children[3].style.position,
        presentlib_style::Position::Absolute
    );
    let laid = presentlib_layout::layout_deck_with(
        &styled,
        presentlib_layout::LayoutOptions {
            base_dir: Some(dir.path()),
            ..Default::default()
        },
    );
    assert!(
        laid.diagnostics
            .iter()
            .any(|d| d.message.contains("is incompatible with <p>"))
    );
    let table = &laid.slides[0].root.children[1];
    let slot = deck
        .template_pkg
        .as_ref()
        .unwrap()
        .find_placeholder(None, "table")
        .unwrap();
    assert!(table.rect.height < slot.height_pt);
    let mut archive = open_zip(render_pptx_bytes(&laid, Some(dir.path())).unwrap());
    let xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    for (kind, index) in [("chart", 3), ("tbl", 4), ("media", 5)] {
        let marker = format!(r#"<p:ph type="{kind}" idx="{index}"/>"#);
        assert_eq!(xml.matches(&marker).count(), 1, "{marker}");
    }
    assert!(xml.contains(r#"showMasterSp="0""#));
}

#[test]
fn corporate_export_reports_incompatible_html_layouts() {
    let mut deck = parse_deck_str(
        r#"<deck><layout name="Local"><p>Branding</p><slot/></layout>
                <slide layout="Local"><p>Content</p></slide></deck>"#,
        None,
    )
    .unwrap();
    deck.template_pkg = Some(corporate_template());
    let laid = layout_deck(&style_deck(&deck));
    assert!(
        laid.diagnostics
            .iter()
            .any(|d| d.message.contains("HTML layout 'Local'"))
    );
    assert!(matches!(
        render_pptx_bytes(&laid, None),
        Err(PptxError::IncompatibleLayout(name)) if name == "Local"
    ));
}

#[test]
fn inherits_corporate_template_theme_layouts_and_placeholders() {
    let html = r#"
        <deck title="Corp Deck">
          <slide layout="Title Slide" padding="24pt">
            <h1 placeholder="title">Q4 Results</h1>
            <p>Freeform note</p>
          </slide>
        </deck>
        "#;
    let mut deck = parse_deck_str(html, None).unwrap();
    deck.template_pkg = Some(corporate_template());
    let styled = style_deck(&deck);
    assert_eq!(styled.theme.heading_font, "Georgia");
    assert_eq!(
        styled.theme.resolve_color("primary"),
        Some(presentlib_ir::Color::rgb(0x12, 0x34, 0x56))
    );
    let laid = layout_deck(&styled);
    assert_no_diagnostics(&laid);

    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<p:ph type=\"title\"/>"));
    // The title sits in the layout's frame, so the slide inherits it instead of repeating it.
    let title = laid.slides[0].root.children[0].rect;
    assert_eq!(
        (title.x, title.y, title.width, title.height),
        (72.0, 36.0, 576.0, 72.0)
    );
    let title_xml = s1
        .split("<p:sp>")
        .find(|sp| sp.contains("Q4 Results"))
        .unwrap();
    assert!(title_xml.contains("<p:spPr/>"), "{title_xml}");

    let theme_xml = read_entry(&mut archive, "ppt/theme/theme1.xml");
    assert!(theme_xml.contains("123456"));
}

#[test]
fn emits_svg_icons_rounded_images_gradients_bg_image_and_media() {
    let dir = std::env::temp_dir().join(format!("presentlib-v021-vis-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tiny_png = [
        0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    std::fs::write(dir.join("photo.png"), tiny_png).unwrap();
    std::fs::write(dir.join("demo.mp4"), b"fake-mp4-data").unwrap();
    std::fs::write(
        dir.join("mark.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="#0F62FE"/></svg>"##,
    )
    .unwrap();

    let html = r##"
        <deck title="Visuals">
          <style>
            .rad { background: radial-gradient(circle at 25% 30%, #FF0000 0%, #00FF00 50%, #0000FF 100%); }
            .bgimg { background-image: url("photo.png"); background-size: cover; }
            .rounded { border-radius: 12pt; }
            .circle { border-radius: 999pt; }
          </style>
          <slide padding="24pt" gap="12pt">
            <row gap="12pt">
              <box class="rad" width="120pt" height="60pt"><p>Radial</p></box>
              <box class="bgimg" width="120pt" height="60pt"><p>BG</p></box>
              <img class="rounded" src="photo.png" width="80pt" height="60pt" />
              <img class="circle" src="photo.png" width="60pt" height="60pt" />
            </row>
            <row gap="12pt">
              <svg width="48pt" height="48pt" viewBox="0 0 24 24">
                <rect x="2" y="2" width="20" height="20" fill="#0F62FE"/>
              </svg>
              <icon name="rocket" color="primary" width="32pt" height="32pt" />
              <img src="mark.svg" width="32pt" height="32pt" />
              <video src="demo.mp4" autoplay loop muted width="160pt" height="90pt" />
            </row>
          </slide>
        </deck>
        "##;
    let deck = parse_deck_str(html, Some(&dir)).unwrap();
    let styled = style_deck(&deck);
    let laid = presentlib_layout::layout_deck_with(
        &styled,
        presentlib_layout::LayoutOptions {
            base_dir: Some(&dir),
            ..Default::default()
        },
    );
    let mut archive = open_zip(render_pptx_bytes(&laid, Some(&dir)).unwrap());

    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<a:path path=\"circle\">"));
    assert!(s1.contains("<a:gs pos=\"50000\">"));
    assert!(s1.contains("prst=\"roundRect\""));
    assert!(s1.contains("prst=\"ellipse\""));
    assert!(s1.contains("<asvg:svgBlip"));
    assert!(s1.contains("<a:videoFile"));
    assert!(s1.contains("<p14:media"));
    assert!(s1.contains("<p:video>"));

    let ct = read_entry(&mut archive, "[Content_Types].xml");
    assert!(ct.contains("image/svg+xml"));
    assert!(ct.contains("video/mp4"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn background_position_moves_cover_crops_in_pptx_and_svg_without_tiling() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let html = r##"
        <deck title="Background positions">
          <style>
            .square-left {
              width: 120pt; height: 120pt;
              background-image: url("docs/images/guide/02-layout-and-styling/editable-paint.png");
              background-size: cover;
              background-position: left top;
            }
            .wide-right {
              width: 200pt; height: 80pt;
              background-image: url("docs/images/guide/02-layout-and-styling/editable-paint.png");
              background-size: cover;
              background-position: right bottom;
            }
            .overlay {
              width: 120pt; height: 60pt;
              background: linear-gradient(180deg, transparent, #00000099),
                url("docs/images/guide/02-layout-and-styling/editable-paint.png");
              background-size: cover;
              background-position: 25% 75%;
            }
          </style>
          <slide><box class="square-left"/></slide>
          <slide><box class="wide-right"/></slide>
          <slide><box class="overlay"/></slide>
        </deck>
        "##;
    let deck = parse_deck_str(html, Some(&base)).unwrap();
    let styled = style_deck(&deck);
    let laid = presentlib_layout::layout_deck_with(
        &styled,
        presentlib_layout::LayoutOptions {
            base_dir: Some(&base),
            ..Default::default()
        },
    );

    let svgs = presentlib_svg::render_deck_svgs(
        &laid,
        presentlib_svg::SvgOptions {
            base_dir: Some(base.clone()),
            ..Default::default()
        },
    );
    assert_eq!(svgs.len(), 3);
    for svg in &svgs {
        assert_eq!(svg.matches("<image ").count(), 1, "{svg}");
    }
    let square = laid.slides[0].root.children[0].rect;
    assert!(svgs[0].contains(&format!(
        "x=\"{:.2}\" y=\"{:.2}\" width=\"213.33\" height=\"120.00\"",
        square.x, square.y
    )));
    let wide = laid.slides[1].root.children[0].rect;
    assert!(svgs[1].contains(&format!(
        "x=\"{:.2}\" y=\"{:.2}\" width=\"200.00\" height=\"112.50\"",
        wide.x,
        wide.y - 32.5
    )));
    assert!(svgs[2].contains("linearGradient") && svgs[2].contains("preserveAspectRatio=\"none\""));

    let mut archive = open_zip(render_pptx_bytes(&laid, Some(&base)).unwrap());
    let square_xml = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(square_xml.contains("<a:srcRect l=\"0\" t=\"0\" r=\"43750\" b=\"0\"/>"));
    let wide_xml = read_entry(&mut archive, "ppt/slides/slide2.xml");
    assert!(wide_xml.contains("<a:srcRect l=\"0\" t=\"28889\" r=\"0\" b=\"0\"/>"));
    let overlay_xml = read_entry(&mut archive, "ppt/slides/slide3.xml");
    assert!(overlay_xml.contains("<a:srcRect l=\"0\" t=\"8333\" r=\"0\" b=\"2778\"/>"));
    assert!(overlay_xml.contains("<a:gradFill"));
}

#[test]
fn emits_mermaid_diagrams_as_native_shapes_and_connectors() {
    let html = r#"
        <deck title="Diagrams">
          <slide padding="24pt" gap="12pt">
            <diagram height="220pt">
              flowchart LR
                A[Client] -->|HTTPS| B{API Gateway}
                B -->|OK| C[(Postgres)]
            </diagram>
            <diagram height="200pt">
              sequenceDiagram
                participant U as User
                participant A as Auth
                U->>A: Login
                A-->>U: Token
            </diagram>
          </slide>
        </deck>
        "#;
    let laid = lay_out(html);
    assert_no_diagnostics(&laid);
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<p:sp>"));
    assert!(s1.contains("<p:cxnSp>"));
    assert!(s1.contains("API Gateway"));
    assert!(s1.contains("HTTPS"));
    assert!(s1.contains("Token"));

    let flowchart_shapes: Vec<_> = laid.slides[0].root.children[0]
        .children
        .iter()
        .filter(|node| matches!(node.node.kind, NodeKind::Shape { .. }))
        .collect();
    assert_eq!(flowchart_shapes.len(), 3);
    let center_y = |node: &LayoutNode| node.rect.y + node.rect.height / 2.0;
    for node in &flowchart_shapes {
        assert!((center_y(node) - center_y(flowchart_shapes[0])).abs() < 0.001);
    }

    for label in ["Client", "API Gateway", "Postgres"] {
        let text = format!("<a:t>{label}</a:t>");
        let shape = s1
            .split("<p:sp>")
            .filter_map(|part| part.split_once("</p:sp>"))
            .map(|(shape, _)| shape)
            .find(|shape| shape.contains(&text))
            .unwrap_or_else(|| panic!("missing editable shape for {label}"));
        assert!(shape.contains(r#"<a:pPr algn="ctr""#), "{label}");

        let (_, body) = shape.split_once("<a:bodyPr").unwrap();
        let body = body.split_once('>').unwrap().0;
        assert!(body.contains(r#"anchor="ctr""#), "{label}");
        let inset = |side| body.split_once(side).unwrap().1.split('"').next().unwrap();
        assert_eq!(inset("tIns=\""), inset("bIns=\""), "{label}");
    }
}

fn set_route(node: &mut LayoutNode, route: &presentlib_ir::ConnectorRoute) {
    if matches!(node.node.kind, NodeKind::Connector { .. }) {
        node.connector_route = Some(route.clone());
    }
    for child in &mut node.children {
        set_route(child, route);
    }
}

#[test]
fn emits_routed_connector_as_freeform_line_with_label_at_anchor() {
    let html = r#"
        <deck title="Route">
          <slide padding="24pt">
            <connector x1="50pt" y1="100pt" x2="250pt" y2="200pt" arrow="end" dashed="true" label="yes" />
          </slide>
        </deck>
        "#;
    let mut laid = lay_out(html);
    let route = presentlib_ir::ConnectorRoute {
        points: vec![
            (50.0, 100.0),
            (150.0, 100.0),
            (150.0, 200.0),
            (250.0, 200.0),
        ],
        label_at: Some((150.0, 150.0)),
    };
    set_route(&mut laid.slides[0].root, &route);
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(
        !s1.contains("<p:cxnSp>"),
        "routed edge is a freeform, not a connector"
    );
    assert!(s1.contains("<a:custGeom>"));
    assert_eq!(s1.matches("<a:moveTo>").count(), 1);
    assert_eq!(s1.matches("<a:lnTo>").count(), 3);
    assert!(s1.contains("<a:noFill/>"));
    assert!(s1.contains("<a:prstDash val=\"dash\"/>"));
    assert!(s1.contains("<a:tailEnd type=\"triangle\""));
    assert!(s1.contains("conn-label"));
    // 200pt x 100pt box at (50pt, 100pt)
    assert!(s1.contains("<a:off x=\"635000\" y=\"1270000\"/>"));
    assert!(s1.contains("<a:ext cx=\"2540000\" cy=\"1270000\"/>"));
}

#[test]
fn routed_connector_without_width_keeps_a_valid_path() {
    let html = r#"
        <deck title="Route">
          <slide padding="24pt">
            <connector x1="50pt" y1="100pt" x2="250pt" y2="200pt" />
          </slide>
        </deck>
        "#;
    let mut laid = lay_out(html);
    let route = presentlib_ir::ConnectorRoute {
        points: vec![(80.0, 10.0), (80.0, 90.0)],
        label_at: None,
    };
    set_route(&mut laid.slides[0].root, &route);
    let mut archive = open_zip(render_pptx_bytes(&laid, None).unwrap());
    let s1 = read_entry(&mut archive, "ppt/slides/slide1.xml");
    assert!(s1.contains("<a:ext cx=\"0\" cy=\"1016000\"/>"));
    assert!(s1.contains("<a:path w=\"0\" h=\"1016000\" fill=\"none\">"));
}

#[test]
fn reuses_editable_slides_workbook_and_internal_link_in_destination_order() {
    let temp = tempfile::tempdir().unwrap();
    let source = lay_out(
        r##"<deck>
      <slide name="Original"><p>Source content <a href="#Target">Go</a></p>
        <chart kind="column" height="200pt" categories="Q1,Q2"><series name="Sales" values="3,4" /></chart>
        <notes>Imported notes.</notes>
      </slide>
      <slide name="Target"><p>Linked target</p></slide>
    </deck>"##,
    );
    write_pptx_file(&source, &temp.path().join("source.pptx"), None).unwrap();
    let destination = lay_out(
        r#"<deck>
      <slide pptx="source.pptx" slide-number="2" />
      <slide><p>Generated content</p></slide>
      <slide pptx="source.pptx" slide-number="1" />
    </deck>"#,
    );
    let bytes = render_pptx_bytes(&destination, Some(temp.path())).unwrap();
    let mut archive = open_zip(bytes);
    assert!(read_entry(&mut archive, "ppt/slides/slide1.xml").contains("Linked target"));
    assert!(read_entry(&mut archive, "ppt/slides/slide2.xml").contains("Generated content"));
    assert!(read_entry(&mut archive, "ppt/slides/slide3.xml").contains("Source content"));
    let rels = read_entry(&mut archive, "ppt/slides/_rels/slide3.xml.rels");
    for target in [
        r#"Target="slide1.xml""#,
        r#"Target="../charts/reuse-slide3-chart1.xml""#,
        r#"Target="../notesSlides/reuse-slide3-notesSlide1.xml""#,
    ] {
        assert!(rels.contains(target), "{rels}");
    }
    let types = read_entry(&mut archive, "[Content_Types].xml");
    assert!(types.contains("/ppt/charts/reuse-slide3-chart1.xml"));
    assert!(
        archive
            .by_name("ppt/embeddings/reuse-slide3-chart1.xlsx")
            .is_ok()
    );
    let presentation = read_entry(&mut archive, "ppt/presentation.xml");
    assert!(presentation.contains("rIdReuseMaster1"));
    let presentation_rels = read_entry(&mut archive, "ppt/_rels/presentation.xml.rels");
    assert!(presentation_rels.contains("slideMasters/reuse-slide3-slideMaster1.xml"));
}

#[test]
fn reuse_reports_missing_link_target_and_mismatched_size() {
    let temp = tempfile::tempdir().unwrap();
    let source =
        lay_out(r##"<deck><slide><p><a href="#slide-2">Next</a></p></slide><slide /></deck>"##);
    write_pptx_file(&source, &temp.path().join("source.pptx"), None).unwrap();
    for (destination, message) in [
        (
            r#"<deck><slide pptx="source.pptx" slide-number="1" /></deck>"#,
            "requires importing that slide too",
        ),
        (
            r#"<deck size="4:3"><slide pptx="source.pptx" slide-number="1" /></deck>"#,
            "differs from destination",
        ),
    ] {
        assert!(
            render_pptx_bytes(&lay_out(destination), Some(temp.path()))
                .unwrap_err()
                .to_string()
                .contains(message)
        );
    }
}

#[test]
fn reuse_rejects_svg_payload_hidden_behind_non_svg_extension() {
    let temp = tempfile::tempdir().unwrap();
    let base_bytes =
        render_pptx_bytes(&lay_out("<deck><slide><p>hi</p></slide></deck>"), None).unwrap();
    let src_path = temp.path().join("sneaky.pptx");

    // Rewrite slide1 to reference `../media/icon.xml` typed as `image/svg+xml` containing `<script>`
    let mut reader = zip::ZipArchive::new(Cursor::new(base_bytes)).unwrap();
    let file = File::create(&src_path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..reader.len() {
        let mut entry = reader.by_index(i).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut content = Vec::new();
        entry.read_to_end(&mut content).unwrap();
        if name == "[Content_Types].xml" {
            let s = String::from_utf8(content).unwrap().replace(
                "</Types>",
                r#"<Override PartName="/ppt/media/icon.xml" ContentType="image/svg+xml"/></Types>"#,
            );
            content = s.into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            let s = String::from_utf8(content).unwrap().replace(
                "</Relationships>",
                r#"<Relationship Id="rId99" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/icon.xml"/></Relationships>"#,
            );
            content = s.into_bytes();
        }
        writer.start_file(name, opts).unwrap();
        Write::write_all(&mut writer, &content).unwrap();
    }
    writer.start_file("ppt/media/icon.xml", opts).unwrap();
    Write::write_all(
        &mut writer,
        br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#,
    )
    .unwrap();
    writer.finish().unwrap();

    let dst = lay_out(r#"<deck><slide pptx="sneaky.pptx" slide-number="1" /></deck>"#);
    let err = render_pptx_bytes(&dst, Some(temp.path())).unwrap_err();
    assert!(err.to_string().contains("MIME type") || err.to_string().contains("SVG"));
}

#[derive(Debug, Default)]
struct BorderShapeInfo {
    name: String,
    in_group: bool,
    prst: String,
    custom_geom: bool,
    dashed: bool,
    cx: Option<i64>,
    cy: Option<i64>,
    line_w: Option<i64>,
    line_no_fill: bool,
    line_color: String,
    fill_color: String,
}

fn xml_attr(e: &quick_xml::events::BytesStart<'_>, key: &[u8]) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == key)
        .and_then(|a| {
            a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|s| s.into_owned())
        })
}

fn inspect_grouped_borders(xml: &str) -> (usize, Vec<BorderShapeInfo>, Vec<BorderShapeInfo>) {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    #[derive(Default)]
    struct Active {
        is_cxn: bool,
        in_ln: bool,
        in_solid_fill: bool,
        info: BorderShapeInfo,
    }

    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = Vec::new();
    let mut max_group_depth = 0usize;
    let mut loose_borders = 0usize;
    let mut sp_shapes = Vec::new();
    let mut cxn_shapes = Vec::new();
    let mut active: Option<Active> = None;

    loop {
        let ev = reader.read_event().unwrap();
        let is_start = matches!(ev, Event::Start(_));
        match ev {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let grp_depth = stack.iter().filter(|t| *t == "p:grpSp").count();
                if tag == "p:grpSp" && is_start {
                    max_group_depth = max_group_depth.max(grp_depth + 1);
                } else if (tag == "p:sp" || tag == "p:cxnSp") && grp_depth >= 1 && is_start {
                    active = Some(Active {
                        is_cxn: tag == "p:cxnSp",
                        info: BorderShapeInfo {
                            in_group: true,
                            ..Default::default()
                        },
                        ..Default::default()
                    });
                } else if let Some(a) = active.as_mut() {
                    match tag.as_str() {
                        "p:cNvPr" => a.info.name = xml_attr(&e, b"name").unwrap_or_default(),
                        "a:prstGeom" => a.info.prst = xml_attr(&e, b"prst").unwrap_or_default(),
                        "a:custGeom" => a.info.custom_geom = true,
                        "a:ln" if is_start => {
                            a.in_ln = true;
                            a.info.line_w = xml_attr(&e, b"w").and_then(|v| v.parse().ok());
                        }
                        "a:ln" => a.info.line_w = xml_attr(&e, b"w").and_then(|v| v.parse().ok()),
                        "a:solidFill" if is_start => a.in_solid_fill = true,
                        "a:noFill" if a.in_ln => a.info.line_no_fill = true,
                        "a:prstDash" if a.in_ln => a.info.dashed = true,
                        "a:ext" if stack.last().is_some_and(|p| p == "a:xfrm") => {
                            a.info.cx = xml_attr(&e, b"cx").and_then(|v| v.parse().ok());
                            a.info.cy = xml_attr(&e, b"cy").and_then(|v| v.parse().ok());
                        }
                        "a:srgbClr" if a.in_solid_fill => {
                            let val = xml_attr(&e, b"val").unwrap_or_default();
                            *(if a.in_ln {
                                &mut a.info.line_color
                            } else {
                                &mut a.info.fill_color
                            }) = val;
                        }
                        _ => {}
                    }
                } else if tag == "p:cNvPr"
                    && grp_depth == 0
                    && xml_attr(&e, b"name").as_deref() == Some("border-side")
                {
                    loose_borders += 1;
                }
                if is_start {
                    stack.push(tag);
                }
            }
            Event::End(e) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                stack.pop();
                if let Some(a) = active.as_mut() {
                    a.in_ln &= tag != "a:ln";
                    a.in_solid_fill &= tag != "a:solidFill";
                }
                if (tag == "p:sp" || tag == "p:cxnSp")
                    && let Some(a) = active.take()
                {
                    let dst = if a.is_cxn {
                        &mut cxn_shapes
                    } else {
                        &mut sp_shapes
                    };
                    dst.push(a.info);
                }
            }
            _ => {}
        }
    }
    assert_eq!(
        loose_borders, 0,
        "no border-side elements outside <p:grpSp>"
    );
    (max_group_depth, sp_shapes, cxn_shapes)
}

#[test]
fn side_borders_use_native_outline_and_filled_rounded_accent_strip() {
    let html = r#"
        <deck>
          <style>
            .step {
              width: 400pt;
              height: 100pt;
              background: white;
              border: 1pt solid #DCE5E3;
              border-left: 5pt solid #159A91;
              border-radius: 8pt;
              padding: 12pt 16pt;
            }
          </style>
          <slide>
            <box class="step"><p>Write slides in HTML</p></box>
          </slide>
        </deck>
    "#;
    let s1 = read_entry(&mut render_archive(html), "ppt/slides/slide1.xml");
    let (max_depth, sps, cxns) = inspect_grouped_borders(&s1);
    assert_eq!(max_depth, 1, "card and accent strip share one <p:grpSp>");
    assert_eq!(
        cxns.len(),
        0,
        "solid card borders emit zero line connectors"
    );
    assert_eq!(
        sps.len(),
        2,
        "group holds rounded card + 1 filled accent strip"
    );

    let card = sps.iter().find(|s| s.name != "border-side").unwrap();
    assert!(card.in_group);
    assert_eq!(card.prst, "roundRect");
    assert_eq!(card.line_w, Some(12_700));
    assert_eq!(card.line_color, "DCE5E3");

    let strip = sps.iter().find(|s| s.name == "border-side").unwrap();
    assert!(strip.in_group);
    assert!(strip.custom_geom);
    assert!(strip.line_no_fill);
    assert_eq!(strip.fill_color, "159A91");
    assert_eq!(strip.cx, Some(63_500));
    assert_eq!(strip.cy, Some(1_270_000));

    let dashed_html = r#"
        <deck>
          <style>
            .dashed-bottom { width: 300pt; height: 60pt; border-bottom: 1.5pt dashed #333333; }
          </style>
          <slide>
            <box class="dashed-bottom"><p>Dashed side</p></box>
          </slide>
        </deck>
    "#;
    let dashed_s1 = read_entry(&mut render_archive(dashed_html), "ppt/slides/slide1.xml");
    let (dashed_depth, _, dashed_cxns) = inspect_grouped_borders(&dashed_s1);
    assert_eq!(dashed_depth, 1);
    assert_eq!(dashed_cxns.len(), 1);
    assert!(dashed_cxns[0].in_group && dashed_cxns[0].prst == "line" && dashed_cxns[0].dashed);

    let grouped_html = r#"
        <deck>
          <style>
            .step {
              width: 400pt;
              height: 100pt;
              background: white;
              border: 1pt solid #DCE5E3;
              border-left: 5pt solid #159A91;
              border-radius: 8pt;
            }
          </style>
          <slide>
            <box grouped class="step"><p>Grouped card</p></box>
          </slide>
        </deck>
    "#;
    let grouped_s1 = read_entry(&mut render_archive(grouped_html), "ppt/slides/slide1.xml");
    let (grouped_depth, grouped_sps, grouped_cxns) = inspect_grouped_borders(&grouped_s1);
    assert_eq!(
        grouped_depth, 1,
        "already-grouped box must not nest <p:grpSp>"
    );
    assert_eq!(grouped_sps.len(), 2);
    assert_eq!(grouped_cxns.len(), 0);
}
