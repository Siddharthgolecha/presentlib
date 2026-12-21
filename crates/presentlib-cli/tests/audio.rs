use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

fn run(args: &[&str], dir: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}: {stderr}");
    stderr.into_owned()
}

fn slide_parts(path: &Path, index: usize) -> (String, String) {
    let mut package = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let mut slide = String::new();
    package
        .by_name(&format!("ppt/slides/slide{index}.xml"))
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let mut rels = String::new();
    package
        .by_name(&format!("ppt/slides/_rels/slide{index}.xml.rels"))
        .unwrap()
        .read_to_string(&mut rels)
        .unwrap();
    (slide, rels)
}

#[test]
fn css_and_deck_scripts_export_and_round_trip_audio() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/animations/audio");
    for name in [
        "deck.html",
        "scripted.html",
        "styles.css",
        "gate.wav",
        "boarding.wav",
        "harbor-loop.mp3",
    ] {
        fs::copy(fixture.join(name), dir.join(name)).unwrap();
    }
    run(&["build", "deck.html", "--strict", "-o", "css.pptx"], dir);
    run(
        &["build", "scripted.html", "--strict", "-o", "js.pptx"],
        dir,
    );
    for index in 1..=3 {
        assert_eq!(
            slide_parts(&dir.join("css.pptx"), index),
            slide_parts(&dir.join("js.pptx"), index),
        );
    }

    let (first, rels) = slide_parts(&dir.join("css.pptx"), 1);
    assert!(first.contains("numSld=\"2\" showWhenStopped=\"0\""));
    assert!(first.contains("repeatCount=\"indefinite\""));
    assert!(first.contains("cmd=\"playFrom(0.0)\""));
    assert!(first.contains("<p:cond delay=\"650\""));
    assert!(first.contains("<p:sndTgt r:embed="));
    assert!(rels.contains(".mp3"));
    assert!(rels.contains(".wav"));

    let (second, _) = slide_parts(&dir.join("css.pptx"), 2);
    assert_eq!(second.matches("<p:sndAc>").count(), 2);
    assert_eq!(second.matches("<p:snd r:embed=").count(), 2);
    let (last, _) = slide_parts(&dir.join("css.pptx"), 3);
    assert!(!last.contains("<p:audio>"));

    run(
        &["decompile", "css.pptx", "--exact", "-o", "extracted"],
        dir,
    );
    let extracted = dir.join("extracted");
    let source = fs::read_to_string(extracted.join("deck.html")).unwrap();
    assert!(source.contains("background-audio-slides=\"2\""));
    assert!(source.contains("background-audio-loop=\"true\""));
    assert!(source.contains("transition-sound=\"assets/"));
    assert!(source.contains("&quot;sound&quot;:&quot;assets/"));
    run(
        &["build", "deck.html", "--strict", "-o", "round-trip.pptx"],
        &extracted,
    );
    let (first, _) = slide_parts(&extracted.join("round-trip.pptx"), 1);
    let (second, _) = slide_parts(&extracted.join("round-trip.pptx"), 2);
    assert!(first.contains("numSld=\"2\"") && first.contains("<p:sndTgt r:embed="));
    assert_eq!(second.matches("<p:snd r:embed=").count(), 2);
}

#[test]
fn validates_ranges_and_deduplicates_independent_cues() {
    let folder = tempfile::tempdir().unwrap();
    let dir = folder.path();
    fs::write(
        dir.join("tone.wav"),
        include_bytes!("../../../examples/animations/test-tone.wav"),
    )
    .unwrap();
    fs::write(dir.join("deck.html"), r#"<deck>
      <slide background-audio="never.mp3" background-audio-slides="4" transition-sound="tone.wav">
        <p style='animation: pptx-entrance-appear, pptx-emphasis-spin; animation-sound: url("tone.wav"), none'>One cue</p>
      </slide>
      <slide background-audio="tone.wav" background-audio-slides="end" transition-sound="absent.wav"><p>Music only</p></slide>
    </deck>"#).unwrap();
    let diagnostics = run(&["build", "deck.html", "-o", "deck.pptx"], dir);
    assert!(
        diagnostics.contains("exceeds the 2 slides remaining"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("missing-asset") && diagnostics.contains("absent.wav"),
        "{diagnostics}"
    );
    let file = dir.join("deck.pptx");
    let (first, _) = slide_parts(&file, 1);
    assert!(first.contains("<p:transition>"));
    assert_eq!(first.matches("<p:sndTgt r:embed=").count(), 1);
    assert_eq!(first.matches("<p:snd r:embed=").count(), 1);
    assert!(!first.contains("numSld="));
    let (second, _) = slide_parts(&file, 2);
    assert!(second.contains("numSld=\"1\""));
    let pkg = zip::ZipArchive::new(fs::File::open(&file).unwrap()).unwrap();
    assert_eq!(
        pkg.file_names()
            .filter_map(Result::ok)
            .filter(|name| name.ends_with(".wav"))
            .count(),
        1
    );
}

#[test]
fn native_report_checks_effect_transition_and_background_audio() {
    let temp = tempfile::tempdir().unwrap();
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/animations/audio/deck.html");
    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--json"])
        .arg(fixture)
        .current_dir(temp.path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let audio = report["audio"].as_array().unwrap();
    assert_eq!(audio.len(), 2);
    assert_eq!(audio[0]["emitted"][0]["kind"], "animation");
    assert_eq!(audio[0]["emitted"][1]["kind"], "background");
    assert_eq!(audio[0]["emitted"][1]["slides"], 2);
    assert_eq!(audio[0]["emitted"][1]["looping"], true);
    assert_eq!(audio[1]["emitted"].as_array().unwrap().len(), 1);
    assert_eq!(audio[1]["emitted"][0]["kind"], "transition");
    assert!(audio.iter().all(|slide| slide["preserved"] == true));
    assert_eq!(report["animations"][0]["preserved"], true);
}

#[test]
fn missing_css_audio_points_to_the_winning_declaration() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(
        dir.join("deck.html"),
        r#"<deck>
      <link rel="stylesheet" href="sound.css">
      <slide background-audio="losing.mp3"><p>Audio</p></slide>
    </deck>"#,
    )
    .unwrap();
    fs::write(
        dir.join("sound.css"),
        r#"slide {
  /* A non-ASCII comment: café */
  background-audio: url("winning.mp3") !important;
}
p {
  animation: pptx-entrance-appear;
  animation-sound: url("cue.wav");
}
"#,
    )
    .unwrap();
    let diagnostics = run(&["build", "deck.html", "-o", "deck.pptx"], dir);
    assert!(
        diagnostics.contains("(3:3)") && diagnostics.contains("winning.mp3"),
        "{diagnostics}"
    );
    assert!(
        diagnostics.contains("(7:3)") && diagnostics.contains("cue.wav"),
        "{diagnostics}"
    );
    assert!(diagnostics.contains("sound.css"));
    assert!(!diagnostics.contains("losing.mp3"));
}
