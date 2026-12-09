//! Direct OOXML `.pptx` emitter from a resolved `LayoutDeck`.

mod animations;
mod charts;
mod composites;
mod drawingml;
mod embedded;
mod emitter;
mod ooxml;
mod package;
mod parts;
mod shapes;
mod slide;
mod smartart;
mod text;

use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

use presentlib_layout::LayoutDeck;
use thiserror::Error;

use crate::package::{PackageContents, write_package};
use crate::parts::PackageParts;
use crate::slide::{RenderedPart, render_layout, render_slide};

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
    let mut parts = PackageParts::default();
    let slide_count = deck.slides.len();

    let mut layout_num_by_name: HashMap<&str, usize> = HashMap::new();
    let mut layouts: Vec<RenderedPart> = Vec::with_capacity(deck.layouts.len());
    for (idx, template) in deck.layouts.iter().enumerate() {
        layout_num_by_name.insert(&template.name, FIRST_CUSTOM_LAYOUT_NUM + idx);
        layouts.push(render_layout(
            &template.name,
            &template.root,
            slide_count,
            &deck.theme,
            base_dir,
            &mut parts,
        ));
    }

    let slides: Vec<RenderedPart> = deck
        .slides
        .iter()
        .map(|slide| {
            let layout_num = slide
                .layout
                .as_deref()
                .and_then(|name| layout_num_by_name.get(name).copied())
                .unwrap_or(BLANK_LAYOUT_NUM);
            render_slide(
                slide,
                slide_count,
                layout_num,
                &deck.theme,
                base_dir,
                &mut parts,
            )
        })
        .collect();

    write_package(&PackageContents {
        title: deck.title.as_deref().unwrap_or(DEFAULT_TITLE),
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
}
