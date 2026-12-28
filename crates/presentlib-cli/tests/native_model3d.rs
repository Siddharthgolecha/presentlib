use std::io::Read;
use std::path::Path;
use std::process::{Command, Output};

use presentlib_ir::model3d::{CONTENT_TYPE, NAMESPACE, RELATIONSHIP};
use serde_json::Value;

fn command(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .output()
        .unwrap()
}

fn run(args: &[&str]) -> String {
    let output = command(args);
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    String::from_utf8(output.stdout).unwrap()
}

fn file(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn part(zip: &mut zip::ZipArchive<std::fs::File>, path: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    zip.by_name(path).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

#[test]
fn editable_model_embeds_binary_and_poster_and_roundtrips_view() {
    let temp = tempfile::tempdir().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model3d/deck.html");
    let output = temp.path().join("out.pptx");
    let preview = temp.path().join("svg");
    run(&[
        "build",
        file(&source),
        "-o",
        file(&output),
        "--svg",
        file(&preview),
    ]);
    let svg = std::fs::read_to_string(preview.join("slide-1.svg")).unwrap();
    assert!(svg.contains("data:image/png;base64,"));
    assert!(svg.contains("Blue cube shown from above and to the side"));

    let mut archive = zip::ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
    let slide = String::from_utf8(part(&mut archive, "ppt/slides/slide1.xml")).unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    let model = doc
        .descendants()
        .find(|node| node.has_tag_name((NAMESPACE, "model3d")))
        .unwrap();
    let rotation = model
        .descendants()
        .find(|node| node.has_tag_name((NAMESPACE, "rot")))
        .unwrap();
    assert_eq!(rotation.attribute("ax"), Some("-1500000"));
    assert_eq!(rotation.attribute("ay"), Some("2100000"));
    assert!(doc.descendants().any(|node| node.has_tag_name("Fallback")
        && node.descendants().any(|node| node.has_tag_name("pic"))));

    let rel_xml =
        String::from_utf8(part(&mut archive, "ppt/slides/_rels/slide1.xml.rels")).unwrap();
    let rels = roxmltree::Document::parse(&rel_xml).unwrap();
    let target = rels
        .descendants()
        .find(|node| node.attribute("Type") == Some(RELATIONSHIP))
        .and_then(|node| node.attribute("Target").unwrap().strip_prefix("../"))
        .unwrap();
    let bytes = part(&mut archive, &format!("ppt/{target}"));
    assert_eq!(bytes, include_bytes!("../../../examples/model3d/cube.glb"));
    let types = String::from_utf8(part(&mut archive, "[Content_Types].xml")).unwrap();
    assert!(types.contains(CONTENT_TYPE));

    let report = run(&[
        "verify",
        file(&source),
        "--native",
        "--json",
        "--fail-on-loss",
    ]);
    let report: Value = serde_json::from_str(&report).unwrap();
    let emitted = report["emitted"].as_object().unwrap();
    let rebuilt = report["rebuilt"].as_object().unwrap();
    let signature = emitted
        .keys()
        .find(|key| key.starts_with("model3d 1 asset=864B:"))
        .unwrap();
    assert!(signature.contains("pitch=-1500000 yaw=2100000 roll=0"));
    assert_eq!(emitted[signature], rebuilt[signature]);
    let inspect = run(&["inspect", file(&source), "--native"]);
    let inspect: Value = serde_json::from_str(&inspect).unwrap();
    assert_eq!(inspect["models3d"][0]["id"], "cube");
    assert_eq!(inspect["models3d"][0]["bytes"], bytes.len());
}

#[test]
fn invalid_or_external_model_fails_before_export() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("broken.html");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model3d/cube.png"),
        temp.path().join("cube.png"),
    )
    .unwrap();
    std::fs::write(temp.path().join("bad.glb"), b"not binary glTF").unwrap();
    let out = temp.path().join("broken.pptx");
    for src in ["bad.glb", "https://example.invalid/a.glb"] {
        std::fs::write(
            &source,
            format!(r#"<deck><slide><model3d src="{src}" poster="cube.png"/></slide></deck>"#),
        )
        .unwrap();
        let result = command(&["build", file(&source), "-o", file(&out)]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("<model3d> source"));
        assert!(!out.exists());
    }
}
