use std::io::Read;
use std::path::Path;
use std::process::Command;

use presentlib_decompile::slide_transition;
use presentlib_ir::transition::{MORPH_NS, OFFICE_2010_NS, PRESENTATION_NS};
use presentlib_ir::{
    Transition, TransitionDirection, TransitionKind, TransitionOption, TransitionSpeed,
};
use presentlib_parse::parse_deck_str;
use serde::Deserialize;
use serde_json::Value;

fn parse_part(xml: &str) -> (Option<Transition>, presentlib_ir::SlideAdvance) {
    slide_transition(xml).unwrap()
}

fn authored_settings(kind: &str, option: Option<&str>, direction: Option<&str>) -> String {
    let option = option
        .map(|value| format!(" transition-option=\"{value}\""))
        .unwrap_or_default();
    let direction = direction
        .map(|value| format!(" transition-dir=\"{value}\""))
        .unwrap_or_default();
    format!(r#"transition="{kind}"{option}{direction}"#)
}

fn author(kind: &str, option: Option<&str>, direction: Option<&str>) -> String {
    let settings = authored_settings(kind, option, direction);
    format!(
        r#"<slide {settings} transition-duration="0.857s"><h1 morph-id="title">Review</h1></slide>"#
    )
}

#[test]
fn office_authored_transition_options_decode() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/powerpoint-mac-transitions.json")).unwrap();
    for record in fixture["effects"].as_array().unwrap() {
        let src = record["author"].as_str().unwrap();
        let mut fields = src.split('/');
        let kind = TransitionKind::from_author(fields.next().unwrap()).unwrap();
        let option = fields.next().and_then(TransitionOption::parse);
        let direction = fields.next().and_then(TransitionDirection::parse);
        let expected = Transition {
            kind,
            option,
            direction,
            duration_ms: 857,
            speed: None,
        }
        .resolved();
        let namespace = record["namespace"].as_str().unwrap();
        let element = record["element"].as_str().unwrap();
        let attrs: String = record["attributes"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| format!(" {key}=\"{}\"", value.as_str().unwrap()))
            .collect();
        let xml = format!(
            r#"<s:sld xmlns:s="{PRESENTATION_NS}" xmlns:x="{namespace}" xmlns:duration="{OFFICE_2010_NS}"><s:transition duration:dur="857"><x:{element}{attrs}/></s:transition></s:sld>"#
        );
        assert_eq!(parse_part(&xml).0, Some(expected), "{src}");
    }
}

#[derive(Deserialize)]
struct Gallery {
    effects: Vec<GallerySample>,
}

#[derive(Deserialize)]
struct GallerySample {
    gallery: String,
    menu_option: Option<String>,
    author: String,
    duration_ms: u32,
    legacy_speed: Option<String>,
    namespace: String,
    element: String,
    attributes: std::collections::BTreeMap<String, String>,
}

impl GallerySample {
    fn settings(&self) -> (&str, Option<&str>, Option<&str>) {
        let mut fields = self.author.split('/');
        let kind = fields.next().unwrap();
        let option = fields.next().filter(|value| !value.is_empty());
        (kind, option, fields.next())
    }
}

fn mac_gallery() -> Gallery {
    serde_json::from_str(include_str!("fixtures/powerpoint-mac-gallery.json")).unwrap()
}

#[test]
fn mac_gallery_options_decode_with_their_saved_timing() {
    let gallery = mac_gallery();
    assert_eq!(gallery.effects.len(), 185);
    assert_eq!(
        gallery
            .effects
            .iter()
            .filter(|row| row.menu_option.is_none())
            .count(),
        48
    );
    for row in gallery.effects {
        let attrs: String = row
            .attributes
            .iter()
            .map(|(key, value)| format!(" {key}=\"{value}\""))
            .collect();
        let (timing, speed) = match row.legacy_speed.as_deref() {
            None => (format!("duration:dur=\"{}\"", row.duration_ms), None),
            Some("default") => (String::new(), Some(TransitionSpeed::Fast)),
            Some(token) => {
                let speed = TransitionSpeed::ALL
                    .iter()
                    .find(|speed| speed.xml() == token)
                    .unwrap();
                (format!("spd=\"{token}\""), Some(*speed))
            }
        };
        let xml = format!(
            r#"<s:sld xmlns:s="{PRESENTATION_NS}" xmlns:x="{}" xmlns:duration="{OFFICE_2010_NS}"><s:transition {timing}><x:{}{attrs}/></s:transition></s:sld>"#,
            row.namespace, row.element,
        );
        let (kind, option, direction) = row.settings();
        let expected = Transition {
            kind: TransitionKind::parse(kind).unwrap(),
            option: option.map(|value| TransitionOption::parse(value).unwrap()),
            direction: direction.map(|value| TransitionDirection::parse(value).unwrap()),
            duration_ms: row.duration_ms,
            speed,
        };
        assert_eq!(
            parse_part(&xml).0,
            Some(expected),
            "{} {:?}",
            row.gallery,
            row.menu_option
        );
    }
}

