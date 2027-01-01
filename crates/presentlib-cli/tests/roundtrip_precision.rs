use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use presentlib_decompile::{DecompileOptions, decompile_pptx_bytes, decompile_pptx_file};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const PERFT_PLY_9: &str = "2439530234167";

fn cli(args: &[&str], paths: &[&Path]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .args(paths)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn zip_part(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut part = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut part)
        .unwrap();
    part
}

fn roundtrip(pptx: &Path, project: &Path) -> Vec<u8> {
    let report = decompile_pptx_file(pptx, project, &DecompileOptions::default()).unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let rebuilt = project.join("rebuilt.pptx");
    cli(&["build", "-o"], &[&rebuilt, &project.join("deck.html")]);
    std::fs::read(rebuilt).unwrap()
}

#[test]
fn native_verify_keeps_animated_balanced_titles_and_fractional_paths() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    std::fs::write(
        &source,
        r#"<deck><slide>
          <h1 x="30pt" y="30pt" width="240pt" height="90pt"
            style="text-wrap: balance; font-size: 24pt" animate="appear">One carefully balanced title across two lines</h1>
          <p x="26pt" y="122pt" width="240pt" height="35pt" animate="appear"><span style="white-space: pre-wrap">    indented code</span></p>
          <shape x="12.27pt" y="181.32pt" width="17.68pt" height="21.03pt"
            style="border-radius: 2pt 3pt 0 0; background: red" />
          <shape x="38pt" y="180pt" width="48pt" height="96pt"
            style="border-radius: 6pt; background: blue" />
          </slide></deck>"#,
    ).unwrap();
    let report = cli(
        &["verify", "--native", "--fail-on-loss", "--json", "-o"],
        &[dir.path(), &source],
    );
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert!(report["lost"].as_object().unwrap().is_empty());
    assert_eq!(report["animations"][0]["preserved"], true);
    assert!(
        report["emitted"]
            .as_object()
            .unwrap()
            .keys()
            .any(|key| key.starts_with("custGeom path"))
    );
    let xml = zip_part(
        &std::fs::read(dir.path().join("deck.pptx")).unwrap(),
        "ppt/slides/slide1.xml",
    );
    assert!(String::from_utf8(xml).unwrap().contains("<a:br>"));
}

#[test]
fn png_keeps_raster_and_svg_pictures_in_paint_order() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    image::RgbaImage::from_pixel(20, 20, image::Rgba([0, 128, 0, 255]))
        .save(dir.path().join("picture.png"))
        .unwrap();
    std::fs::write(
        &source,
        r##"<deck><slide>
      <img src="picture.png" x="10pt" y="10pt" width="60pt" height="60pt"/>
      <svg x="40pt" y="10pt" width="60pt" height="60pt" viewBox="0 0 60 60">
        <rect width="60" height="60" fill="#0000ff"/>
      </svg>
      <svg x="70pt" y="10pt" width="60pt" height="60pt" viewBox="0 0 60 60">
        <rect width="60" height="60" fill="#ff0000"/>
      </svg></slide></deck>"##,
    )
    .unwrap();
    cli(
        &["build", "--png"],
        &[
            dir.path(),
            Path::new("-o"),
            &dir.path().join("deck.pptx"),
            &source,
        ],
    );
    let png = image::open(dir.path().join("slide-1.png"))
        .unwrap()
        .to_rgba8();
    assert_eq!(png.get_pixel(25, 25).0, [0, 128, 0, 255]);
    assert_eq!(png.get_pixel(55, 25).0, [0, 0, 255, 255]);
    assert_eq!(png.get_pixel(85, 25).0, [255, 0, 0, 255]);
}

