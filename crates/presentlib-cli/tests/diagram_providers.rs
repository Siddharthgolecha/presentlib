#![cfg(unix)]

use std::fs;
use std::io::Cursor;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use base64::Engine;
use serde_json::{Value, json};

fn provider(response: &str) -> Value {
    json!({
        "command": "/bin/sh",
        "args": ["-c", "cat >/dev/null; printf '%s' \"$1\"", "provider", response]
    })
}

fn build(dir: &Path, html: &str, providers: Value) -> std::process::Output {
    fs::write(dir.join("deck.html"), html).unwrap();
    fs::write(
        dir.join("providers.json"),
        json!({"providers": providers}).to_string(),
    )
    .unwrap();
    Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .current_dir(dir)
        .args([
            "build",
            "deck.html",
            "--diagram-config",
            "providers.json",
            "--svg",
            "svg",
        ])
        .output()
        .unwrap()
}

fn part(dir: &Path, name: &str) -> String {
    let mut archive = zip::ZipArchive::new(fs::File::open(dir.join("deck.pptx")).unwrap()).unwrap();
    let mut xml = String::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn custom_providers_emit_vector_pictures_or_editable_shapes() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("diagram.custom"), "provider input").unwrap();
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 80"><rect width="240" height="80" fill="#c0ffee"/></svg>"##;
    let native = json!({"version": 1, "type": "native", "width_pt": 240, "height_pt": 80, "elements": [
        {"type": "shape", "shape": "rect", "rect": [0, 0, 70, 60], "label": "Editable"},
        {"type": "text", "rect": [160, 0, 80, 60], "text": "Text"},
        {"type": "connector", "points": [[70, 30], [160, 30]], "arrow": "end"}
    ]});
    let result = build(
        dir.path(),
        r#"<deck><slide><diagram engine="vector-example" src="diagram.custom" output="svg"></diagram></slide><slide><diagram engine="native-example" output="native">node</diagram></slide></deck>"#,
        json!({
            "vector-example": provider(&json!({"version": 1, "type": "svg", "svg": svg}).to_string()),
            "native-example": provider(&native.to_string())
        }),
    );
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let vector = part(dir.path(), "ppt/slides/slide1.xml");
    assert_eq!(vector.matches("<p:pic>").count(), 1);
    assert!(vector.contains("svgBlip"));
    let native = part(dir.path(), "ppt/slides/slide2.xml");
    assert!(!native.contains("<p:pic>"));
    assert!(native.contains("Editable") && native.contains(">Text<"));
    assert!(native.contains("<a:custGeom>") && native.contains("tailEnd"));
}

#[test]
fn provider_errors_leave_existing_deliverables_in_place() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("deck.pptx"), "previous file").unwrap();
    let bad_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><image href="https://example.invalid/pixel.png"/></svg>"#;
    let safe_svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32"/></svg>"#;
    let scenarios = [
        ("missing", "auto", "unknown diagram provider"),
        ("broken", "auto", "invalid renderer response"),
        ("unsafe", "svg", "external or unsupported reference"),
        ("vector", "native", "cannot supply"),
        ("mermaid", "auto", "configure mermaid"),
    ];
    for (engine, output, expected) in scenarios {
        let html = format!(
            r#"<deck><slide><diagram engine="{engine}" output="{output}">source</diagram></slide></deck>"#
        );
        let result = build(
            dir.path(),
            &html,
            json!({
                "broken": provider("broken"),
                "unsafe": provider(&json!({"version": 1, "type": "svg", "svg": bad_svg}).to_string()),
                "vector": provider(&json!({"version": 1, "type": "svg", "svg": safe_svg}).to_string()),
            }),
        );
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(expected),
            "{stderr}"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join("deck.pptx")).unwrap(),
            "previous file"
        );
        assert!(!dir.path().join("svg").exists());
    }
}

#[test]
fn raster_fallback_keeps_the_providers_pixels_and_strict_svg_fails() {
    let work = tempfile::tempdir().unwrap();
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        20,
        10,
        image::Rgba([15, 98, 254, 255]),
    ))
    .write_to(&mut png, image::ImageFormat::Png)
    .unwrap();
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10"><foreignObject width="20" height="10"><div xmlns="http://www.w3.org/1999/xhtml">Text</div></foreignObject></svg>"#;
    let response = json!({"version": 1, "type": "svg", "svg": svg, "fallback_png": base64::prelude::BASE64_STANDARD.encode(png.get_ref())});
    for output in ["auto", "svg"] {
        let deck = format!(
            r#"<deck><slide><diagram engine="demo" output="{output}">sample</diagram></slide></deck>"#
        );
        let result = build(
            work.path(),
            &deck,
            json!({"demo": provider(&response.to_string())}),
        );
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("foreignObject"), "{stderr}");
        assert_eq!(result.status.success(), output == "auto", "{stderr}");
    }
    let mut archive =
        zip::ZipArchive::new(fs::File::open(work.path().join("deck.pptx")).unwrap()).unwrap();
    let png_path = archive
        .file_names()
        .map(Result::unwrap)
        .find(|path| path.starts_with("ppt/media/") && path.ends_with(".png"))
        .unwrap()
        .into_owned();
    let mut embedded = Vec::new();
    archive
        .by_name(&png_path)
        .unwrap()
        .read_to_end(&mut embedded)
        .unwrap();
    assert_eq!(embedded, *png.get_ref());
    assert!(!part(work.path(), "ppt/slides/slide1.xml").contains("svgBlip"));
}
