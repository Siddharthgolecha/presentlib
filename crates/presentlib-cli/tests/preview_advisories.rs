use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn crowded_line_axis_suggests_an_explicit_label_interval() {
    let dir = tempfile::tempdir().unwrap();
    let chart = r#"<deck><slide>
<chart kind="line" width="180pt" height="120pt" categories="2015,2016,2017,2018,2019,2020,2021,2022,2023,2024">
  <series values="1,2,3,4,5,6,7,8,9,10" />
  AXIS
</chart>
</slide></deck>"#;
    for (axis, expected) in [
        ("", true),
        (r#"<axis pos="bottom" label-interval="2" />"#, false),
    ] {
        fs::write(dir.path().join("deck.html"), chart.replace("AXIS", axis)).unwrap();
        let output = run(dir.path(), &["lint", "deck.html", "--strict"]);
        assert!(output.status.success(), "{output:?}");
        let diagnostics = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            diagnostics.lines().any(|line| {
                line.starts_with("advisory ") && line.contains("Set label-interval")
            }),
            expected,
            "{diagnostics}"
        );
    }
}

#[test]
fn build_reports_input_advisories_without_failing_strict() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r##"<deck theme="unknown" size="banana">
  <style>
    col { background: #123456; }
    img { border-radius: 8pt; }
    hr { border-color: #123458; }
    .grid { display: grid; grid-template-columns: repeat(auto-fit, 1fr); }
  </style>
  <component name="known-card"><box><p>Component</p></box></component>
  <slide><p>First slide</p></slide>
  <slide theme="dark" size="4:3">
    <script>const caption = "From the deck scope";</script>
    <style>p { color: #abcdef; }</style>
    <col><p text-style="giant">{{ caption }}</p></col>
    <img src="asset.svg" width="20pt" height="20pt" alt="asset" />
    <hr />
    <box class="grid" layout="row" box-shadow="0 2pt 4pt black"
      min-width="20pt" border-bottom="1pt solid red" padding-top="4pt" widht="30pt"><p>x</p></box>
    <chart kind="sparkly" width="160pt" height="100pt" categories="a" alt="c"><series values="1" /></chart>
    <smartart quick-style="fancy" color-scheme="rainbow" type="nonsense" width="150pt" height="100pt" alt="d"><item>One</item><item>Two</item></smartart>
    <shape kind="blorp" width="20pt" height="20pt" />
    <icon name="no-such-icon" />
    <custom-typo>t</custom-typo>
    <known-card />
  </slide>
</deck>"##,
    )
    .unwrap();
    fs::write(
        dir.path().join("asset.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20"/></svg>"#,
    )
    .unwrap();
    let output = run(
        dir.path(),
        &["build", "deck.html", "--strict", "--svg", "svg"],
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    for message in [
        "theme='unknown'",
        "size='banana'",
        "'theme' on <slide>",
        "'size' on <slide>",
        "<script> inside <slide>",
        "<style> inside <slide>",
        "text-style='giant'",
        "'box-shadow'",
        "'min-width'",
        "'border-bottom'",
        "'padding-top'",
        "'layout' on <box>",
        "'widht'",
        "kind='sparkly'",
        "quick-style='fancy'",
        "color-scheme='rainbow'",
        "type='nonsense'",
        "kind='blorp'",
        "name='no-such-icon'",
        "Undefined component <custom-typo>",
        "repeat(auto-fit, 1fr)",
    ] {
        assert!(
            stderr.lines().any(|line| {
                line.starts_with("advisory [")
                    && line.contains(message)
                    && !line.starts_with("advisory [slide 1 ")
            }),
            "missing advisory for {message}: {stderr}"
        );
    }
    assert!(!stderr.contains("Undefined component <known-card>"));
    let svg = fs::read_to_string(dir.path().join("svg/slide-2.svg")).unwrap();
    for token in [
        "#123456",
        "img-clip",
        "#123458",
        "From the deck scope",
        "Component",
    ] {
        assert!(svg.contains(token), "missing {token} in preview");
    }
    assert!(!svg.contains("#abcdef"));
}

#[test]
fn missing_video_and_image_report_filesystem_error() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide><video src="nope.mp4" /><img src="nope.png" /></slide></deck>"#,
    )
    .unwrap();
    let output = run(dir.path(), &["lint", "deck.html", "--strict"]);
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(!output.status.success());
    let missing_file = fs::read(dir.path().join("missing-file-for-error"))
        .unwrap_err()
        .to_string();
    for file in ["nope.mp4", "nope.png"] {
        assert!(
            log.lines()
                .any(|line| line.contains(file) && line.contains(&missing_file)),
            "{log}"
        );
    }
}

#[test]
fn corporate_preview_layers_and_potx_reuse_share_the_template_master() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("source.html"),
        r#"<deck>
          <layout name="Branded">
            <slot />
            <p x="20pt" y="480pt" size="14pt">Inherited footer</p>
          </layout>
          <slide layout="Branded"><p>Approved</p></slide>
        </deck>"#,
    )
    .unwrap();
    let source = run(dir.path(), &["build", "source.html", "-o", "source.potx"]);
    assert!(
        source.status.success(),
        "{}",
        String::from_utf8_lossy(&source.stderr)
    );
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck template="source.potx">
          <slide layout="Branded"><p>Authored content</p></slide>
          <slide pptx="source.potx" slide-number="1" preview="preview.svg" />
        </deck>"#,
    )
    .unwrap();
    fs::write(
        dir.path().join("preview.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="540"><rect width="960" height="540"/></svg>"#,
    )
    .unwrap();
    let built = run(
        dir.path(),
        &["build", "deck.html", "--svg", "svg", "--png", "png"],
    );
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let svg = fs::read_to_string(dir.path().join("svg/slide-1.svg")).unwrap();
    assert!(svg.find("Inherited footer").unwrap() < svg.find("Authored content").unwrap());
    for slide in [1, 2] {
        let png = fs::read(dir.path().join(format!("png/slide-{slide}.png"))).unwrap();
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 960);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 540);
    }
    let package = fs::File::open(dir.path().join("deck.pptx")).unwrap();
    let archive = zip::ZipArchive::new(package).unwrap();
    assert_eq!(
        archive
            .file_names()
            .map(Result::unwrap)
            .filter(|name| name.starts_with("ppt/slideMasters/") && name.ends_with(".xml"))
            .count(),
        1
    );
    let verified = run(dir.path(), &["verify", "source.html", "--native", "--json"]);
    assert!(
        verified.status.success(),
        "{}",
        String::from_utf8_lossy(&verified.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&verified.stdout).unwrap();
    assert!(report["rebuild_error"].is_null(), "{report}");
    assert_eq!(
        report["decompile_warnings"],
        serde_json::json!([]),
        "{report}"
    );
}

