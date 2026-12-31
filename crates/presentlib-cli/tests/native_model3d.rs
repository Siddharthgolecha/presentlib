use std::io::Read;
use std::path::Path;
use std::process::{Command, Output};

use presentlib_ir::model3d::{
    CONTENT_TYPE, ModelAmbientLight, ModelDirectionalLight, ModelLight, ModelLighting,
    ModelPointLight, ModelRatio, ModelSpotLight, NAMESPACE, RELATIONSHIP, default_view,
    glb_document,
};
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

fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, name: &str) -> roxmltree::Node<'a, 'input> {
    node.children()
        .find(|child| child.tag_name().name() == name)
        .unwrap_or_else(|| panic!("missing {name} under {}", node.tag_name().name()))
}

fn assert_color(node: roxmltree::Node<'_, '_>, expected: &str) {
    assert_eq!(
        child(child(node, "clr"), "srgbClr").attribute("val"),
        Some(expected)
    );
}

fn assert_ratio(node: roxmltree::Node<'_, '_>, name: &str, n: &str, d: &str) {
    let ratio = child(node, name);
    assert_eq!(ratio.attribute("n"), Some(n));
    assert_eq!(ratio.attribute("d"), Some(d));
}

fn assert_point(node: roxmltree::Node<'_, '_>, name: &str, [x, y, z]: [&str; 3]) {
    let point = child(node, name);
    assert_eq!(point.attribute("x"), Some(x));
    assert_eq!(point.attribute("y"), Some(y));
    assert_eq!(point.attribute("z"), Some(z));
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
fn custom_native_lighting_exports_and_verifies_all_powerpoint_light_types() {
    let temp = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model3d");
    std::fs::copy(example.join("cube.glb"), temp.path().join("cube.glb")).unwrap();
    std::fs::copy(example.join("cube.png"), temp.path().join("cube.png")).unwrap();

    let glb = include_bytes!("../../../examples/model3d/cube.glb");
    let document = glb_document(glb).unwrap();
    let mut view = default_view(&document, 2_000_000);
    view.lighting = Some(ModelLighting {
        ambient: Some(ModelAmbientLight {
            enabled: Some(false),
            color: [124, 147, 164],
            illuminance: ModelRatio {
                numerator: 175_000,
                denominator: 1_250_000,
            },
        }),
        lights: vec![
            ModelLight::Point(ModelPointLight {
                enabled: Some(true),
                radius: 1_400,
                color: [255, 170, 51],
                intensity: ModelRatio {
                    numerator: 875_000,
                    denominator: 250_000,
                },
                position: [1_234_567, -7_654_321, 41_000],
            }),
            ModelLight::Spot(ModelSpotLight {
                enabled: Some(false),
                radius: 22_000,
                spot_angle: 3_600_000,
                color: [85, 160, 224],
                intensity: ModelRatio {
                    numerator: 333_333,
                    denominator: 700_000,
                },
                position: [-100, 200, 300],
                look_at: [400, 500, 600],
            }),
            ModelLight::Directional(ModelDirectionalLight {
                enabled: Some(true),
                angular_radius: 45_000,
                color: [221, 238, 255],
                illuminance: ModelRatio {
                    numerator: 987_654,
                    denominator: 123_456,
                },
                position: [700, 800, 900],
                look_at: [-1_000, -1_100, -1_200],
            }),
        ],
    });
    let native_view = serde_json::to_string(&view).unwrap();
    let original = std::fs::read_to_string(example.join("deck.html")).unwrap();
    let start = original.find("<model3d").unwrap();
    let end = start + original[start..].find("/>").unwrap() + 2;
    let model = format!(
        r#"<model3d id="cube" src="cube.glb" poster="cube.png" pitch="-25" yaw="35" native-view='{native_view}' width="240pt" height="240pt" alt="Blue cube shown from above and to the side" />"#
    );
    let source = temp.path().join("lighting.html");
    std::fs::write(
        &source,
        format!("{}{}{}", &original[..start], model, &original[end..]),
    )
    .unwrap();
    let output = temp.path().join("lighting.pptx");
    let preview = temp.path().join("svg");
    run(&[
        "build",
        file(&source),
        "-o",
        file(&output),
        "--svg",
        file(&preview),
    ]);
    assert!(
        std::fs::read_to_string(preview.join("slide-1.svg"))
            .unwrap()
            .contains("data:image/png;base64,")
    );

    let mut archive = zip::ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
    let slide = String::from_utf8(part(&mut archive, "ppt/slides/slide1.xml")).unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    let model = doc
        .descendants()
        .find(|node| node.has_tag_name((NAMESPACE, "model3d")))
        .unwrap();
    let ambient = model
        .children()
        .find(|node| node.has_tag_name((NAMESPACE, "ambientLight")))
        .unwrap();
    assert_eq!(ambient.attribute("enabled"), Some("0"));
    assert_color(ambient, "7C93A4");
    assert_ratio(ambient, "illuminance", "175000", "1250000");
    for (kind, angle_name, angle_value) in [
        ("ptLight", "rad", "1400"),
        ("spotLight", "spotAng", "3600000"),
        ("dirLight", "angularRad", "45000"),
    ] {
        let light = model
            .children()
            .find(|node| node.has_tag_name((NAMESPACE, kind)))
            .unwrap();
        assert_eq!(light.attribute(angle_name), Some(angle_value));
    }
    let point = model
        .children()
        .find(|node| node.has_tag_name((NAMESPACE, "ptLight")))
        .unwrap();
    assert_eq!(point.attribute("enabled"), Some("1"));
    assert_color(point, "FFAA33");
    assert_ratio(point, "intensity", "875000", "250000");
    assert_point(point, "pos", ["1234567", "-7654321", "41000"]);
    let spot = model
        .children()
        .find(|node| node.has_tag_name((NAMESPACE, "spotLight")))
        .unwrap();
    assert_eq!(spot.attribute("enabled"), Some("0"));
    assert_eq!(spot.attribute("rad"), Some("22000"));
    assert_color(spot, "55A0E0");
    assert_ratio(spot, "intensity", "333333", "700000");
    assert_point(spot, "pos", ["-100", "200", "300"]);
    assert_point(spot, "lookAt", ["400", "500", "600"]);
    let directional = model
        .children()
        .find(|node| node.has_tag_name((NAMESPACE, "dirLight")))
        .unwrap();
    assert_eq!(directional.attribute("enabled"), Some("1"));
    assert_color(directional, "DDEEFF");
    assert_ratio(directional, "illuminance", "987654", "123456");
    assert_point(directional, "pos", ["700", "800", "900"]);
    assert_point(directional, "lookAt", ["-1000", "-1100", "-1200"]);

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
    assert_eq!(emitted[signature], rebuilt[signature]);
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
