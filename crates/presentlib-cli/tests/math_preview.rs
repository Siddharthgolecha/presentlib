//! Exercise native inline math and previews through the same CLI entry point as a deck build.
#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::io::{Cursor, Read};
use std::process::Command;

#[test]
fn inline_math_inherits_alignment_and_keeps_operators_structured_in_previews() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    let pptx = dir.path().join("deck.pptx");
    let previews = dir.path().join("svg");
    let images = dir.path().join("png");
    std::fs::write(
        &source,
        r#"<deck><slide>
<p id="sum" x="45pt" y="24pt" width="390pt" height="96pt" style="font-size:24pt; text-align:left"><m>\mathrm{perft}(s,d)=\sum_{a\in L(s)}\mathrm{perft}(s\cdot a,\,d-1)</m></p>
<p id="max" x="45pt" y="138pt" width="390pt" height="96pt" style="font-size:24pt; text-align:center"><m>V(s)=\max_{a\in A(s)}\ \min_{b\in B(s,a)} V\big(T(s,a,b)\big)</m></p>
<p id="vee" x="45pt" y="252pt" width="390pt" height="96pt" style="font-size:24pt; text-align:right"><m>W(s)=\bigvee_{a\in A(s)}\ \bigwedge_{b\in B(s,a)} W\big(T(s,a,b)\big)</m></p>
<p id="walk" x="45pt" y="372pt" width="390pt" height="50pt" style="text-align:left"><m>H = -A(G)</m></p>
</slide></deck>"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg("--strict")
        .arg(&source)
        .arg("-o")
        .arg(&pptx)
        .arg("--svg")
        .arg(&previews)
        .arg("--png")
        .arg(&images)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        std::fs::read(images.join("slide-1.png"))
            .unwrap()
            .starts_with(b"\x89PNG")
    );

    let mut package = zip::ZipArchive::new(Cursor::new(std::fs::read(&pptx).unwrap())).unwrap();
    let mut xml = String::new();
    package
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let slide = roxmltree::Document::parse(&xml).unwrap();
    for (name, expected) in [
        ("sum", "left"),
        ("max", "center"),
        ("vee", "right"),
        ("walk", "left"),
    ] {
        let paragraph = slide
            .descendants()
            .find(|node| node.has_tag_name("cNvPr") && node.attribute("name") == Some(name))
            .unwrap()
            .parent_element()
            .unwrap()
            .parent_element()
            .unwrap()
            .descendants()
            .find(|node| node.has_tag_name("oMathPara"))
            .unwrap();
        let justification = paragraph
            .children()
            .find(|node| node.has_tag_name("oMathParaPr"))
            .unwrap()
            .children()
            .find(|node| node.has_tag_name("jc"))
            .unwrap();
        assert_eq!(
            justification.attribute((
                "http://schemas.openxmlformats.org/officeDocument/2006/math",
                "val"
            )),
            Some(expected)
        );
    }

    let svg = std::fs::read_to_string(previews.join("slide-1.svg")).unwrap();
    for flattened in ["∑_", "max_", "⋁_"] {
        assert!(
            !svg.replace('\u{2060}', "").contains(flattened),
            "{flattened}"
        );
    }
    let preview = roxmltree::Document::parse(&svg).unwrap();
    let math: String = preview
        .descendants()
        .filter(|node| {
            node.has_tag_name("text")
                && node
                    .attribute("font-family")
                    .is_some_and(|family| family.contains("Cambria Math"))
        })
        .map(|node| {
            format!(
                "{} @ ({}, {})\n",
                node.text().unwrap_or_default(),
                node.attribute("x").unwrap(),
                node.attribute("y").unwrap()
            )
        })
        .collect();
    for operator in ["∑", "max", "⋁"] {
        assert!(
            math.lines()
                .any(|line| line.starts_with(&format!("{operator} @ "))),
            "{math}"
        );
    }
    snapshot::assert_snapshot("inline_math_operator_preview", &math);
}