#[test]
fn large_chart_numbers_survive_the_cache_workbook_and_decompile() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.html");
    std::fs::write(
        &source,
        format!(
            r##"<deck><slide>
            <chart kind="column" width="600pt" height="115pt" categories="Ply 8,Ply 9,Ply 10" show-values="true" format="#,##0">
              <series name="Positions" values="84998978956,{PERFT_PLY_9}," />
            </chart>
            <chart kind="scatter" width="290pt" height="115pt">
              <series x-values="{PERFT_PLY_9},2439530234168" values="3.125,5.125" />
            </chart>
            <chart kind="funnel" width="290pt" height="115pt">
              <item label="Ply 9" value="{PERFT_PLY_9}" />
            </chart>
            </slide></deck>"##
        ),
    )
    .unwrap();
    let pptx = dir.path().join("source.pptx");
    let svg_dir = dir.path().join("svg");
    cli(
        &["build"],
        &[
            Path::new("--svg"),
            &svg_dir,
            Path::new("-o"),
            &pptx,
            &source,
        ],
    );
    let svg = std::fs::read_to_string(svg_dir.join("slide-1.svg")).unwrap();
    assert!(svg.contains("2,439,530,234,167"), "{svg}");
    let original = std::fs::read(&pptx).unwrap();
    let project = dir.path().join("decompiled");
    let rebuilt = roundtrip(&pptx, &project);
    let html = std::fs::read_to_string(project.join("deck.html")).unwrap();
    assert!(
        html.contains(&format!("values=\"84998978956,{PERFT_PLY_9},\"")),
        "{html}"
    );

    for package in [&original, &rebuilt] {
        for part in ["chart1.xml", "chart2.xml", "chartEx3.xml"] {
            let xml = String::from_utf8(zip_part(package, &format!("ppt/charts/{part}"))).unwrap();
            assert!(xml.contains(&format!(">{PERFT_PLY_9}</")), "{part}: {xml}");
            assert!(!xml.contains("2439530151936"), "{part}: {xml}");
        }
        let mut archive = ZipArchive::new(Cursor::new(package)).unwrap();
        let workbooks: Vec<_> = archive
            .file_names()
            .map(Result::unwrap)
            .filter(|name| name.starts_with("ppt/embeddings/") && name.ends_with(".xlsx"))
            .map(std::borrow::Cow::into_owned)
            .collect();
        assert_eq!(workbooks.len(), 3);
        for name in workbooks {
            let mut workbook = Vec::new();
            archive
                .by_name(&name)
                .unwrap()
                .read_to_end(&mut workbook)
                .unwrap();
            let sheet = String::from_utf8(zip_part(&workbook, "xl/worksheets/sheet1.xml")).unwrap();
            assert!(
                sheet.contains(&format!(">{PERFT_PLY_9}</")),
                "{name}: {sheet}"
            );
        }
    }
}