#[test]
fn authored_defaults_use_gallery_timings_and_preserve_legacy_timings() {
    let gallery = mac_gallery();
    let mut html = String::from("<deck>");
    for row in &gallery.effects {
        let (kind, option, direction) = row.settings();
        let settings = authored_settings(
            if kind == "strips" { "wipe" } else { kind },
            option,
            direction,
        );
        html.push_str(&format!(r#"<slide {settings}><h1>Review</h1></slide>"#));
    }
    html.push_str("</deck>");
    let deck = parse_deck_str(&html, None).unwrap();
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    for (row, slide) in gallery.effects.iter().zip(&deck.slides) {
        let (kind, option, direction) = row.settings();
        let legacy = matches!(
            kind,
            "fade" | "push" | "wipe" | "cut" | "zoom" | "morph" | "split" | "reveal" | "cover"
        );
        let actual = slide.transition.unwrap().resolved();
        assert_eq!(actual.kind.name(), kind, "{}", row.author);
        assert_eq!(
            actual.option.map(TransitionOption::name),
            option,
            "{}",
            row.author
        );
        assert_eq!(
            actual.direction.map(TransitionDirection::name),
            direction,
            "{}",
            row.author
        );
        assert_eq!(
            actual.duration_ms,
            if legacy { 500 } else { row.duration_ms },
            "{}",
            row.author
        );
    }

    for (source, expected) in [
        ("<slide transition=\"pan\"></slide>", "pan//up"),
        ("<slide transition=\"vortex\"></slide>", "vortex//right"),
        ("<slide transition=\"blinds\"></slide>", "blinds/vertical"),
        (
            "<slide transition=\"random-bars\"></slide>",
            "random-bars/vertical",
        ),
        (
            "<slide transition=\"glitter\"></slide>",
            "glitter/hexagon/left",
        ),
        (
            "<slide transition=\"page-curl\"></slide>",
            "page-curl/double/left",
        ),
    ] {
        let row = gallery
            .effects
            .iter()
            .find(|row| row.author == expected && row.menu_option.is_none())
            .unwrap();
        let deck = parse_deck_str(&format!("<deck>{source}</deck>"), None).unwrap();
        let actual = deck.slides[0].transition.unwrap().resolved();
        let (kind, option, direction) = row.settings();
        assert_eq!(actual.kind.name(), kind, "{source}");
        assert_eq!(
            actual.option.map(TransitionOption::name),
            option,
            "{source}"
        );
        assert_eq!(
            actual.direction.map(TransitionDirection::name),
            direction,
            "{source}"
        );
        assert_eq!(actual.duration_ms, row.duration_ms, "{source}");
    }
}

#[test]
fn compatibility_skips_unknown_requires_and_preserves_speed_only_timing() {
    let xml = format!(
        r#"<p:sld xmlns:p="{PRESENTATION_NS}" xmlns:m="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:known="{MORPH_NS}" xmlns:unknown="urn:future">
    <m:AlternateContent><m:Choice Requires="unknown"><p:transition><p:fade/></p:transition></m:Choice>
    <m:Choice Requires="known"><p:transition advTm="0" advClick="false" spd="slow"><known:morph option="byWord"/></p:transition></m:Choice>
    <m:Fallback><p:transition><p:fade/></p:transition></m:Fallback></m:AlternateContent></p:sld>"#
    );
    let (effect, advance) = parse_part(&xml);
    let effect = effect.unwrap();
    assert_eq!(effect.kind, TransitionKind::Morph);
    assert_eq!(effect.option, Some(TransitionOption::Words));
    assert_eq!(effect.speed, Some(TransitionSpeed::Slow));
    assert_eq!(advance.after_ms, Some(0));
    assert!(!advance.on_click);
}

#[test]
fn xml_defaults_follow_the_standard_independent_of_authoring_defaults() {
    for (effect, option) in [
        ("wheel", TransitionOption::FourSpokes),
        ("zoom", TransitionOption::Out),
    ] {
        let xml = format!(
            r#"<p:sld xmlns:p="{PRESENTATION_NS}"><p:transition><p:{effect}/></p:transition></p:sld>"#
        );
        let (transition, advance) = parse_part(&xml);
        let transition = transition.unwrap();
        assert_eq!(transition.option, Some(option));
        assert_eq!(transition.speed, Some(TransitionSpeed::Fast));
        assert!(advance.is_default());
    }
}

fn command(args: &[&str], directory: &Path) -> std::process::Output {
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .current_dir(directory)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result
}

#[test]
fn horizontal_options_use_the_presentationml_orientation_token() {
    let cases = [
        (
            "split",
            "horizontal-out",
            "split",
            "orient",
            PRESENTATION_NS,
        ),
        ("blinds", "horizontal", "blinds", "dir", PRESENTATION_NS),
        (
            "checkerboard",
            "horizontal",
            "checker",
            "dir",
            PRESENTATION_NS,
        ),
        ("comb", "horizontal", "comb", "dir", PRESENTATION_NS),
        (
            "random-bars",
            "horizontal",
            "randomBar",
            "dir",
            PRESENTATION_NS,
        ),
        ("doors", "horizontal", "doors", "dir", OFFICE_2010_NS),
        ("window", "horizontal", "window", "dir", OFFICE_2010_NS),
    ];
    let tmp = tempfile::tempdir().unwrap();
    let mut html = String::from("<deck>");
    for (kind, option, _, _, _) in cases {
        html.push_str(&author(kind, Some(option), None));
    }
    html.push_str("</deck>");
    std::fs::write(tmp.path().join("deck.html"), html).unwrap();
    command(
        &["build", "deck.html", "--strict", "-o", "deck.pptx"],
        tmp.path(),
    );

    let file = std::fs::File::open(tmp.path().join("deck.pptx")).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    for (index, (effect, _, element, attr, namespace)) in cases.into_iter().enumerate() {
        let mut xml = String::new();
        zip.by_name(&format!("ppt/slides/slide{}.xml", index + 1))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let document = roxmltree::Document::parse(&xml).unwrap();
        let matches: Vec<_> = document
            .descendants()
            .filter(|node| node.has_tag_name((namespace, element)))
            .map(|node| node.attribute(attr))
            .collect();
        let expected = if namespace == PRESENTATION_NS { 2 } else { 1 };
        assert_eq!(matches, vec![Some("horz"); expected], "{effect}");
    }
}

#[test]
fn catalog_roundtrips_every_effect_option_and_direction() {
    let tmp = tempfile::tempdir().unwrap();
    let mut html = String::from(
        r#"<deck transition="push" transition-direction="down" advance-after="1.234s" advance-on-click="false">
        <slide transition="none"><h1>Timing only</h1></slide>
        <slide transition-duration="812ms" advance-after="none" advance-on-click="true"><h1>Inherited effect</h1></slide>"#,
    );
    let mut cases = 0;
    for kind in TransitionKind::ALL {
        let spec = kind.spec();
        let options: Vec<_> = if spec.options.is_empty() {
            vec![None]
        } else {
            spec.options
                .iter()
                .map(|(option, _)| Some(option.name()))
                .collect()
        };
        let directions: Vec<_> = if spec.directions.is_empty() {
            vec![None]
        } else {
            spec.directions
                .iter()
                .map(|direction| Some(direction.name()))
                .collect()
        };
        for option in &options {
            for direction in &directions {
                html.push_str(&author(kind.name(), *option, *direction));
                cases += 1;
            }
        }
    }
    html.push_str("</deck>");
    std::fs::write(tmp.path().join("deck.html"), html).unwrap();
    let verification = command(
        &[
            "verify",
            "deck.html",
            "--native",
            "--json",
            "--output",
            "verify",
        ],
        tmp.path(),
    );
    let report: Value = serde_json::from_slice(&verification.stdout).unwrap();
    assert!(report["rebuild_error"].is_null(), "{report:#}");
    assert!(report["lost"].as_object().unwrap().is_empty(), "{report:#}");
    assert!(
        report["authoring_diagnostics"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{report:#}"
    );
    assert!(cases > TransitionKind::ALL.len());
    let playback = report["transitions"].as_array().unwrap();
    assert_eq!(playback.len(), cases + 2);
    assert!(playback.iter().all(|row| row["preserved"] == true));
    let file = std::fs::File::open(tmp.path().join("verify/deck.pptx")).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    let mut slide = |i| {
        let mut part = String::new();
        zip.by_name(&format!("ppt/slides/slide{i}.xml"))
            .unwrap()
            .read_to_string(&mut part)
            .unwrap();
        part
    };
    let (effect, advance) = parse_part(&slide(1));
    assert!(effect.is_none());
    assert_eq!(advance.after_ms, Some(1234));
    assert!(!advance.on_click);
    let (effect, advance) = parse_part(&slide(2));
    let effect = effect.unwrap();
    assert_eq!(effect.direction, Some(TransitionDirection::Down));
    assert_eq!(effect.duration_ms, 812);
    assert!(advance.is_default());
    assert!(slide(3).contains(r#"name="!!title""#));
}
