use std::io::Read;
use std::io::{Cursor, Write};
use std::path::Path;
use std::process::{Command, Output};

use presentlib_decompile::{DecompileOptions, decompile_pptx_bytes};
use presentlib_ir::model3d::{
    CONTENT_TYPE, ModelAmbientLight, ModelDirectionalLight, ModelLight, ModelLighting,
    ModelPointLight, ModelRatio, ModelSpotLight, NAMESPACE, RELATIONSHIP, default_view,
    glb_document,
};
use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const DRAWINGML_MAIN_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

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

fn part(zip: &mut ZipArchive<std::fs::File>, path: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    zip.by_name(path).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

fn child<'a, 'input>(node: roxmltree::Node<'a, 'input>, name: &str) -> roxmltree::Node<'a, 'input> {
    let namespace = if name == "srgbClr" {
        DRAWINGML_MAIN_NS
    } else {
        NAMESPACE
    };
    node.children()
        .find(|child| child.has_tag_name((namespace, name)))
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

fn custom_lighting() -> ModelLighting {
    ModelLighting {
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
    }
}

fn replace_pptx_lighting(pptx: &[u8], fixture: &str) -> Vec<u8> {
    let fixture_doc = roxmltree::Document::parse(fixture).unwrap();
    let fixture_root = fixture_doc.root_element();
    let fragment = fixture_root
        .children()
        .filter(roxmltree::Node::is_element)
        .map(|node| &fixture[node.range()])
        .collect::<Vec<_>>()
        .join("\n");

    let mut input = ZipArchive::new(Cursor::new(pptx)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == "ppt/slides/slide1.xml" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let document = roxmltree::Document::parse(&xml).unwrap();
            let model = document
                .descendants()
                .find(|node| node.has_tag_name((NAMESPACE, "model3d")))
                .unwrap();
            let viewport = model
                .children()
                .find(|node| {
                    node.has_tag_name((NAMESPACE, "objViewport"))
                        || node.has_tag_name((NAMESPACE, "winViewport"))
                })
                .unwrap();
            let mut edits: Vec<_> = model
                .children()
                .filter(|node| {
                    node.is_element()
                        && node.tag_name().namespace() == Some(NAMESPACE)
                        && matches!(
                            node.tag_name().name(),
                            "ambientLight" | "ptLight" | "spotLight" | "dirLight" | "unkLight"
                        )
                })
                .map(|node| (node.range(), String::new()))
                .collect();
            edits.push((viewport.range().end..viewport.range().end, fragment.clone()));
            edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
            drop(document);
            for (range, replacement) in edits {
                xml.replace_range(range, &replacement);
            }
            output
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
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

    let mut archive = ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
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
    view.lighting = Some(custom_lighting());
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

    let mut archive = ZipArchive::new(std::fs::File::open(&output).unwrap()).unwrap();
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
fn imported_powerpoint_lighting_survives_decompile_build_and_native_verification() {
    let temp = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model3d");
    std::fs::copy(example.join("cube.glb"), temp.path().join("cube.glb")).unwrap();
    std::fs::copy(example.join("cube.png"), temp.path().join("cube.png")).unwrap();
    let authored = temp.path().join("authored.html");
    std::fs::copy(example.join("deck.html"), &authored).unwrap();
    let base_pptx = temp.path().join("base.pptx");
    run(&["build", file(&authored), "-o", file(&base_pptx)]);

    let original = std::fs::read(&base_pptx).unwrap();
    let imported = replace_pptx_lighting(
        &original,
        include_str!("../../presentlib-decompile/src/slide/fixtures/model3d_lighting.xml"),
    );
    let project = decompile_pptx_bytes(&imported, &DecompileOptions::default()).unwrap();
    assert!(!project.report.warnings.iter().any(|warning| {
        warning.message.contains("Native 3D view") || warning.message.contains("Native 3D model")
    }));

    let root = temp.path().join("imported-project");
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("deck.html");
    std::fs::write(&source, &project.files.deck_html).unwrap();
    std::fs::write(root.join("styles.css"), &project.files.styles_css).unwrap();
    if let Some(css) = &project.files.exact_overrides_css {
        std::fs::write(root.join("exact-overrides.css"), css).unwrap();
    }
    if let Some(js) = &project.files.data_js {
        std::fs::write(root.join("data.js"), js).unwrap();
    }
    for asset in &project.assets {
        let path = root.join(&asset.rel_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &asset.bytes).unwrap();
    }

    let inspect = run(&["inspect", file(&source), "--native"]);
    let inspect: Value = serde_json::from_str(&inspect).unwrap();
    assert_eq!(
        inspect["models3d"][0]["view"]["lighting"],
        serde_json::to_value(custom_lighting()).unwrap()
    );

    let rebuilt = root.join("rebuilt.pptx");
    run(&["build", file(&source), "-o", file(&rebuilt)]);
    let report = run(&[
        "verify",
        file(&source),
        "--native",
        "--json",
        "--fail-on-loss",
    ]);
    let report: Value = serde_json::from_str(&report).unwrap();
    let emitted = report["emitted"].as_object().unwrap();
    let roundtrip = report["rebuilt"].as_object().unwrap();
    let signature = emitted
        .keys()
        .find(|key| key.starts_with("model3d 1 asset=864B:"))
        .unwrap();
    assert_eq!(emitted[signature], roundtrip[signature]);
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