#[test]
fn lint_always_fails_on_layout_errors() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide><diagram engine="steps" height="80pt" alt="Steps">A → B</diagram></slide></deck>"#,
    )
    .unwrap();
    for command in [
        vec!["lint", "deck.html"],
        vec!["lint", "deck.html", "--strict"],
        vec!["build", "deck.html"],
    ] {
        let output = run(dir.path(), &command);
        assert_eq!(output.status.code(), Some(1), "{command:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.starts_with("error [") && stderr.contains(r#"engine="steps""#),
            "{stderr}"
        );
    }
    assert!(!dir.path().join("deck.pptx").exists());
}

#[test]
fn strict_lint_reports_unknown_attributes_and_keeps_data_hooks() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide>
          <p foo="1" data-filter="open">Caption</p>
          <chart labels="true" data-labels="true" width="280pt" height="150pt">
            <series bar="x" values="1"/>
            <axis ticks="3"/>
          </chart>
        </slide></deck>"#,
    )
    .unwrap();
    let output = run(dir.path(), &["lint", "deck.html", "--strict"]);
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    for message in [
        "Unrecognized attribute 'foo'",
        "'labels' on <chart> is read as a category label",
        "'data-labels' on <chart>. Did you mean 'show-values'?",
        "'bar' on <series>",
        "'ticks' on <axis>",
    ] {
        assert!(log.contains(message), "{message}: {log}");
    }
    assert!(!log.contains("data-filter"), "{log}");
}

#[test]
fn mixed_font_rtl_with_parentheses_rasterizes() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide><p dir="rtl">المعدل (5)</p></slide></deck>"#,
    )
    .unwrap();
    let output = run(
        dir.path(),
        &["build", "deck.html", "--png", "png", "--png-scale", "1"],
    );
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    let image = image::open(dir.path().join("png/slide-1.png")).unwrap();
    assert_eq!((image.width(), image.height()), (960, 540));
}

#[test]
fn log_axes_keep_both_authored_decade_ticks() {
    use std::io::Read;

    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide><chart kind="line" categories="A,B" width="320pt" height="200pt">
          <series values="0.002,0.005"/>
          <axis scale="log" min="0.001" max="0.01"/>
        </chart></slide></deck>"#,
    )
    .unwrap();
    let output = run(dir.path(), &["build", "deck.html", "--svg", "svg"]);
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    let svg = fs::read_to_string(dir.path().join("svg/slide-1.svg")).unwrap();
    for value in ["0.001", "0.01"] {
        assert!(svg.contains(&format!(">{value}</text>")), "{svg}");
    }
    let file = fs::File::open(dir.path().join("deck.pptx")).unwrap();
    let mut package = zip::ZipArchive::new(file).unwrap();
    let mut xml = String::new();
    package
        .by_name("ppt/charts/chart1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains(r#"<c:min val="0.001"/>"#), "{xml}");
    assert!(xml.contains(r#"<c:max val="0.01"/>"#), "{xml}");
}

#[test]
fn strict_lint_accepts_named_show_and_return_links() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        include_str!("../../../examples/guide/06-structure-and-presentation/custom-show.html"),
    )
    .unwrap();
    let output = run(dir.path(), &["lint", "deck.html", "--strict"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn build_and_lint_share_missing_slide_link_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r##"<deck><slide><p><a href="#Missing">Go</a></p></slide></deck>"##,
    )
    .unwrap();
    for command in ["build", "lint"] {
        let output = run(dir.path(), &[command, "deck.html", "--strict"]);
        let log = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{command}: {log}");
        assert!(
            log.contains(r##"slide link target "#Missing" was not found"##),
            "{log}"
        );
    }
    assert!(!dir.path().join("deck.pptx").exists());
}

#[test]
fn hidden_subtrees_do_not_trigger_layout_warnings() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("deck.html"),
        r#"<deck><slide>
      <p>Visible</p>
      <box style="display:none"><p width="1pt" height="1pt">Hidden overflowing text</p></box>
    </slide></deck>"#,
    )
    .unwrap();
    let output = run(
        dir.path(),
        &["build", "deck.html", "--strict", "--svg", "svg"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let svg = fs::read_to_string(dir.path().join("svg/slide-1.svg")).unwrap();
    assert!(svg.contains("Visible"));
    assert!(!svg.contains("Hidden overflowing text"));
}
