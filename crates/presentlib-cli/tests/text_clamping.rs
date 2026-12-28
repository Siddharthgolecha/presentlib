use std::io::{Cursor, Read};

use presentlib_ir::NodeKind;
use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};
use zip::ZipArchive;

const DECK: &str = r#"
<deck>
  <style>
    #single { position: absolute; left: 20pt; top: 20pt; width: 90pt; height: 24pt;
              font-size: 14pt; white-space: nowrap; text-overflow: ellipsis }
    #multiple { position: absolute; left: 20pt; top: 60pt; width: 100pt; height: 44pt;
                font-size: 14pt; line-height: 18pt; line-clamp: 2 }
  </style>
  <slide>
    <p id="single"><strong>Bold editable prefix followed by text beyond the one line SINGLE_TAIL_SENTINEL</strong></p>
    <p id="multiple">First line has several words and continues. Second line also has several words and continues. Third line includes MULTI_TAIL_SENTINEL.</p>
  </slide>
</deck>
"#;

fn pptx_slide_xml(bytes: &[u8]) -> String {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("valid PPTX zip");
    let mut slide = String::new();
    archive
        .by_name("ppt/slides/slide1.xml")
        .expect("slide XML exists")
        .read_to_string(&mut slide)
        .expect("slide XML is UTF-8");
    slide
}

fn svg_text(svg: &str) -> String {
    let tree = roxmltree::Document::parse(svg).expect("valid SVG");
    tree.descendants()
        .filter(|node| node.has_tag_name("text"))
        .flat_map(|node| node.descendants().filter(|child| child.is_text()))
        .filter_map(|node| node.text())
        .collect()
}

fn pptx_text(xml: &str) -> String {
    let tree = roxmltree::Document::parse(xml).expect("valid slide XML");
    tree.descendants()
        .filter(|node| {
            node.has_tag_name(("http://schemas.openxmlformats.org/drawingml/2006/main", "t"))
        })
        .filter_map(|node| node.text())
        .collect()
}

#[test]
fn truncation_is_editable_diagnosed_and_matches_between_svg_and_pptx() {
    let parsed = parse_deck_str(DECK, None).expect("deck parses");
    let layout = layout_deck(&style_deck(&parsed));
    let text_nodes: Vec<_> = layout.slides[0]
        .root
        .children
        .iter()
        .filter(|node| matches!(node.node.kind, NodeKind::Text { .. }))
        .collect();
    assert_eq!(text_nodes.len(), 2);
    assert!(text_nodes.iter().all(|node| node.visible_text.is_some()));
    assert_eq!(text_nodes[0].text_usage.as_ref().unwrap().lines, 1);
    assert!(text_nodes[1].text_usage.as_ref().unwrap().lines <= 2);
    let original = match &text_nodes[0].node.kind {
        NodeKind::Text { paragraphs, .. } => paragraphs
            .iter()
            .flatten()
            .map(|span| span.text.as_str())
            .collect::<String>(),
        _ => unreachable!(),
    };
    assert!(original.contains("SINGLE_TAIL_SENTINEL"));
    assert!(
        layout
            .diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.message.contains("truncated with an ellipsis") })
    );
    assert!(
        layout
            .diagnostics
            .iter()
            .all(|diagnostic| !diagnostic.message.contains("text overflows box"))
    );

    let svg = render_deck_svgs(&layout, SvgOptions::default()).remove(0);
    let pptx = render_pptx_bytes(&layout, None).expect("PPTX renders");
    let xml = pptx_slide_xml(&pptx);
    let svg_text = svg_text(&svg);
    let pptx_text = pptx_text(&xml);
    let compact = |text: &str| {
        text.chars()
            .filter(|character| !character.is_whitespace())
            .collect::<String>()
    };
    assert_eq!(compact(&svg_text), compact(&pptx_text));
    assert!(svg_text.contains('…'));
    assert!(!svg_text.contains("SINGLE_TAIL_SENTINEL"));
    assert!(!svg_text.contains("MULTI_TAIL_SENTINEL"));

    let tree = roxmltree::Document::parse(&xml).expect("valid slide XML");
    let runs: Vec<_> = tree
        .descendants()
        .filter(|node| {
            node.has_tag_name(("http://schemas.openxmlformats.org/drawingml/2006/main", "r"))
        })
        .map(|run| {
            let text = run
                .children()
                .find(|child| {
                    child.has_tag_name((
                        "http://schemas.openxmlformats.org/drawingml/2006/main",
                        "t",
                    ))
                })
                .and_then(|child| child.text())
                .unwrap_or_default();
            let bold = run
                .children()
                .find(|child| {
                    child.has_tag_name((
                        "http://schemas.openxmlformats.org/drawingml/2006/main",
                        "rPr",
                    ))
                })
                .and_then(|props| props.attribute("b"));
            (text.to_owned(), bold.map(str::to_owned))
        })
        .collect();
    assert!(
        runs.iter()
            .any(|(text, bold)| text.contains("Bold") && bold.is_some()),
        "visible PowerPoint runs: {runs:?}"
    );
}
