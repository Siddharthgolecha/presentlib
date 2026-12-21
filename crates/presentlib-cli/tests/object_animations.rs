use std::io::Read;
use std::process::Command;

use presentlib_ir::animation::{AnimationStep, MotionPath, PresetClass, preset_for, presets};
use presentlib_layout::{LayoutDeck, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn layout(source: &str) -> LayoutDeck {
    let deck = parse_deck_str(source, None).unwrap();
    layout_deck(&style_deck(&deck))
}

#[test]
fn shorthand_cascades_and_matches_lists_by_effect_name() {
    let deck = layout(
        r#"<deck><style>
          .card { animation: pptx-entrance-fade 350ms 100ms, pptx-emphasis-spin 450ms;
                  animation-trigger: on-click, after-previous }
          #one { animation-name:pptx-entrance-fade }
          #two { animation: pptx-emphasis-spin 500ms; animation-duration: 700ms }
        </style><slide>
          <p id="one" class="card">First</p><p id="two" class="card">Second</p>
          <p animate="appear" style="animation: none">Disabled</p>
        </slide></deck>"#,
    );
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    let clicks = &deck.slides[0].animations.clicks;
    assert_eq!(clicks.len(), 2);
    assert_eq!(clicks[0][0].authored.delay_ms, Some(100));
    assert_eq!(clicks[0][0].authored.duration_ms, Some(350));
    assert_eq!(clicks[1][0].authored.delay_ms, Some(0));
    assert_eq!(clicks[1][0].authored.duration_ms, Some(700));
}

#[test]
fn arc_and_diagonal_round_trip_in_uniform_css_pixels() {
    let d = "M 0 0 L 100 100 A 40 40 0 0 1 180 100 Z";
    let path = MotionPath::parse(d).unwrap();
    let native = path.native(960.0, 540.0);
    assert!(native.contains("L 0.0781250000 0.1388888889"), "{native}");
    let imported = MotionPath::from_native(&native, 960.0, 540.0).unwrap();
    let diagonal = imported.svg_pixels();
    assert!(
        diagonal.contains("L 100.0000000000 100.0000000080"),
        "{diagonal}"
    );
    assert!(
        diagonal.contains(" C ") && diagonal.ends_with('Z'),
        "{diagonal}"
    );

    let curve = MotionPath::parse("M 0 0 C 20 15 70 30 100 100").unwrap();
    let backward = curve.reversed().svg_pixels();
    assert!(
        backward.starts_with("M 100.0000000000 100.0000000000 C 70.0000000000 30.0000000000"),
        "{backward}"
    );
    assert_eq!(curve.reversed().reversed().svg_pixels(), curve.svg_pixels());
}

#[test]
fn interleaved_clicks_and_interactive_path_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/animations/harbor.html");
    let output = dir.path().join("deck.pptx");
    let program = env!("CARGO_BIN_EXE_presentlib");
    let result = Command::new(program)
        .arg("build")
        .arg(&source)
        .args(["--strict", "-o"])
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );

    let mut package = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
    let mut xml = String::new();
    package
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let effects: Vec<_> = doc
        .descendants()
        .filter_map(|node| {
            let preset = node.attribute("presetID")?;
            let shape = node
                .descendants()
                .find(|node| node.has_tag_name("spTgt"))?
                .attribute("spid")?;
            Some((preset, shape))
        })
        .collect();
    assert_eq!(effects.len(), 4);
    assert_eq!(effects[0].1, effects[2].1);
    assert_ne!(effects[0].1, effects[1].1);
    assert_eq!(effects[2].0, "8");

    xml.clear();
    package
        .by_name("ppt/slides/slide2.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_harbor_rehearsal_timing(&xml);

    let result = Command::new(program)
        .args(["verify", "--native", "--json"])
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    for slide in report["animations"].as_array().unwrap() {
        assert_eq!(slide["preserved"], true, "{slide}");
    }
}

