use std::io::Read;
use std::path::Path;
use std::process::{Command, Output};

const TEMPLATE: &str = r#"<deck size="1920x1080">
  <layout name="Cover, plain" type="title">
    <h1 placeholder="title" x="80pt" y="40pt" width="1750pt" height="735pt" style="font-size:86pt; line-height:1">Cover</h1>
  </layout>
  <layout name="Stock" type="obj">
    <h1 placeholder="title" x="80pt" y="30pt" width="700pt" height="600pt" style="font-size:44pt">Headline</h1>
    <p placeholder="body:12" x="80pt" y="640pt" width="1600pt" height="400pt" style="font-size:36pt">Claim</p>
  </layout>
  <slide layout="Blank">
    <p>Use the cover layouts exactly as provided.</p>
  </slide>
  <slide layout="Stock">
    <h1 placeholder="title">36/44pt headline,<br />3 lines maximum,<br />sentence case<br />28/36pt subhead</h1>
    <p placeholder="idx:12">28/36pt text. Add a superscript number and add a source URL in the speaker notes.<sup>1</sup></p>
    <p x="80pt" y="1010pt" width="400pt">Source: 1. Example source</p>
  </slide>
  <slide layout="Stock">
    <h1 placeholder="title">36/44pt headline,<br />3 lines maximum,<br />sentence case<br />28/36pt subhead</h1>
    <p placeholder="idx:12">28/36pt text. Add a superscript number and add a source URL in the speaker notes.<sup>2</sup></p>
  </slide>
</deck>"#;

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn assert_pass(output: &Output) {
    assert!(output.status.success(), "{}", stderr(output));
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn package(dir: &Path) {
    std::fs::write(dir.join("template.html"), TEMPLATE).unwrap();
    assert_pass(&run(
        dir,
        &["template", "build", "template.html", "-o", "template.potx"],
    ));
}

#[test]
fn briefs_and_extended_layouts_report_sample_provenance_and_policy_targets() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    package(dir);

    let inspect = run(
        dir,
        &[
            "template",
            "inspect",
            "template.potx",
            "-o",
            "brief",
            "--no-previews",
        ],
    );
    assert_pass(&inspect);
    assert!(stderr(&inspect).contains("3 sample slides carry authoring rules"));
    let md = std::fs::read_to_string(dir.join("brief/TEMPLATE.md")).unwrap();
    assert!(md.contains("## Rules in the sample slides"));
    assert!(md.contains("3 lines maximum, sentence case (samples 2, 3)"));
    assert!(md.contains("### Cover, plain"));
    assert!(md.contains("Use the layout as provided (sample 1)"));
    assert_eq!(md.matches("3 lines maximum").count(), 1);
    assert!(!md.contains("notes.1"));
    let brief: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("brief/template.json")).unwrap()).unwrap();
    assert_eq!(brief["samples"][1]["guidance"]["slots"][0]["max_lines"], 3);
    let stock = brief["layouts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["name"] == "Stock")
        .unwrap();
    assert_eq!(
        stock["guidance"]["slots"][0]["also_samples"],
        serde_json::json!([3])
    );
    let loaded = presentlib_parse::load_template(&dir.join("template.potx")).unwrap();
    assert!(
        loaded.samples[1]
            .text
            .iter()
            .flat_map(|shape| &shape.runs)
            .any(|run| run.superscript && run.text == "1")
    );
    assert_eq!(
        brief["samples"][1]["guidance"]["slots"][1]["secondary"],
        true
    );

    std::fs::write(
        dir.join("extension.html"),
        r#"<deck>
      <layout name="Derived" guidance-from="Stock">
        <h1 placeholder="title" x="80pt" y="30pt" width="1600pt" height="600pt">Headline</h1>
        <p placeholder="body:12" x="80pt" y="640pt" width="1600pt" height="400pt">Claim</p>
      </layout>
    </deck>"#,
    )
    .unwrap();
    assert_pass(&run(
        dir,
        &[
            "template",
            "build",
            "extension.html",
            "--base",
            "template.potx",
            "-o",
            "extended.potx",
        ],
    ));
    let extended = presentlib_parse::load_template(&dir.join("extended.potx")).unwrap();
    let derived = extended.find_layout("Derived").unwrap();
    assert_eq!(derived.copied_guidance.slots[0].sample, 2);

    std::fs::write(
        dir.join("template-policy.json"),
        r#"{"guidance":{"1":["Stock"]}}"#,
    )
    .unwrap();
    let inspect = run(dir, &["template", "inspect", "template.potx", "--json"]);
    assert_pass(&inspect);
    let brief: serde_json::Value = serde_json::from_slice(&inspect.stdout).unwrap();
    let layouts = brief["layouts"].as_array().unwrap();
    let conventions =
        |name| &layouts.iter().find(|l| l["name"] == name).unwrap()["guidance"]["conventions"];
    assert!(conventions("Cover, plain").as_array().unwrap().is_empty());
    assert!(
        conventions("Stock")
            .as_array()
            .unwrap()
            .iter()
            .any(|rule| rule["kind"] == "as-provided")
    );
}