#[test]
fn picture_smartart_keeps_item_bindings_and_reports_missing_assets() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.html");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/guide/10-cookbook/escape-velocity/assets");
    let first = std::fs::read(fixture.join("race-liftoff.jpg")).unwrap();
    let second = std::fs::read(fixture.join("race-landing.jpg")).unwrap();
    std::fs::write(dir.path().join("first.jpg"), &first).unwrap();
    std::fs::write(dir.path().join("second.jpg"), &second).unwrap();
    let mut html = String::from("<deck>");
    for layout in ["picture-strips", "captioned-pictures", "picture-accent"] {
        html.push_str(&format!(
            r#"<slide><smartart type="{layout}" width="600pt" height="280pt">
            <item img="first.jpg">First</item><item>Plain</item>
            <item title="Different" img="second.jpg"><p>Different body</p></item>
            <item img="first.jpg">Reused</item>
            </smartart></slide>"#
        ));
    }
    html.push_str("</deck>");
    std::fs::write(&source, html).unwrap();
    let pptx = dir.path().join("source.pptx");
    cli(&["build", "-o"], &[&pptx, &source]);
    let original = std::fs::read(&pptx).unwrap();
    let rebuilt = roundtrip(&pptx, &dir.path().join("decompiled"));
    for package in [&original, &rebuilt] {
        let project = decompile_pptx_bytes(package, &DecompileOptions::default()).unwrap();
        assert!(
            project.report.warnings.is_empty(),
            "{:?}",
            project.report.warnings
        );
        assert_eq!(project.assets.len(), 2);
        let (_, html) = project.files.deck_html.split_once('\n').unwrap();
        let tree = roxmltree::Document::parse(html).unwrap();
        let items: Vec<_> = tree
            .descendants()
            .filter(|node| node.has_tag_name("item"))
            .collect();
        let label = |item: roxmltree::Node<'_, '_>| {
            item.attribute("title").map_or_else(
                || {
                    item.descendants()
                        .filter(|node| node.is_text())
                        .filter_map(|node| node.text())
                        .collect()
                },
                str::to_owned,
            )
        };
        assert_eq!(items.len(), 12);
        for item in items {
            let expected = match label(item).as_str() {
                "First" | "Reused" => Some(&first),
                "Different" => Some(&second),
                "Plain" => None,
                other => panic!("unexpected item {other}"),
            };
            let actual = item.attribute("img").map(|path| {
                &project
                    .assets
                    .iter()
                    .find(|asset| asset.rel_path == path)
                    .unwrap()
                    .bytes
            });
            assert_eq!(actual, expected, "wrong image on {}", label(item));
        }
    }

    let mut input = ZipArchive::new(Cursor::new(&original)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for idx in 0..input.len() {
        let mut entry = input.by_index(idx).unwrap();
        if entry.name().unwrap() == "ppt/diagrams/_rels/data1.xml.rels" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let xml = xml.replacen("../media/", "../missing-media/", 1);
            output
                .start_file(entry.name().unwrap(), SimpleFileOptions::default())
                .unwrap();
            output.write_all(xml.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    let broken = output.finish().unwrap().into_inner();
    let project = decompile_pptx_bytes(&broken, &DecompileOptions::default()).unwrap();
    assert!(
        project
            .report
            .warnings
            .iter()
            .any(|warning| warning.message.contains("SmartArt picture binding"))
    );
    assert_eq!(project.files.deck_html.matches("<smartart ").count(), 3);
    assert_eq!(project.files.deck_html.matches(" img=\"").count(), 8);
    assert!(
        project
            .files
            .deck_html
            .contains("<item><span style=\"font-style: normal\"><b>First</b>")
    );
}

#[test]
fn content_deck_preserves_all_three_rounded_corner_signatures() {
    let dir = tempfile::tempdir().unwrap();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let deck = root.join("examples/guide/03-content/deck.html");
    let json = cli(
        &["verify", "--native", "--json", "-o"],
        &[dir.path(), &deck],
    );
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    for field in ["emitted", "rebuilt"] {
        assert_eq!(report[field]["roundRect corner-radius=12.91pt"], 2);
        assert_eq!(report[field]["roundRect corner-radius=22.31pt"], 1);
    }
    assert_eq!(report["lost"], serde_json::json!({}));
}

#[test]
fn native_zoom_verifier_checks_all_four_navigation_objects() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let deck = root.join("examples/guide/06-structure-and-presentation/zoom-handoff.html");
    let output = cli(
        &["verify", "--native", "--fail-on-loss", "--json"],
        &[&deck],
    );
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    let signature = |name: &str| {
        report[name]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, _)| key.starts_with("zoom "))
            .map(|(key, count)| (key.as_str(), count.as_u64().unwrap()))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let emitted = signature("emitted");
    assert_eq!(emitted.values().sum::<u64>(), 4);
    assert_eq!(emitted, signature("rebuilt"));
    assert!(
        emitted
            .keys()
            .any(|key| key.starts_with("zoom slide ") && key.contains("return=false"))
    );
    assert!(emitted.keys().any(|key| key.starts_with("zoom summary ")
        && key.contains("\"Entry\" return=true, \"Descent\" return=true")));
}

