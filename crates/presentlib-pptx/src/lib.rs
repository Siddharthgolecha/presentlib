//! Direct OOXML `.pptx` emitter from a resolved `LayoutDeck`.

mod animations;
mod ooxml;
mod package;
mod slide;
#[cfg(test)]
mod snapshot_tests;

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use presentlib_layout::LayoutDeck;
use thiserror::Error;

use crate::package::{PackageContents, write_package};
use crate::slide::{RenderedPart, RenderedSlide, SlideRenderInputs, render_layout, render_slide};
use presentlib_pptx_core::parts::{PackageParts, build_slide_targets};

const DEFAULT_TITLE: &str = "presentlib Deck";
/// `slideLayout1` is the built-in blank layout, so custom layouts start at 2.
const FIRST_CUSTOM_LAYOUT_NUM: usize = 2;
/// Layout number used by slides that name no (or an unknown) custom layout.
const BLANK_LAYOUT_NUM: usize = 1;

#[derive(Debug, Error)]
pub enum PptxError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("HTML layout '{0}' cannot be used with a corporate template")]
    IncompatibleLayout(String),
}

/// Write a `LayoutDeck` to a `.pptx` file on disk.
pub fn write_pptx_file(
    deck: &LayoutDeck,
    out_path: &Path,
    base_dir: Option<&Path>,
) -> Result<(), PptxError> {
    let bytes = render_pptx_bytes(deck, base_dir)?;
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = File::create(out_path)?;
    f.write_all(&bytes)?;
    Ok(())
}