#[test]
fn typography_and_conformance_enforce_sample_guidance_at_the_resolved_frame() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    package(dir);
    let bad = r#"<deck template="template.potx">
      <slide layout="Cover, plain">
        <h1 placeholder="title">Cover</h1>
        <shape x="100pt" y="800pt" width="80pt" height="80pt" fill="accent1"/>
      </slide>
      <slide layout="Stock">
        <h1 placeholder="title" style="font-size:40pt">Several Capitalized Words That Keep Wrapping Across Lines Under This Large Heading With No Manual Line Break Anywhere In The Entire Long Title <span style="font-size:20pt">Again</span></h1>
        <p placeholder="idx:12">A short claim</p>
      </slide>
    </deck>"#;
    std::fs::write(dir.join("bad.html"), bad).unwrap();
    let lint = run(dir, &["lint", "bad.html", "--strict", "--typography"]);
    let report = stderr(&lint);
    assert!(!lint.status.success(), "{report}");
    for rule in [
        "as-provided",
        "guidance-size",
        "guidance-lines",
        "guidance-case",
        "source-citation",
    ] {
        assert!(report.contains(&format!("[{rule}]")), "{report}");
    }
    assert!(report.contains("speaker notes need"));
    assert!(report.contains("content slot idx:12"));
    assert!(
        report
            .lines()
            .any(|line| line.starts_with("advisory") && line.contains("[guidance-case]"))
    );

    let good = r#"<deck template="template.potx">
      <slide layout="Stock" notes="1. https://example.test/source">
        <h1 placeholder="title" style="font-size:36pt">A readable title<br />in two lines<br /><span style="font-size:28pt">A smaller subhead<br />A presenter<br />A date</span></h1>
        <p placeholder="idx:12">A short claim<sup>1</sup></p>
      </slide>
    </deck>"#;
    std::fs::write(dir.join("good.html"), good).unwrap();
    assert_pass(&run(
        dir,
        &["build", "good.html", "--strict", "-o", "good.pptx"],
    ));
    assert!(!stderr(&run(dir, &["lint", "good.html", "--strict"])).contains("[guidance-lines]"));
    let exception = bad.replace(
        r#"<slide layout="Cover, plain">"#,
        r#"<slide layout="Cover, plain" template-exception="as-provided: approved cover mark">"#,
    );
    std::fs::write(dir.join("exception.html"), exception).unwrap();
    let lint = run(dir, &["lint", "exception.html", "--strict"]);
    assert!(!stderr(&lint).contains("[as-provided]"));
    assert!(
        String::from_utf8_lossy(&lint.stdout).contains("as-provided 0 finding(s), 1 exception(s)")
    );
}

#[test]
fn mixed_size_title_fits_and_charts_scale_by_canvas() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    package(dir);
    let deck = r#"<deck template="template.potx">
      <style>.labels { font-size: 19pt; }</style>
      <slide layout="Cover, plain">
        <h1 placeholder="title">First line<br />Second line<br />Third line<br />Fourth line<br />
          <span style="font-size:28pt; line-height:28pt">Subtitle<br /><br />Another small line<br />Presenter</span>
        </h1>
      </slide>
      <slide layout="Blank">
        <chart kind="column" categories="Alpha, Beta" x="140pt" y="100pt" width="750pt" height="480pt">
          <series name="First" values="1, 2"/>
        </chart>
        <chart kind="column" title="Styled chart" categories="Alpha, Beta" x="970pt" y="100pt" width="750pt" height="480pt" style="font-size: 22pt">
          <series name="First" values="31, 42"/>
          <series name="Second" values="13, 24"/>
          <axis pos="left" style="font-size: 24pt"/>
          <legend style="font-size: 26pt"/>
          <data-labels class="labels"/>
        </chart>
      </slide>
    </deck>"#;
    std::fs::write(dir.join("deck.html"), deck).unwrap();
    assert_pass(&run(
        dir,
        &[
            "build",
            "deck.html",
            "--strict",
            "--svg",
            "svg",
            "-o",
            "deck.pptx",
        ],
    ));
    let mut zip =
        zip::ZipArchive::new(std::fs::File::open(dir.join("deck.pptx")).unwrap()).unwrap();
    let mut slide = String::new();
    zip.by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    assert!(slide.contains(r#"<a:endParaRPr lang="en-US" sz="2800""#));
    assert!(slide.matches(r#"<a:spcPts val="2800"/>"#).count() >= 4);
    for (index, sizes) in [(1, &[1700, 2000][..]), (2, &[1900, 2200, 2400, 2600][..])] {
        let mut xml = String::new();
        zip.by_name(&format!("ppt/charts/chart{index}.xml"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        for size in sizes {
            assert!(xml.contains(&format!(r#"sz="{size}""#)), "{xml}");
        }
    }
    let svg = std::fs::read_to_string(dir.join("svg/slide-2.svg")).unwrap();
    for size in [17, 20, 19, 22, 24, 26] {
        assert!(
            svg.contains(&format!("font-size=\"{size}\"")),
            "missing {size}pt"
        );
    }
    let tiny = deck.replace("font-size: 24pt", "font-size: 12pt");
    std::fs::write(dir.join("tiny.html"), tiny).unwrap();
    let lint = run(dir, &["lint", "tiny.html", "--strict", "--typography"]);
    assert!(stderr(&lint).contains("<chart> text is small for this canvas"));
}
