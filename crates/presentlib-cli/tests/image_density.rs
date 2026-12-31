use std::io::Read;
use std::process::Command;

#[test]
fn build_selects_responsive_image_density_for_native_and_svg_exports() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deck.html");
    let small = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>"##;
    let large = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" fill="#00ff00"/></svg>"##;
    std::fs::write(dir.path().join("small.svg"), small).unwrap();
    std::fs::write(dir.path().join("large.svg"), large).unwrap();
    std::fs::write(
        &input,
        r#"<deck><slide><picture width="40pt" height="40pt"><img src="small.svg" srcset="small.svg 1x, large.svg 2x" alt="Sample" /></picture></slide></deck>"#,
    )
    .unwrap();

    for (density, expected) in [(None, small), (Some("2"), large)] {
        let destination = tempfile::tempdir().unwrap();
        let pptx = destination.path().join("result.pptx");
        let svg = destination.path().join("svg");
        let mut command = Command::new(env!("CARGO_BIN_EXE_presentlib"));
        command.arg("build").arg(&input).arg("-o").arg(&pptx);
        command.arg("--svg").arg(&svg);
        if let Some(density) = density {
            command.args(["--image-density", density]);
        }
        let result = command.output().unwrap();
        assert!(result.status.success(), "{:?}", result);
        let mut archive = zip::ZipArchive::new(std::fs::File::open(pptx).unwrap()).unwrap();
        let asset = archive
            .file_names()
            .map(Result::unwrap)
            .find(|name| name.starts_with("ppt/media/") && name.ends_with(".svg"))
            .unwrap()
            .into_owned();
        let mut embedded = String::new();
        archive
            .by_name(&asset)
            .unwrap()
            .read_to_string(&mut embedded)
            .unwrap();
        assert_eq!(embedded, expected);
        let preview = std::fs::read_dir(svg).unwrap().next().unwrap().unwrap();
        let svg = std::fs::read_to_string(preview.path()).unwrap();
        let encoded = svg.split_once("data:image/svg+xml;base64,").unwrap().1;
        let encoded = encoded.split('"').next().unwrap();
        use base64::Engine;
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .unwrap(),
            expected.as_bytes()
        );
    }

    let invalid = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg(&input)
        .args(["--image-density", "0"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--image-density must be"));
}

#[test]
fn render_writes_svg_only_with_default_and_requested_image_density() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deck.html");
    let small = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>"##;
    let large = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="80"><rect width="80" height="80" fill="#00ff00"/></svg>"##;
    std::fs::write(dir.path().join("small.svg"), small).unwrap();
    std::fs::write(dir.path().join("large.svg"), large).unwrap();
    std::fs::write(
        &input,
        r#"<deck><slide><picture width="40pt" height="40pt"><img src="small.svg" srcset="small.svg 1x, large.svg 2x" alt="Sample" /></picture></slide></deck>"#,
    )
    .unwrap();

    let default = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("render")
        .arg(&input)
        .output()
        .unwrap();
    assert!(default.status.success(), "{default:?}");
    assert_svg_embeds(&dir.path().join("deck-preview/slide-1.svg"), small);

    let output_dir = dir.path().join("two-x");
    let two_x = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("render")
        .arg(&input)
        .args(["--image-density", "2", "--output"])
        .arg(&output_dir)
        .output()
        .unwrap();
    assert!(two_x.status.success(), "{two_x:?}");
    assert_svg_embeds(&output_dir.join("slide-1.svg"), large);
    assert_no_pptx(dir.path());
}

fn assert_svg_embeds(path: &std::path::Path, expected: &str) {
    let svg = std::fs::read_to_string(path).unwrap();
    let encoded = svg
        .split_once("data:image/svg+xml;base64,")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    use base64::Engine;
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap(),
        expected.as_bytes()
    );
}

fn assert_no_pptx(directory: &std::path::Path) {
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            assert_no_pptx(&path);
        } else {
            assert_ne!(path.extension().and_then(|ext| ext.to_str()), Some("pptx"));
        }
    }
}