fn assert_harbor_rehearsal_timing(xml: &str) {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let main = doc
        .descendants()
        .find(|node| node.attribute("nodeType") == Some("mainSeq"))
        .unwrap();
    let main_effects: Vec<_> = main
        .descendants()
        .filter(|node| node.attribute("presetClass").is_some())
        .collect();
    let [fade] = main_effects.as_slice() else {
        panic!("expected the berth note's fade on slide entry");
    };
    assert_eq!(fade.attribute("presetClass"), Some("entr"));
    assert_eq!(fade.attribute("presetID"), Some("10"));
    assert_eq!(fade.attribute("nodeType"), Some("withEffect"));
    assert!(
        fade.descendants()
            .any(|node| { node.has_tag_name("cond") && node.attribute("delay") == Some("600") })
    );
    assert!(
        main.descendants()
            .any(|node| node.attribute("evt") == Some("onBegin"))
    );
    let fade_target = fade
        .descendants()
        .find_map(|node| node.attribute("spid"))
        .unwrap();
    let note = doc
        .descendants()
        .find(|node| node.has_tag_name("cNvPr") && node.attribute("id") == Some(fade_target))
        .unwrap()
        .parent_element()
        .unwrap()
        .parent_element()
        .unwrap();
    assert!(note.descendants().any(|node| {
        node.has_tag_name("t")
            && node
                .text()
                .is_some_and(|text| text.contains("Confirm berth 2"))
    }));
    let interactive = doc
        .descendants()
        .find(|node| node.attribute("nodeType") == Some("interactiveSeq"))
        .unwrap();
    assert_eq!(interactive.attribute("fill"), Some("hold"));
    assert_eq!(interactive.attribute("restart"), Some("whenNotActive"));
    assert_eq!(interactive.attribute("evtFilter"), Some("cancelBubble"));
    assert_eq!(interactive.attribute("dur"), None);
    let end_sync = interactive
        .children()
        .find(|node| node.has_tag_name("endSync"))
        .unwrap();
    assert_eq!(end_sync.attribute("evt"), Some("end"));
    assert_eq!(end_sync.attribute("delay"), Some("0"));
    let return_value = end_sync.first_element_child().unwrap();
    assert!(return_value.has_tag_name("rtn"));
    assert_eq!(return_value.attribute("val"), Some("all"));

    let sequence = interactive.parent_element().unwrap();
    let condition_target = |parent: roxmltree::Node<'_, '_>, list| {
        let condition = parent
            .children()
            .find(|node| node.has_tag_name(list))
            .unwrap()
            .first_element_child()
            .unwrap();
        assert_eq!(condition.attribute("evt"), Some("onClick"));
        assert_eq!(condition.attribute("delay"), Some("0"));
        condition
            .descendants()
            .find(|node| node.has_tag_name("spTgt"))
            .unwrap()
            .attribute("spid")
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        condition_target(sequence, "nextCondLst"),
        condition_target(interactive, "stCondLst"),
    );
    assert!(
        interactive
            .descendants()
            .any(|node| node.has_tag_name("animMotion"))
    );
    assert_eq!(
        interactive
            .descendants()
            .filter_map(|node| node.attribute("presetClass"))
            .collect::<Vec<_>>(),
        ["path"]
    );
}

#[test]
fn shape_click_can_still_chain_effects_on_one_or_several_objects() {
    let source = r##"<deck><slide>
        <p id="go">Go</p>
        <p animate-sequence='[
          {"effect":"entrance-fade","trigger":"click(#go)","interactiveGroup":7},
          {"effect":"exit-fade","trigger":"after-previous"}
        ]'>First</p>
        <p animate-sequence='[
          {"effect":"entrance-fade","trigger":"with-previous","interactiveGroup":7}
        ]'>Second</p>
    </slide></deck>"##;
    let deck = layout(source);
    assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
    let timeline = &deck.slides[0].animations;
    assert!(timeline.entry.is_empty() && timeline.clicks.is_empty());
    let [interactive] = timeline.interactive.as_slice() else {
        panic!("expected one shape-click sequence");
    };
    assert_eq!(interactive.effects.len(), 3);
    assert_eq!(interactive.effects[0].target, interactive.effects[1].target);
    assert_ne!(interactive.effects[0].target, interactive.effects[2].target);

    let bytes = presentlib_pptx::render_pptx_bytes(&deck, None).unwrap();
    let mut package = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    package
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(!xml.contains("nodeType=\"mainSeq\""));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deck.html");
    std::fs::write(&path, source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["animations"][0]["preserved"], true, "{report}");
}