/// Render a `LayoutDeck` into in-memory `.pptx` ZIP bytes.
pub fn render_pptx_bytes(deck: &LayoutDeck, base_dir: Option<&Path>) -> Result<Vec<u8>, PptxError> {
    if deck.template_pkg.is_some()
        && let Some(name) = deck
            .slides
            .iter()
            .filter_map(|slide| slide.layout.as_deref())
            .find(|name| deck.layouts.iter().any(|layout| layout.name == *name))
    {
        return Err(PptxError::IncompatibleLayout(name.to_string()));
    }

    let media_offset = deck
        .template_pkg
        .as_deref()
        .map_or(0, |t| t.max_media_index);
    let mut parts = PackageParts::with_media_offset(media_offset);
    let slide_count = deck.slides.len();
    let slide_targets = build_slide_targets(&deck.slides);

    let mut layout_num_by_name: HashMap<&str, usize> = HashMap::new();
    let mut layouts: Vec<RenderedPart> = Vec::with_capacity(deck.layouts.len());
    if deck.template_pkg.is_none() {
        for (idx, template) in deck.layouts.iter().enumerate() {
            layout_num_by_name.insert(&template.name, FIRST_CUSTOM_LAYOUT_NUM + idx);
            layouts.push(render_layout(
                &template.name,
                &template.root,
                slide_count,
                &deck.theme,
                base_dir,
                &mut parts,
                &slide_targets,
            ));
        }
    }

    let slides: Vec<RenderedSlide> = deck
        .slides
        .iter()
        .map(|slide| {
            let layout_target = if let Some(tpl) = deck.template_pkg.as_deref() {
                match tpl.resolve_slide_layout(slide.layout.as_deref()) {
                    Some(l) => format!(
                        "../{}",
                        l.zip_path.strip_prefix("ppt/").unwrap_or(&l.zip_path)
                    ),
                    None => format!("../slideLayouts/slideLayout{BLANK_LAYOUT_NUM}.xml"),
                }
            } else {
                let layout_num = slide
                    .layout
                    .as_deref()
                    .and_then(|name| layout_num_by_name.get(name).copied())
                    .unwrap_or(BLANK_LAYOUT_NUM);
                format!("../slideLayouts/slideLayout{layout_num}.xml")
            };
            render_slide(
                SlideRenderInputs {
                    slide,
                    slide_count,
                    layout_rel_target: &layout_target,
                    theme: &deck.theme,
                    base_dir,
                    slide_targets: &slide_targets,
                },
                &mut parts,
            )
        })
        .collect();

    write_package(&PackageContents {
        title: deck.title.as_deref().unwrap_or(DEFAULT_TITLE),
        metadata: &deck.metadata,
        sections: &deck.sections,
        loaded_fonts: &deck.loaded_fonts,
        template: deck.template_pkg.as_deref(),
        theme: &deck.theme,
        width_pt: deck.width_pt,
        height_pt: deck.height_pt,
        layouts: &layouts,
        slides: &slides,
        parts: &parts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;
    use std::io::{Cursor, Read};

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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();

        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("[Content_Types].xml").is_ok());
        assert!(archive.by_name("ppt/presentation.xml").is_ok());
        let mut slide1 = archive.by_name("ppt/slides/slide1.xml").unwrap();
        let mut xml = String::new();
        slide1.read_to_string(&mut xml).unwrap();
        assert!(xml.contains("Hello "));
        assert!(xml.contains("presentlib"));
        assert!(xml.contains("Native OOXML from Rust."));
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            laid.diagnostics
        );
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        // All 3 SmartArt diagrams should emit all 5 native OOXML parts
        for n in 1..=3 {
            for part in ["data", "layout", "colors", "quickStyle", "drawing"] {
                let path = format!("ppt/diagrams/{part}{n}.xml");
                assert!(archive.by_name(&path).is_ok(), "missing {path}");
            }
        }

        let mut ct = String::new();
        archive
            .by_name("[Content_Types].xml")
            .unwrap()
            .read_to_string(&mut ct)
            .unwrap();
        assert!(ct.contains("/ppt/diagrams/data3.xml"));
        assert!(ct.contains("diagramDrawing+xml"));

        let mut data1 = String::new();
        archive
            .by_name("ppt/diagrams/data1.xml")
            .unwrap()
            .read_to_string(&mut data1)
            .unwrap();
        assert!(data1.contains("chevron1"));
        assert!(data1.contains("6929C4"));
        assert!(data1.contains("dsp:dataModelExt"));

        let mut rels = String::new();
        archive
            .by_name("ppt/slides/_rels/slide1.xml.rels")
            .unwrap()
            .read_to_string(&mut rels)
            .unwrap();
        assert!(rels.contains("relationships/diagramData"));
        assert!(rels.contains("relationships/diagramDrawing"));

        let mut draw1 = String::new();
        archive
            .by_name("ppt/diagrams/drawing1.xml")
            .unwrap()
            .read_to_string(&mut draw1)
            .unwrap();
        assert!(draw1.contains("<a:gd name=\"adj\""));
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<m:oMath>"));
        assert!(s1.contains("baseline=\"30000\""));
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics.is_empty(),
            "diagnostics: {:?}",
            laid.diagnostics
        );
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(archive.by_name("ppt/slideLayouts/slideLayout2.xml").is_ok());

        let mut s1_rels = String::new();
        archive
            .by_name("ppt/slides/_rels/slide1.xml.rels")
            .unwrap()
            .read_to_string(&mut s1_rels)
            .unwrap();
        assert!(s1_rels.contains("slideLayout2.xml"));

        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<p:transition"));

        let mut s2 = String::new();
        archive
            .by_name("ppt/slides/slide2.xml")
            .unwrap()
            .read_to_string(&mut s2)
            .unwrap();
        assert!(!s2.contains("<p:transition"));
        assert!(s2.contains("gridSpan=\"2\""));
        assert!(s2.contains("rowSpan=\"2\""));
        assert!(s2.contains("hMerge=\"1\""));
        assert!(s2.contains("vMerge=\"1\""));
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("ppaction://hlinksldjump"));
        assert!(s1.contains("strike=\"sngStrike\""));
        assert!(s1.contains("<a:highlight>"));
        assert!(s1.contains("Menlo"));

        let mut s1_rels = String::new();
        archive
            .by_name("ppt/slides/_rels/slide1.xml.rels")
            .unwrap()
            .read_to_string(&mut s1_rels)
            .unwrap();
        assert!(s1_rels.contains("Target=\"slide2.xml\""));
        assert!(!s1_rels.contains("TargetMode=\"External\""));

        let mut s2 = String::new();
        archive
            .by_name("ppt/slides/slide2.xml")
            .unwrap()
            .read_to_string(&mut s2)
            .unwrap();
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        // Back (z-index: 1) must appear before Front (z-index: 10)
        assert!(s1.find("Back").unwrap() < s1.find("Front").unwrap());
        assert!(s1.contains("border-side"));
        assert!(s1.contains("<a:prstDash val=\"dash\"/>"));
        assert!(s1.contains("SECTION TITLE"));
        assert!(s1.contains("spc=\"120\""));
        assert!(s1.contains("u=\"sng\""));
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<mc:AlternateContent"));
        assert!(s1.contains("<p159:morph option=\"byObject\"/>"));
        assert!(s1.contains("slide(fromRight)"));
        assert!(s1.contains("nodeType=\"withEffect\""));
        assert!(s1.contains("delay=\"200\""));
        assert!(s1.contains("nodeType=\"afterEffect\""));
        assert!(s1.contains("<p:animScale>"));
        assert!(s1.contains("presetClass=\"exit\""));

        let mut s2 = String::new();
        archive
            .by_name("ppt/slides/slide2.xml")
            .unwrap()
            .read_to_string(&mut s2)
            .unwrap();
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
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        let mut core = String::new();
        archive
            .by_name("docProps/core.xml")
            .unwrap()
            .read_to_string(&mut core)
            .unwrap();
        assert!(core.contains("<dc:creator>Alice</dc:creator>"));
        assert!(core.contains("<dc:subject>Q4 Plan</dc:subject>"));
        assert!(core.contains("<dc:description>Quarterly review</dc:description>"));
        assert!(core.contains("<cp:keywords>q4,finance</cp:keywords>"));

        let mut app = String::new();
        archive
            .by_name("docProps/app.xml")
            .unwrap()
            .read_to_string(&mut app)
            .unwrap();
        assert!(app.contains("<Company>Acme Corp</Company>"));

        let mut pres = String::new();
        archive
            .by_name("ppt/presentation.xml")
            .unwrap()
            .read_to_string(&mut pres)
            .unwrap();
        assert!(pres.contains("<p14:sectionLst"));
        assert!(pres.contains("name=\"Overview\""));
        assert!(pres.contains("name=\"Details\""));

        let mut notes1 = String::new();
        archive
            .by_name("ppt/notesSlides/notesSlide1.xml")
            .unwrap()
            .read_to_string(&mut notes1)
            .unwrap();
        assert!(notes1.contains("emphasize"));
        assert!(notes1.contains("b=\"1\""));
        assert!(notes1.contains("<a:buChar char=\"•\"/>"));
        assert!(notes1.contains("<a:hlinkClick"));

        let mut ct = String::new();
        archive
            .by_name("[Content_Types].xml")
            .unwrap()
            .read_to_string(&mut ct)
            .unwrap();
        assert!(ct.contains("/ppt/notesSlides/notesSlide1.xml"));
    }

    #[test]
    fn embeds_custom_fonts_and_respects_font_embed_none() {
        let html = r#"
        <deck title="Font Embed">
          <slide padding="24pt"><h1>Custom</h1></slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let mut laid = layout_deck(&styled);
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

        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        let mut pres = String::new();
        archive
            .by_name("ppt/presentation.xml")
            .unwrap()
            .read_to_string(&mut pres)
            .unwrap();
        assert!(pres.contains("<p:embeddedFontLst>"));
        assert!(pres.contains("typeface=\"Brand Sans\""));
        assert!(!pres.contains("Preview Only"));

        assert!(archive.by_name("ppt/fonts/font1.fntdata").is_ok());
        assert!(archive.by_name("ppt/fonts/font2.fntdata").is_err());

        let mut ct = String::new();
        archive
            .by_name("[Content_Types].xml")
            .unwrap()
            .read_to_string(&mut ct)
            .unwrap();
        assert!(ct.contains("Extension=\"fntdata\""));
        assert!(ct.contains("application/x-fontdata"));
    }

    const TEMPLATE_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
              <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
              <Default Extension="xml" ContentType="application/xml"/>
              <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
              <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
              <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
              <Override PartName="/ppt/slideLayouts/slideLayout2.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
              <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
            </Types>"#;

    const TEMPLATE_PRESENTATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
              <p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>
              <p:sldSz cx="12192000" cy="6858000"/>
            </p:presentation>"#;

    const TEMPLATE_PRESENTATION_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
            </Relationships>"#;

    const TEMPLATE_THEME: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Corp">
              <a:themeElements>
                <a:clrScheme name="Corp">
                  <a:dk1><a:srgbClr val="111111"/></a:dk1>
                  <a:lt1><a:srgbClr val="FAFAFA"/></a:lt1>
                  <a:dk2><a:srgbClr val="444444"/></a:dk2>
                  <a:lt2><a:srgbClr val="EEEEEE"/></a:lt2>
                  <a:accent1><a:srgbClr val="123456"/></a:accent1>
                  <a:accent2><a:srgbClr val="654321"/></a:accent2>
                  <a:accent3><a:srgbClr val="008888"/></a:accent3>
                  <a:accent4><a:srgbClr val="001144"/></a:accent4>
                  <a:accent5><a:srgbClr val="CC0000"/></a:accent5>
                  <a:accent6><a:srgbClr val="FF8800"/></a:accent6>
                  <a:hlink><a:srgbClr val="123456"/></a:hlink>
                  <a:folHlink><a:srgbClr val="654321"/></a:folHlink>
                </a:clrScheme>
                <a:fontScheme name="Corp">
                  <a:majorFont><a:latin typeface="Georgia"/></a:majorFont>
                  <a:minorFont><a:latin typeface="Verdana"/></a:minorFont>
                </a:fontScheme>
                <a:fmtScheme name="Corp"/>
              </a:themeElements>
            </a:theme>"#;

    const TEMPLATE_SLIDE_MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
              <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/><p:sldLayoutId id="2147483650" r:id="rId3"/></p:sldLayoutIdLst>
            </p:sldMaster>"#;

    const TEMPLATE_SLIDE_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
              <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
              <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout2.xml"/>
            </Relationships>"#;

    const TEMPLATE_SLIDE_LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld name="Title Slide">
                <p:spTree>
                  <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
                  <p:grpSpPr/>
                  <p:sp>
                    <p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
                    <p:spPr><a:xfrm><a:off x="914400" y="457200"/><a:ext cx="7315200" cy="914400"/></a:xfrm></p:spPr>
                  </p:sp>
                </p:spTree>
              </p:cSld>
            </p:sldLayout>"#;

    const TEMPLATE_SLIDE_LAYOUT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
            </Relationships>"#;

    /// A minimal template .pptx with custom accent1 (#123456) and a "Title Slide" layout
    /// containing a title placeholder at (72pt, 36pt, 576pt x 72pt).
    fn corporate_template_bytes() -> Vec<u8> {
        use std::io::Write;
        let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default();
        let content_layout = TEMPLATE_SLIDE_LAYOUT
            .replace("Title Slide", "Title and Content")
            .replace(
                r#"<p:ph type="title"/>"#,
                r#"<p:ph type="title" idx="42"/>"#,
            );
        let parts = [
            ("[Content_Types].xml", TEMPLATE_CONTENT_TYPES),
            ("ppt/presentation.xml", TEMPLATE_PRESENTATION),
            (
                "ppt/_rels/presentation.xml.rels",
                TEMPLATE_PRESENTATION_RELS,
            ),
            ("ppt/theme/theme1.xml", TEMPLATE_THEME),
            ("ppt/slideMasters/slideMaster1.xml", TEMPLATE_SLIDE_MASTER),
            (
                "ppt/slideMasters/_rels/slideMaster1.xml.rels",
                TEMPLATE_SLIDE_MASTER_RELS,
            ),
            ("ppt/slideLayouts/slideLayout1.xml", TEMPLATE_SLIDE_LAYOUT),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
                TEMPLATE_SLIDE_LAYOUT_RELS,
            ),
            ("ppt/slideLayouts/slideLayout2.xml", &content_layout),
            (
                "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
                TEMPLATE_SLIDE_LAYOUT_RELS,
            ),
        ];
        for (path, body) in parts {
            zw.start_file(path, opts).unwrap();
            zw.write_all(body.as_bytes()).unwrap();
        }
        zw.finish().unwrap().into_inner()
    }

    #[test]
    fn template_override_is_loaded_before_the_deck_attribute() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("presentlib-template-{}-{id}", std::process::id()));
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

    #[test]
    fn corporate_defaults_use_the_layout_that_supplies_the_placeholders() {
        let bytes = corporate_template_bytes();
        let template = presentlib_ir::TemplatePackage::from_bytes(&bytes).unwrap();

        let mut deck = parse_deck_str(
            r#"<deck><slide><h1 placeholder="title">Title</h1></slide></deck>"#,
            None,
        )
        .unwrap();
        deck.template_pkg = Some(std::sync::Arc::new(template));
        let laid = layout_deck(&style_deck(&deck));
        let out = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(out)).unwrap();
        let mut slide = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut slide)
            .unwrap();
        assert!(slide.contains(r#"<p:ph type="title" idx="42"/>"#));
        let mut rels = String::new();
        archive
            .by_name("ppt/slides/_rels/slide1.xml.rels")
            .unwrap()
            .read_to_string(&mut rels)
            .unwrap();
        assert!(rels.contains(r#"Target="../slideLayouts/slideLayout2.xml""#));
    }

    #[test]
    fn corporate_export_reports_incompatible_html_layouts() {
        let bytes = corporate_template_bytes();
        let template = presentlib_ir::TemplatePackage::from_bytes(&bytes).unwrap();
        let mut deck = parse_deck_str(
            r#"<deck><layout name="Local"><p>Branding</p><slot/></layout>
                <slide layout="Local"><p>Content</p></slide></deck>"#,
            None,
        )
        .unwrap();
        deck.template_pkg = Some(std::sync::Arc::new(template));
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
        let tpl_bytes = corporate_template_bytes();
        let tpl_pkg =
            std::sync::Arc::new(presentlib_ir::TemplatePackage::from_bytes(&tpl_bytes).unwrap());

        let html = r#"
        <deck title="Corp Deck">
          <slide layout="Title Slide" padding="24pt">
            <h1 placeholder="title">Q4 Results</h1>
            <p>Freeform note</p>
          </slide>
        </deck>
        "#;
        let mut deck = parse_deck_str(html, None).unwrap();
        deck.template_pkg = Some(tpl_pkg);
        let styled = style_deck(&deck);
        assert_eq!(styled.theme.heading_font, "Georgia");
        assert_eq!(
            styled.theme.resolve_color("primary"),
            Some(presentlib_ir::Color::rgb(0x12, 0x34, 0x56))
        );
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics.is_empty(),
            "diagnostics: {:?}",
            laid.diagnostics
        );

        let out_bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(out_bytes)).unwrap();
        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<p:ph type=\"title\"/>"));
        assert!(s1.contains("x=\"914400\" y=\"457200\""));
        assert!(s1.contains("cx=\"7315200\" cy=\"914400\""));

        let mut theme_xml = String::new();
        archive
            .by_name("ppt/theme/theme1.xml")
            .unwrap()
            .read_to_string(&mut theme_xml)
            .unwrap();
        assert!(theme_xml.contains("123456"));
    }

    #[test]
    fn emits_svg_icons_rounded_images_gradients_bg_image_and_media() {
        let dir = std::env::temp_dir().join(format!("presentlib-v021-vis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tiny_png = [
            0x89u8, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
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
        let bytes = render_pptx_bytes(&laid, Some(&dir)).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();

        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<a:path path=\"circle\">"));
        assert!(s1.contains("<a:gs pos=\"50000\">"));
        assert!(s1.contains("prst=\"roundRect\""));
        assert!(s1.contains("prst=\"ellipse\""));
        assert!(s1.contains("<asvg:svgBlip"));
        assert!(s1.contains("<a:videoFile"));
        assert!(s1.contains("<p14:media"));
        assert!(s1.contains("<p:video>"));

        let mut ct = String::new();
        archive
            .by_name("[Content_Types].xml")
            .unwrap()
            .read_to_string(&mut ct)
            .unwrap();
        assert!(ct.contains("image/svg+xml"));
        assert!(ct.contains("video/mp4"));

        let _ = std::fs::remove_dir_all(&dir);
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
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics.is_empty(),
            "diagnostics: {:?}",
            laid.diagnostics
        );
        let bytes = render_pptx_bytes(&laid, None).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut s1 = String::new();
        archive
            .by_name("ppt/slides/slide1.xml")
            .unwrap()
            .read_to_string(&mut s1)
            .unwrap();
        assert!(s1.contains("<p:sp>"));
        assert!(s1.contains("<p:cxnSp>"));
        assert!(s1.contains("API Gateway"));
        assert!(s1.contains("HTTPS"));
        assert!(s1.contains("Token"));
    }
}