#[test]
fn scatter_error_bars_preserve_axis_direction_and_sparse_workbook_values() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.html");
    std::fs::write(&source, r#"<deck><slide><chart kind="scatter" width="600pt" height="350pt">
      <series name="Measured" x="4,,8" values="2,,6">
        <error-bars axis="x" direction="minus" type="custom" minus="0.125,,0.75"/>
        <error-bars axis="y" direction="both" type="custom" plus="0.25,,0.625" minus="0.375,,0.875"/>
      </series>
      <series name="Horizontal only" x="1" values="4"><error-bars axis="x" direction="plus" type="fixed" value="1.125"/></series>
      <series name="Vertical only" x="2" values="7"><error-bars axis="y" direction="minus" type="percentage" value="12.5"/></series>
    </chart></slide></deck>"#).unwrap();
    let pptx = dir.path().join("source.pptx");
    let svg = dir.path().join("svg");
    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&pptx)
        .arg("--svg")
        .arg(&svg)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rendered = std::fs::read_to_string(svg.join("slide-1.svg")).unwrap();
    assert_eq!(rendered.matches("class=\"chart-error-bar\"").count(), 6);
    assert!(!rendered.contains("data-series=\"Measured\" data-point=\"1\""));

    let original = std::fs::read(&pptx).unwrap();
    let project = dir.path().join("decompiled");
    let rebuilt = roundtrip(&pptx, &project);
    let html = std::fs::read_to_string(project.join("deck.html")).unwrap();
    assert!(
        html.contains(
            r#"<error-bars axis="x" type="custom" plus="" minus="0.125,,0.75" direction="minus""#
        ),
        "{html}"
    );
    assert!(html.contains(r#"<error-bars type="custom" plus="0.25,,0.625" minus="0.375,,0.875""#));
    for package in [&original, &rebuilt] {
        let xml = String::from_utf8(zip_part(package, "ppt/charts/chart1.xml")).unwrap();
        let root = roxmltree::Document::parse(&xml).unwrap();
        let bars: Vec<_> = root
            .descendants()
            .filter(|n| n.has_tag_name("errBars"))
            .collect();
        let property = |node: roxmltree::Node<'_, '_>, tag: &str| {
            node.children()
                .find(|n| n.has_tag_name(tag))
                .unwrap()
                .attribute("val")
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            bars.iter()
                .map(|n| (property(*n, "errDir"), property(*n, "errBarType")))
                .collect::<Vec<_>>(),
            [
                ("x".into(), "minus".into()),
                ("y".into(), "both".into()),
                ("x".into(), "plus".into()),
                ("y".into(), "minus".into())
            ],
        );
        let formulas: Vec<_> = bars
            .iter()
            .flat_map(|n| {
                n.descendants()
                    .filter(|n| n.has_tag_name("f"))
                    .filter_map(|n| n.text())
            })
            .collect();
        assert_eq!(
            formulas,
            ["Sheet1!$H$2:$H$4", "Sheet1!$I$2:$I$4", "Sheet1!$J$2:$J$4"]
        );
        assert!(xml.contains(r#"<c:pt idx="2"><c:v>0.75</c:v></c:pt>"#));
        let workbook = zip_part(package, "ppt/embeddings/chart1.xlsx");
        let sheet = String::from_utf8(zip_part(&workbook, "xl/worksheets/sheet1.xml")).unwrap();
        for (column, value) in [("H", 0.75), ("I", 0.625), ("J", 0.875)] {
            assert!(
                sheet.contains(&format!(r#"<c r="{column}4"><v>{value}</v></c>"#)),
                "{sheet}"
            );
            assert!(sheet.contains(&format!(r#"<c r="{column}3"/>"#)), "{sheet}");
        }
    }
}

#[test]
fn duplicate_and_misaligned_error_bar_declarations_fail_build() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("invalid.html");
    for (bars, expected) in [
        (
            r#"<error-bars value="1"/><error-bars axis="y" value="2"/>"#,
            "duplicate error-bars axis",
        ),
        (
            r#"<error-bars axis="x" type="custom" direction="plus" plus="0.25"/>"#,
            "custom ranges must match",
        ),
    ] {
        std::fs::write(&source, format!(r#"<deck><slide><chart kind="scatter"><series x="1,2" values="2,3">{bars}</series></chart></slide></deck>"#)).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
            .args(["build", "-o"])
            .arg(dir.path().join("invalid.pptx"))
            .arg(&source)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(expected),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

#[test]
fn timed_exit_and_standalone_visibility_preserve_their_native_timing() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("exits.html");
    std::fs::write(
        &deck,
        r##"<deck><slide>
          <shape width="80pt" height="70pt" style="animation: pptx-exit-fade 100ms;" bg="#4a90e2">Fade</shape>
          <shape width="80pt" height="70pt" style="animation: pptx-exit-appear 1ms;" bg="#4a90e2">Hide</shape>
        </slide></deck>"##,
    )
    .unwrap();
    let json = cli(
        &["verify", "--native", "--fail-on-loss", "--json"],
        &[&deck],
    );
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["animations"][0]["effect_count"], 2);
    assert_eq!(report["animations"][0]["preserved"], true);
}

#[test]
fn error_bar_direction_accepts_existing_serialized_chart_data() {
    use presentlib_ir::{ErrorBarDirection, ErrorBars};

    for (legacy, expected) in [
        (true, ErrorBarDirection::Both),
        (false, ErrorBarDirection::Plus),
    ] {
        let bars: ErrorBars = serde_json::from_value(serde_json::json!({
            "kind": { "kind": "fixed", "value": 3.25 },
            "both_directions": legacy,
        }))
        .unwrap();
        assert_eq!(bars.direction, expected);
    }

    let bars: ErrorBars = serde_json::from_value(serde_json::json!({
        "kind": { "kind": "custom", "plus": [], "minus": [0.125, null, 0.75] },
        "direction": "minus",
    }))
    .unwrap();
    assert_eq!(bars.direction, ErrorBarDirection::Minus);
    assert_eq!(
        serde_json::to_value(bars).unwrap()["kind"]["minus"][1],
        serde_json::Value::Null
    );
}
