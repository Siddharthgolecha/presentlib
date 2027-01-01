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

#[test]
fn strict_lint_resolves_named_show_links_but_rejects_unknown_shows() {
    let source = r##"<deck><slide name="intro">
      <p><a href="#show:Short%20Version?return=true">Launch</a></p>
      </slide><slide name="part"/><custom-show name="Short Version" slides="part"/></deck>"##;
    let (output, text) = lint(source, &["--strict"]);
    assert!(output.status.success(), "{text}");

    let (output, text) = lint(&source.replace("Short%20Version", "Missing"), &["--strict"]);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("unknown show 'Missing'"), "{text}");
}

#[test]
fn histogram_reference_lines_are_rejected_instead_of_dropped() {
    let source = r#"<deck><slide><chart kind="histogram" width="300pt" height="240pt"
      bin-width="5" values="1,2,6"><ref-line axis="left" value="2"/></chart></slide></deck>"#;
    let (output, text) = lint(source, &[]);
    assert!(!output.status.success(), "{text}");
    assert!(
        text.contains("reference lines are not supported on native ChartEx charts"),
        "{text}"
    );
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
fn strict_build_marks_existing_output_as_stale_without_overwriting_it() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.html");
    let pptx = dir.path().join("published.pptx");
    std::fs::write(
        &deck,
        r#"<deck><slide><p x="4000pt" width="100pt">Off slide</p></slide></deck>"#,
    )
    .unwrap();
    std::fs::write(&pptx, b"previous output").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg("--strict")
        .arg(&deck)
        .arg("-o")
        .arg(&pptx)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.contains("--strict rejected warnings")
            && stderr.contains("Any existing file there is from a previous build")
            && stderr.contains("published.pptx"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&pptx).unwrap(), b"previous output");
}

#[test]
fn lint_reports_row_reveal_and_display_math_that_does_not_fit() {
    let (_, result) = lint(
        r#"<deck><slide>
      <table><tr reveal-on="click"><td>Row</td></tr></table>
      <column width="85pt"><math style="width: 70pt; font-size: 20pt">a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p</math></column>
      <math width="150pt">x</math>
    </slide></deck>"#,
        &[],
    );
    assert!(
        result.contains("'reveal-on' on <tr> is ignored"),
        "{result}"
    );
    assert_eq!(
        result.matches("<math> overflows its box").count(),
        1,
        "{result}"
    );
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

#[test]
fn qualified_examples_keep_short_flex_labels_on_one_line() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for (deck, expected_label) in [
        ("guide/03-content/deck.html", "Coast to the Moon"),
        (
            "guide/10-cookbook/transit-ridership/deck.html",
            "Elizabeth line 7.2%",
        ),
    ] {
        let path = examples.join(deck);
        let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
            .args(["--script-timeout-ms", "5000", "lint"])
            .arg(&path)
            .args(["--strict", "--accessibility", "--typography"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {text}", path.display());
        assert!(
            !text.contains("short text wraps"),
            "{} ({expected_label}): {text}",
            path.display()
        );
    }
}

#[test]
fn typography_flags_small_table_runs_and_hyphenated_titles() {
    let source = r#"<deck size="1920x1080"><slide>
      <h1 x="40pt" y="40pt" width="84pt" style="font-size: 20pt">A new room-based system for tracking indoor occupancy</h1>
      <h1 x="300pt" y="40pt" width="700pt" style="font-size: 20pt">A planned room-<br />based title</h1>
      <table x="40pt" y="350pt" width="500pt" style="font-size: 28pt">
        <tr><th>Readable</th><td style="font-size: 13pt">Tiny</td></tr>
      </table>
      <table x="700pt" y="350pt" width="500pt" style="font-size: 20pt">
        <tr><td>At the threshold</td><td></td></tr>
      </table>
    </slide></deck>"#;
    let (output, report) = lint(source, &["--strict", "--typography"]);
    assert!(!output.status.success(), "{report}");
    assert_eq!(
        report.matches("title wraps at a hyphen").count(),
        1,
        "{report}"
    );
    assert_eq!(
        report.matches("text is small for this canvas").count(),
        1,
        "{report}"
    );
    assert!(
        report.contains("13.0pt; suggested minimum 20.0pt"),
        "{report}"
    );
}

#[test]
fn typography_advises_on_the_formula_that_exceeds_the_frame() {
    let deck = r#"<deck><slide>
      <p id="narrow" width="145pt" height="100pt" style="font-size:28pt">Value <m>W(s)=a+b+c+d+e+f+g+h+i+j+k+l</m></p>
      <p id="wide" width="880pt" height="100pt" style="font-size:28pt"><m>W(s)=a+b+c+d+e+f+g+h+i+j+k+l</m></p>
      <p id="fraction" width="150pt" height="100pt" style="font-size:28pt"><m>Y=\frac{1234}{5678}</m></p>
      <p id="refit" width="390pt" height="100pt" style="font-size:26pt"><m>\quad\lor\forall b\in B(s,a):T(s,a,b)\in W_k\,\}</m></p>
      <p id="too-wide" width="390pt" height="100pt" style="font-size:28pt"><m>\quad\lor\forall b\in B(s,a):T(s,a,b)\in W_k\,\}</m></p>
    </slide></deck>"#;
    let (output, report) = lint(deck, &["--strict", "--typography"]);
    assert!(output.status.success(), "{report}");
    let advisories: Vec<_> = report
        .lines()
        .filter(|line| line.contains("inline math wraps across lines"))
        .collect();
    assert_eq!(advisories.len(), 2, "{report}");
    assert!(
        advisories
            .iter()
            .all(|line| line.starts_with("advisory") && line.contains("display <math>"))
    );
    assert!(
        advisories[0].contains("W(s)=a+b+c+d+e+f+g+h+i+j+k+l"),
        "{report}"
    );
    assert!(
        advisories[1].contains(r"\quad\lor\forall b\in B(s,a)")
            && advisories[1].contains(r#"T(s, a, b)""#),
        "{report}"
    );
}

#[test]
fn typography_checks_inline_equation_height() {
    let (_, report) = lint(
        r#"<deck><slide>
      <p style="font-size:24pt;line-height:1"><m>x^2</m><br/><m>\begin{aligned}a&amp;=b\\c&amp;=d\end{aligned}</m></p>
      <p><math>\frac{a}{b}</math></p>
      <p style="line-height:1"><m>\frac{a}{b}</m><br/><m>\begin{cases}a \\ b\end{cases}</m></p>
      <p style="line-height:5"><m>\frac{a}{b}</m></p>
    </slide></deck>"#,
        &["--typography"],
    );
    assert_eq!(
        report.matches("display-height formula").count(),
        3,
        "{report}"
    );
    assert!(report.contains("aligned"), "{report}");
}