#[test]
fn captured_presets_and_directions_write_the_native_preset_ids() {
    use std::fmt::Write;

    let rows: Vec<_> = presets()
        .iter()
        .filter(|row| row.class != PresetClass::Media)
        .collect();
    assert!(rows.len() >= 298);
    let mut source = String::from("<deck>");
    for row in &rows {
        let mut step = AnimationStep::new(&row.name);
        step.direction.clone_from(&row.direction);
        step.option.clone_from(&row.option);
        assert!(std::ptr::eq(preset_for(&step).unwrap(), *row));
        let direction = row
            .direction
            .as_ref()
            .map_or_else(String::new, |direction| {
                format!("; animation-effect-direction: {direction}")
            });
        let option = row.option.as_ref().map_or_else(String::new, |option| {
            format!("; animation-effect-option: {option}")
        });
        write!(
            source,
            "<slide><p style=\"animation:pptx-{}{direction}{option}\">Native sample</p></slide>",
            row.name,
        )
        .unwrap();
    }
    source.push_str("</deck>");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("deck.html"), source).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .current_dir(dir.path())
        .args(["build", "deck.html", "--strict", "-o", "catalog.pptx"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut zip =
        zip::ZipArchive::new(std::fs::File::open(dir.path().join("catalog.pptx")).unwrap())
            .unwrap();
    for (index, row) in rows.into_iter().enumerate() {
        let mut xml = String::new();
        zip.by_name(&format!("ppt/slides/slide{}.xml", index + 1))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let effect = doc
            .descendants()
            .find(|n| n.attribute("presetID").is_some())
            .unwrap();
        assert_eq!(
            effect.attribute("presetClass"),
            Some(row.class.as_str()),
            "{}",
            row.name
        );
        assert_eq!(
            effect
                .attribute("presetID")
                .unwrap()
                .parse::<u32>()
                .unwrap(),
            row.id,
            "{}",
            row.name
        );
        assert_eq!(
            effect
                .attribute("presetSubtype")
                .unwrap()
                .parse::<u32>()
                .unwrap(),
            row.subtype,
            "{}",
            row.name
        );
    }
}

#[test]
fn native_round_trip_retains_stacked_controls_and_graphic_build() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    std::fs::write(
        &source,
        r##"<deck>
          <slide>
            <shape type="rect" width="120pt" height="55pt" fill="#334455" animate-sequence='[
              {"effect":"emphasis-spin","direction":"counterclockwise","options":{"amount":90}},
              {"effect":"emphasis-grow-shrink","direction":"horizontal","options":{"amount":125}},
              {"effect":"emphasis-transparency","options":{"amount":25}}
            ]'>Set controls</shape>
            <chart type="column" width="260pt" height="180pt" categories="Early,Late"
              style="animation:pptx-entrance-fade; animation-build:series">
              <series name="Inbound" values="4,5"/><series name="Outbound" values="6,7"/>
            </chart>
          </slide>
          <slide>
            <smartart type="org-chart" width="320pt" height="180pt" animate-sequence='[
              {"effect":"entrance-fade","build":"one-by-one"},
              {"effect":"entrance-fade","build":"level"},
              {"effect":"entrance-fade","build":"level-one-by-one"},
              {"effect":"entrance-fade","build":"branch"}
            ]'>
              <item title="Dispatch"><item title="West"/><item title="East"/></item>
            </smartart>
          </slide>
          <slide>
            <p style="animation:pptx-entrance-wheel; animation-effect-option:8-spokes">Wheel</p>
          </slide>
          <slide>
            <p style="animation:pptx-emphasis-spin; animation-effect-direction:counterclockwise;
              animation-effect-option:quarter-spin">Rotate</p>
            <p style="animation:pptx-emphasis-grow-shrink; animation-effect-direction:vertical;
              animation-effect-option:tiny">Scale</p>
          </slide>
        </deck>"##,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--json", "--output"])
        .arg(dir.path().join("verify"))
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let slides = report["animations"].as_array().unwrap();
    assert_eq!(slides.len(), 4, "{report}");
    // Slide 1: three shape effects, then the chart's background and one effect per series.
    for (slide, count) in slides.iter().zip([6, 4, 1, 2]) {
        assert_eq!(slide["effect_count"], count, "{slide}");
        assert_eq!(slide["preserved"], true, "{slide}");
    }

    let mut package =
        zip::ZipArchive::new(std::fs::File::open(dir.path().join("verify/deck.pptx")).unwrap())
            .unwrap();
    let mut slide = String::new();
    package
        .by_name("ppt/slides/slide2.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    let builds: Vec<_> = doc
        .descendants()
        .filter(|node| node.has_tag_name("bldDgm"))
        .map(|node| (node.tag_name().namespace(), node.attribute("bld")))
        .collect();
    let drawing = Some("http://schemas.openxmlformats.org/drawingml/2006/main");
    let presentation = Some("http://schemas.openxmlformats.org/presentationml/2006/main");
    assert_eq!(
        builds,
        [
            (drawing, Some("one")),
            (drawing, Some("lvlAtOnce")),
            (drawing, Some("lvlOne")),
            (presentation, Some("depthByBranch"))
        ]
    );
    let mut slide = String::new();
    package
        .by_name("ppt/slides/slide3.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    assert!(
        doc.descendants()
            .any(|node| node.attribute("filter") == Some("wheel(8)"))
    );
    let mut slide = String::new();
    package
        .by_name("ppt/slides/slide4.xml")
        .unwrap()
        .read_to_string(&mut slide)
        .unwrap();
    let doc = roxmltree::Document::parse(&slide).unwrap();
    assert!(
        doc.descendants()
            .any(|node| node.attribute("by") == Some("-5400000"))
    );
    assert!(doc.descendants().any(|node| {
        node.has_tag_name("by")
            && node.attribute("x") == Some("100000")
            && node.attribute("y") == Some("25000")
    }));
}

