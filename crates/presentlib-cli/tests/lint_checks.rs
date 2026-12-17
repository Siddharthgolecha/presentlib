use std::io::Read;
use std::path::Path;
use std::process::{Command, Output};

use presentlib_layout::{LayoutDeck, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

const TIMED: &str = r#"<deck>
  <slide advance-after="1500ms">
    <p x="40pt" y="40pt" width="300pt" animate-sequence='[{"effect":"entrance-fade","trigger":"with-previous","delayMs":1000,"durationMs":800}]'>Cut off</p>
  </slide>
  <slide advance-after="3000ms">
    <p x="40pt" y="40pt" width="300pt" animate-sequence='[{"effect":"entrance-fade","trigger":"with-previous","durationMs":800}]'>First</p>
    <p x="40pt" y="80pt" width="300pt" animate-sequence='[{"effect":"emphasis-spin","trigger":"after-previous","durationMs":1000,"repeatUntil":"slide-end"}]'>Loops</p>
    <p x="40pt" y="120pt" width="300pt" animate-sequence='[{"effect":"entrance-fade","trigger":"after-previous","durationMs":2000}]'>Last</p>
  </slide>
  <slide advance-after="4000ms">
    <p x="40pt" y="40pt" width="300pt" animate-sequence='[{"effect":"entrance-fade","trigger":"with-previous","durationMs":500,"iterations":3,"options":{"autoReverse":true}}]'>Fits</p>
    <p x="40pt" y="80pt" width="300pt" animate-sequence='[{"effect":"entrance-fade","durationMs":9000}]'>On click</p>
  </slide>
</deck>"#;

fn layout(source: &str) -> LayoutDeck {
    layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()))
}

fn lint(source: &str, args: &[&str]) -> (Output, String) {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.html");
    std::fs::write(&deck, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("lint")
        .arg(&deck)
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    (output, text)
}

fn slide_xml(pptx: &Path, slide: usize) -> String {
    let mut package = zip::ZipArchive::new(std::fs::File::open(pptx).unwrap()).unwrap();
    let mut xml = String::new();
    package
        .by_name(&format!("ppt/slides/slide{slide}.xml"))
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn automatic_end_counts_every_part_of_a_chart_build() {
    // Four categories of 300 ms each, from 200 ms: the last bar finishes at 1400 ms.
    let deck = layout(
        r#"<deck><slide advance-after="1000ms">
          <chart kind="column" categories="A, B, C, D" animate-sequence='[{"effect":"entrance-wipe","trigger":"with-previous","delayMs":200,"durationMs":300,"build":"category"}]'>
            <series name="One" values="1,2,3,4"/>
          </chart>
        </slide></deck>"#,
    );
    assert_eq!(deck.slides[0].animations.automatic_end_ms(), Some(1400));
}

#[test]
fn automatic_end_follows_the_blocks_the_pptx_writer_emits() {
    let deck = layout(TIMED);
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    let ends: Vec<_> = deck
        .slides
        .iter()
        .map(|slide| slide.animations.automatic_end_ms())
        .collect();
    // Slide 2: the loop starts at 800 ms and counts once, so the last fade runs 1800-3800 ms.
    // Slide 3: three auto-reversed 500 ms passes take 3000 ms; the click effect is not automatic.
    assert_eq!(ends, [Some(1800), Some(3800), Some(3000)]);

    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    let output = dir.path().join("deck.pptx");
    std::fs::write(&source, TIMED).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg(&source)
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let xml = slide_xml(&output, 2);
    assert!(xml.contains(r#"<p:cond delay="1800"/>"#), "{xml}");
}

#[test]
fn lint_warns_when_advance_after_cuts_off_automatic_effects() {
    let (output, text) = lint(TIMED, &["--strict"]);
    assert!(!output.status.success(), "{text}");
    assert!(
        text.contains(
            "[slide 1 (2:3)]: advance-after is 1500ms but the automatic effects run until 1800ms"
        ),
        "{text}"
    );
    assert!(
        text.contains("Set advance-after to at least 3800ms"),
        "{text}"
    );
    assert!(!text.contains("slide 3"), "{text}");

    let fitted = TIMED
        .replace(r#"advance-after="1500ms""#, r#"advance-after="1800ms""#)
        .replace(r#"advance-after="3000ms""#, r#"advance-after="4200ms""#);
    let (output, text) = lint(&fitted, &["--strict"]);
    assert!(output.status.success(), "{text}");
}

#[test]
fn typography_flags_cramped_labels_but_not_planned_breaks() {
    let deck = r#"<deck>
  <slide>
    <p x="40pt" y="40pt" width="30pt" style="font-size: 12pt">LEAVING THE PAD</p>
    <p x="40pt" y="120pt" width="400pt" style="font-size: 12pt">LEAVING THE<br />PAD</p>
    <p x="40pt" y="200pt" width="400pt" style="font-size: 12pt">LEAVING THE PAD</p>
  </slide>
</deck>"#;
    let (output, text) = lint(deck, &["--strict"]);
    assert!(output.status.success(), "the wrap check is opt-in: {text}");

    let (output, text) = lint(deck, &["--strict", "--typography"]);
    assert!(!output.status.success(), "{text}");
    let warnings: Vec<_> = text
        .lines()
        .filter(|line| line.contains("short text wraps"))
        .collect();
    assert_eq!(warnings.len(), 1, "{text}");
    assert!(
        warnings[0].contains("[slide 1 (3:5)]: <p> short text wraps onto"),
        "{text}"
    );
    assert!(warnings[0].contains(r#"("LEAV"#), "{text}");
}