#[test]
fn native_text_builds_share_a_group_and_preserve_click_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("text.html");
    std::fs::write(
        &source,
        r##"<deck>
          <slide><ol style="background: #cde; animation:pptx-entrance-fade">
            <li>Board</li><li>Depart</li>
          </ol></slide>
          <slide><ol style="background: #cde; animation:pptx-entrance-fade; animation-build:all-at-once">
            <li>Board</li><li>Depart</li>
          </ol></slide>
          <slide><ol style="background: #cde; animation:pptx-entrance-fade; animation-build:paragraph">
            <li>Board</li><li>Depart</li>
          </ol></slide>
        </deck>"##,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--json", "--output"])
        .arg(dir.path().join("verify"))
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    let slides = report["animations"].as_array().unwrap();
    for (slide, count) in slides.iter().zip([1, 3, 3]) {
        assert_eq!(slide["effect_count"], count, "{slide}");
        assert_eq!(slide["preserved"], true, "{slide}");
    }

    let mut package =
        zip::ZipArchive::new(std::fs::File::open(dir.path().join("verify/text.pptx")).unwrap())
            .unwrap();
    for (index, build, next) in [(2, "allAtOnce", "withEffect"), (3, "p", "clickEffect")] {
        let mut xml = String::new();
        package
            .by_name(&format!("ppt/slides/slide{index}.xml"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let mut builds = doc.descendants().filter(|node| node.has_tag_name("bldP"));
        let entry = builds.next().unwrap();
        assert!(builds.next().is_none());
        assert_eq!(entry.attribute("build"), Some(build));
        assert_eq!(entry.attribute("animBg"), Some("1"));
        let effects: Vec<_> = doc
            .descendants()
            .filter(|node| node.attribute("presetID").is_some())
            .collect();
        assert!(
            effects
                .iter()
                .all(|effect| effect.attribute("grpId") == entry.attribute("grpId"))
        );
        assert!(effects[0].descendants().any(|node| node.has_tag_name("bg")));
        let triggers: Vec<_> = effects
            .iter()
            .map(|effect| effect.attribute("nodeType"))
            .collect();
        assert_eq!(triggers, [Some("clickEffect"), Some(next), Some(next)]);
    }
}
