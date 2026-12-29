//! The template inheritance contract, measured on the two-master fixture in
//! `test-support/templates/` (see CONTRACT.md there). Each test is one cell of the matrix that
//! can run without PowerPoint. Cells that today's compiler gets wrong are `#[ignore]`d with the
//! plan step that fixes them, so `cargo test -- --ignored` lists what is still open.

use std::collections::HashSet;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_file_with_template;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use zip::ZipArchive;

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-support/templates")
}

/// The probe deck built against `fixture-rev{rev}.potx`.
fn build_probe(rev: u8) -> Vec<u8> {
    let dir = fixture_dir();
    let template = dir.join(format!("fixture-rev{rev}.potx"));
    let deck = parse_deck_file_with_template(&dir.join("probe.html"), Some(&template))
        .expect("probe deck parses");
    render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).expect("probe deck renders")
}

fn part(pptx: &[u8], name: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(pptx)).expect("valid pptx zip");
    let mut file = zip.by_name(name).expect("part exists");
    let mut xml = String::new();
    file.read_to_string(&mut xml).expect("utf-8 xml");
    xml
}

#[test]
fn charts_and_subtle_text_follow_the_selected_template_theme() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("probe.html");
    std::fs::write(&path, r#"<deck><slide>
      <p style="color: subtle">Less emphasis</p>
      <chart kind="column" categories="A,B" title="Native chart" show-values width="300pt" height="200pt">
        <series values="3,5" label-color="text" />
      </chart>
      <chart kind="waterfall" title="Native waterfall" width="300pt" height="200pt"><item label="A" value="3" /></chart>
    </slide></deck>"#).unwrap();
    let deck = parse_deck_file_with_template(&path, Some(&fixture_dir().join("fixture-rev1.potx")))
        .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let bytes = render_pptx_bytes(&layout, None).unwrap();
    let slide = part(&bytes, "ppt/slides/slide1.xml");
    let document = roxmltree::Document::parse(&slide).unwrap();
    let run = document
        .descendants()
        .find(|node| node.has_tag_name("t") && node.text() == Some("Less emphasis"))
        .unwrap()
        .parent()
        .unwrap();
    assert!(
        run.descendants().any(|node| node.has_tag_name("schemeClr")
            && node.attribute("val") == Some("tx1")
            && node.children().any(
                |alpha| alpha.has_tag_name("alpha") && alpha.attribute("val") == Some("62000")
            )),
        "{slide}"
    );
    let chart = part(&bytes, "ppt/charts/chart1.xml");
    let document = roxmltree::Document::parse(&chart).unwrap();
    let labels = document
        .descendants()
        .find(|node| node.has_tag_name("dLbls"))
        .unwrap();
    assert!(
        labels
            .descendants()
            .any(|node| node.has_tag_name("latin") && node.attribute("typeface") == Some("+mn-lt")),
        "{chart}"
    );
    assert!(part(&bytes, "ppt/charts/style2.xml").contains("typeface=\"+mn-lt\""));
    let report = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--template"])
        .arg(fixture_dir().join("fixture-rev1.potx"))
        .args(["-o"])
        .arg(dir.path().join("verify"))
        .arg(path)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&report.stdout);
    assert!(
        report
            .lines()
            .any(|line| line.contains("data label color=") && line.ends_with("1 / 1 / 0")),
        "{report}"
    );
}

/// Every `id="…"` of the given element name in `xml`.
fn ids_of(xml: &str, element: &str) -> Vec<u64> {
    xml.split(&format!("<{element} "))
        .skip(1)
        .filter_map(|rest| {
            let tag = rest.split('>').next()?;
            let value = tag
                .split(" id=\"")
                .nth(1)
                .or_else(|| tag.strip_prefix("id=\""))?;
            value.split('"').next()?.parse().ok()
        })
        .collect()
}

/// The `<p:sp>` holding `text` on slide `n`.
fn shape_with_text(pptx: &[u8], n: usize, text: &str) -> String {
    let xml = part(pptx, &format!("ppt/slides/slide{n}.xml"));
    xml.split("<p:sp>")
        .find(|shape| shape.contains(text))
        .unwrap_or_else(|| panic!("slide {n} has a shape with {text:?}"))
        .to_string()
}

#[test]
fn master_ids_avoid_the_template_layout_ids() {
    // Before the fix, the second master took id 2^31 + 1, the id of the first master's first
    // layout, and PowerPoint repaired the file on open.
    let pptx = build_probe(1);
    let masters = ids_of(&part(&pptx, "ppt/presentation.xml"), "p:sldMasterId");
    assert_eq!(masters.len(), 2);
    let mut seen = HashSet::new();
    for master in 1..=2 {
        let xml = part(&pptx, &format!("ppt/slideMasters/slideMaster{master}.xml"));
        for id in ids_of(&xml, "p:sldLayoutId") {
            assert!(seen.insert(id), "layout id {id} repeats");
        }
    }
    for id in masters {
        assert!(id >= 2_147_483_648);
        assert!(
            seen.insert(id),
            "master id {id} collides with a layout or master id"
        );
    }
}

#[test]
fn inherited_title_writes_no_size_and_follows_the_template() {
    // Class A: rebuilt on rev 2 (32 pt) and in PowerPoint after a master edit, the title follows.
    for rev in [1, 2] {
        let title = shape_with_text(&build_probe(rev), 1, "Inherited title");
        assert!(title.contains(r#"<p:ph type="title"/>"#));
        assert!(
            !title.contains(" sz=\""),
            "rev {rev}: inherited title writes a size"
        );
        assert!(
            !title.contains("<a:xfrm"),
            "rev {rev}: inherited title writes a frame"
        );
    }
}

#[test]
fn explicit_title_size_equal_to_the_layout_is_kept() {
    // Class B: `font-size: 28pt` on the 28 pt layout must be written, so that a master edit to
    // 32 pt in PowerPoint leaves it at 28 pt. Today it is dropped on rev 1.
    let title = shape_with_text(&build_probe(1), 2, "Explicit 28 pt title");
    assert!(
        title.contains(r#"sz="2800""#),
        "explicit 28 pt was not written"
    );
}

#[test]
fn literal_font_equal_to_the_theme_font_is_kept() {
    let title = shape_with_text(&build_probe(1), 4, "Literal Arial title");
    assert!(
        title.contains(r#"typeface="Arial""#),
        "literal Arial was not written"
    );
}

#[test]
fn title_override_is_written() {
    let title = shape_with_text(&build_probe(1), 3, "Overridden 36 pt title");
    assert!(title.contains(r#"sz="3600""#));
}

#[test]
fn token_colours_are_theme_references() {
    // accent3 and dk2 are the same colour in rev 1; only a scheme reference keeps them apart
    // when the theme changes. `dk2` names the theme slot itself, so it stays `dk2`; the
    // `background` token is `bg1`, which goes through the master's colour map.
    let xml = part(&build_probe(1), "ppt/slides/slide5.xml");
    for (text, slot) in [
        ("accent1 token", "accent1"),
        ("accent3 token", "accent3"),
        ("dk2 token", "dk2"),
    ] {
        // The box is drawn as its own shape, just before the shape that holds its text.
        let mut shapes = xml.split(text).next().unwrap().rsplit("<p:sp>");
        let (label, fill) = (shapes.next().unwrap(), shapes.next().unwrap());
        assert!(
            fill.contains(&format!(r#"<a:schemeClr val="{slot}""#)),
            "{text}: not written as schemeClr {slot}"
        );
        let run = label.rsplit("<a:r>").next().unwrap();
        assert!(
            run.contains(r#"<a:schemeClr val="bg1""#),
            "{text}: text in the `background` token is not written as schemeClr bg1"
        );
    }
}

#[test]
fn hex_colour_stays_literal() {
    let xml = part(&build_probe(1), "ppt/slides/slide5.xml");
    assert!(xml.contains(r#"<a:srgbClr val="C0392B""#));
}

#[test]
fn presentation_keeps_the_template_default_text_style() {
    // Footer text takes its 11 pt only from defaultTextStyle; without it PowerPoint uses 18 pt.
    let xml = part(&build_probe(1), "ppt/presentation.xml");
    assert!(xml.contains("<p:defaultTextStyle>"));
    assert!(xml.contains(r#"sz="1100""#));
}

#[test]
fn dark_layout_named_by_zip_path_links_the_dark_master() {
    let pptx = build_probe(1);
    let rels = part(&pptx, "ppt/slides/_rels/slide8.xml.rels");
    assert!(rels.contains("slideLayout8.xml"));
    let layout_rels = part(&pptx, "ppt/slideLayouts/_rels/slideLayout8.xml.rels");
    assert!(layout_rels.contains("slideMaster2.xml"));
}

#[test]
fn decompile_keeps_body_text_in_a_master_framed_content_placeholder() {
    // `Title and Content` has an untyped `idx="1"` slot with no frame of its own; the frame comes
    // from the master's body placeholder, as in PowerPoint. Decompile used to drop the bound list
    // ("placeholder binding omitted (idx:1): shape could not be recovered") and its text.
    let project = presentlib_decompile::decompile_pptx_bytes(
        &build_probe(1),
        &presentlib_decompile::DecompileOptions::default(),
    )
    .expect("probe decompiles");
    let html = &project.files.deck_html;
    assert!(
        html.contains("Body text inherits the layout's body style"),
        "body text was dropped"
    );
    assert!(
        project.report.warnings.is_empty(),
        "{:?}",
        project.report.warnings
    );
}

/// The automatic-binding probe (`probe-auto.html`) built against rev 1.
fn build_auto_probe() -> Vec<u8> {
    let dir = fixture_dir();
    let template = dir.join("fixture-rev1.potx");
    let deck = parse_deck_file_with_template(&dir.join("probe-auto.html"), Some(&template))
        .expect("probe deck parses");
    render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).expect("probe deck renders")
}

/// The `y` offset, in points, of the first `<p:sp>` on `slide` whose XML contains `marker`.
fn shape_y_pt(pptx: &[u8], slide: usize, marker: &str) -> i64 {
    let xml = part(pptx, &format!("ppt/slides/slide{slide}.xml"));
    let shape = xml
        .split("<p:sp>")
        .find(|shape| shape.contains(marker))
        .unwrap_or_else(|| panic!("slide {slide} has a shape with {marker:?}"));
    let y: i64 = shape
        .split("<a:off ")
        .nth(1)
        .and_then(|rest| rest.split("y=\"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .and_then(|value| value.parse().ok())
        .expect("shape has an offset");
    y / 12_700
}

fn placeholder_of(pptx: &[u8], slide: usize, text: &str) -> Option<String> {
    let shape = shape_with_text(pptx, slide, text);
    let ph = shape.split("<p:ph").nth(1)?;
    Some(ph.split("/>").next()?.trim().to_owned())
}

#[test]
fn auto_binding_fills_title_subtitle_and_content_slots() {
    let pptx = build_auto_probe();
    assert_eq!(
        placeholder_of(&pptx, 1, "Automatic cover title").as_deref(),
        Some(r#"type="ctrTitle""#)
    );
    assert_eq!(
        placeholder_of(&pptx, 1, "Automatic subtitle").as_deref(),
        Some(r#"type="subTitle" idx="1""#)
    );
    assert_eq!(
        placeholder_of(&pptx, 2, "Automatic slide title").as_deref(),
        Some(r#"type="title""#)
    );
    assert_eq!(
        placeholder_of(&pptx, 2, "Automatic body point").as_deref(),
        Some(r#"idx="1""#)
    );
    // Two paragraphs for two slots go in idx order.
    assert_eq!(
        placeholder_of(&pptx, 3, "Left column text").as_deref(),
        Some(r#"idx="1""#)
    );
    assert_eq!(
        placeholder_of(&pptx, 3, "Right column text").as_deref(),
        Some(r#"idx="2""#)
    );
}

#[test]
fn auto_binding_leaves_ambiguous_content_unbound_with_a_note() {
    let pptx = build_auto_probe();
    assert_eq!(placeholder_of(&pptx, 4, "Unbound list point"), None);
    let dir = fixture_dir();
    let deck = parse_deck_file_with_template(
        &dir.join("probe-auto.html"),
        Some(&dir.join("fixture-rev1.potx")),
    )
    .expect("parses");
    let laid = layout_deck(&style_deck(&deck));
    assert!(
        laid.diagnostics
            .iter()
            .any(|d| d.slide == Some(4) && d.message.contains("2 free content slots")),
        "no note for slide 4"
    );
}

#[test]
fn auto_binding_flattens_an_unstyled_container_into_one_text_body() {
    let shape = shape_with_text(&build_auto_probe(), 5, "First flattened paragraph");
    assert!(shape.contains(r#"<p:ph idx="1"/>"#), "{shape}");
    assert!(shape.contains("Second flattened paragraph"));
    assert_eq!(
        shape.matches("<a:p>").count(),
        2,
        "two paragraphs in one body"
    );
}

#[test]
fn placeholder_none_opts_out_of_auto_binding() {
    let pptx = build_auto_probe();
    assert_eq!(placeholder_of(&pptx, 7, "Opted-out note"), None);
    assert_eq!(
        placeholder_of(&pptx, 7, "Bound list point").as_deref(),
        Some(r#"idx="1""#)
    );
}

#[test]
fn unbound_flow_content_clears_the_title() {
    // Without bind="auto" (probe.html slide 7) the box lands at (0, 0) across the full width.
    // With it, the box flows into the free right slot (x 512, y 108 in rev 1).
    let pptx = build_auto_probe();
    assert!(
        shape_y_pt(&pptx, 6, r#"name="box""#) >= 92,
        "flow box overlaps the title band"
    );
    // With no content slot, flow content starts below the title band (28 + 64 pt).
    assert!(shape_y_pt(&pptx, 8, "Free text below the title") >= 92);
}

/// The probe deck laid out against `fixture-rev{rev}.potx`, before it is written.
fn layout_probe(rev: u8) -> presentlib_layout::LayoutDeck {
    let dir = fixture_dir();
    let template = dir.join(format!("fixture-rev{rev}.potx"));
    let deck = parse_deck_file_with_template(&dir.join("probe.html"), Some(&template))
        .expect("probe deck parses");
    layout_deck(&style_deck(&deck))
}

#[test]
fn a_layout_named_with_its_master_links_that_master() {
    // Slides 1-4 name `Light/Title and Content`; `Title and Content` exists in both masters.
    let rels = part(&build_probe(1), "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("slideLayout2.xml"), "{rels}");
}

#[test]
fn an_ambiguous_layout_name_warns_with_the_candidates() {
    let laid = layout_probe(1);
    let ambiguous: Vec<_> = laid
        .diagnostics
        .iter()
        .filter(|d| d.message.contains("is ambiguous"))
        .collect();
    assert_eq!(ambiguous.len(), 1, "only slide 11 names the bare duplicate");
    assert_eq!(ambiguous[0].slide, Some(11));
    assert!(ambiguous[0].message.contains("'Dark/Title and Content'"));
}

#[test]
fn a_slide_on_the_dark_master_uses_the_dark_theme() {
    let laid = layout_probe(1);
    let light = &laid.slides[0];
    let dark = &laid.slides[7];
    assert!(
        light.theme.is_none(),
        "the Light master's theme is the deck theme"
    );
    let theme = dark.theme.as_ref().expect("slide 8 has its own theme");
    assert_eq!(theme.heading_font, "Georgia");
    assert_eq!(theme.body_font, "Verdana");
    // The Dark master's colour map is inverted: text is the light colour.
    assert_eq!(
        theme.colors["text"].theme,
        Some(presentlib_ir::ThemeSlot::Tx1)
    );
    assert_ne!(theme.colors["text"], laid.theme.colors["text"]);
}

#[test]
fn an_inherited_background_follows_the_layout_colour_map_in_the_preview() {
    // Slide 9's layout maps bg1 back to the light colour; the Dark master's background is bg1.
    let project = presentlib_decompile::decompile_template_artwork(&build_probe(1))
        .expect("artwork decompiles");
    let css = project.files.styles_css.to_ascii_lowercase();
    let rule = css
        .split(".slide-9")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("a rule for slide 9");
    assert!(
        rule.contains("#f4f1ea"),
        "slide 9 background is not the light colour: {rule}"
    );
}

#[test]
fn each_layout_knows_its_master_and_effective_background() {
    let dir = fixture_dir();
    let tpl = presentlib_parse::load_template(&dir.join("fixture-rev1.potx")).expect("loads");
    let layout = |path: &str| {
        tpl.layouts
            .iter()
            .find(|l| l.zip_path == path)
            .expect("layout exists")
    };
    let hex = |l: &presentlib_ir::TemplateSlideLayout| l.background.map(|c| c.to_ooxml_hex());
    let content = layout("ppt/slideLayouts/slideLayout2.xml");
    assert_eq!(content.master_name.as_deref(), Some("Light"));
    let dark = layout("ppt/slideLayouts/slideLayout8.xml");
    assert_eq!(dark.master_name.as_deref(), Some("Dark"));
    assert_eq!(dark.heading_font.as_deref(), Some("Georgia"));
    assert_eq!(hex(dark).as_deref(), Some("101820"));
    // The Section Header maps bg1 back to the light colour, so the master's bg1 background
    // is light there.
    assert_eq!(
        hex(layout("ppt/slideLayouts/slideLayout9.xml")).as_deref(),
        Some("F4F1EA")
    );
    // The Accent Band sets its own accent1 background.
    let band = layout("ppt/slideLayouts/slideLayout7.xml");
    assert_eq!(band.background, tpl.theme_colors.get("accent1").copied());
}

/// Rule ids of the conformance findings on each slide of `conformance/deck.html`, checked
/// against rev 1 with the folder's `template-policy.json`.
fn conformance_findings() -> (
    std::collections::BTreeMap<usize, Vec<String>>,
    presentlib_layout::template_fidelity::ConformanceSummary,
) {
    let dir = fixture_dir().join("conformance");
    let deck = parse_deck_file_with_template(
        &dir.join("deck.html"),
        Some(&fixture_dir().join("fixture-rev1.potx")),
    )
    .expect("parses");
    let laid = layout_deck(&style_deck(&deck));
    let policy: presentlib_ir::TemplatePolicy =
        serde_json::from_slice(&std::fs::read(dir.join("template-policy.json")).expect("policy"))
            .expect("valid policy");
    let result = presentlib_layout::template_fidelity::template_conformance(&laid, Some(&policy));
    let mut by_slide = std::collections::BTreeMap::<usize, Vec<String>>::new();
    for d in result.diagnostics {
        let rule = d
            .message
            .strip_prefix('[')
            .and_then(|rest| rest.split(']').next())
            .map_or_else(|| d.message.clone(), str::to_owned);
        by_slide.entry(d.slide.unwrap_or(0)).or_default().push(rule);
    }
    (by_slide, result.summary)
}

#[test]
fn conformance_reports_each_rule_with_its_id() {
    let (by_slide, _) = conformance_findings();
    let rules = |n: usize| by_slide.get(&n).cloned().unwrap_or_default();
    assert_eq!(rules(1), ["color", "font"]);
    assert_eq!(rules(3), ["safe-area", "safe-area", "artwork"]);
    assert_eq!(rules(5), ["title"]);
    assert!(rules(6).contains(&"blank".to_owned()), "{:?}", rules(6));
    assert_eq!(rules(9), ["master-artwork"]);
}

#[test]
fn conformance_accepts_declared_exceptions_and_reports_unused_ones() {
    let (by_slide, summary) = conformance_findings();
    assert!(
        !by_slide.contains_key(&2),
        "the declared colour is accepted"
    );
    assert_eq!(summary.exceptions.get("color"), Some(&1));
    let slide4 = by_slide.get(&4).cloned().unwrap_or_default();
    assert_eq!(slide4.len(), 2, "{slide4:?}");
    assert!(
        slide4
            .iter()
            .any(|m| m.contains("'size'") && m.contains("accepts nothing"))
    );
    assert!(
        slide4
            .iter()
            .any(|m| m.contains("'color'") && m.contains("gives no reason"))
    );
}

#[test]
fn conformance_applies_the_policy_approved_sizes() {
    let (by_slide, _) = conformance_findings();
    assert!(!by_slide.contains_key(&7), "36 pt is approved for titles");
    assert_eq!(by_slide.get(&8).cloned().unwrap_or_default(), ["size"]);
}

#[test]
fn conformance_summary_counts_slides_and_classes() {
    let (_, summary) = conformance_findings();
    assert_eq!(summary.slides, 9);
    assert_eq!(summary.conforming_slides, 3);
    let [a, b, _, d, e, f] = summary.classes;
    assert!(a > 0 && b == 2 && d > 0 && e > 0 && f == 0, "{summary}");
}

// Plan step 5: the template brief, `init --template` and revisions.

fn presentlib(args: &[&std::ffi::OsStr]) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(args)
        .output()
        .expect("runs presentlib")
}

fn rev(n: u8) -> PathBuf {
    fixture_dir().join(format!("fixture-rev{n}.potx"))
}

#[test]
fn template_inspect_groups_layouts_into_families_and_indexes_the_samples() {
    let out = presentlib(&[
        "template".as_ref(),
        "inspect".as_ref(),
        rev(1).as_os_str(),
        "--json".as_ref(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let brief: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    let layouts = brief["layouts"].as_array().expect("layouts");
    assert_eq!(layouts.len(), 9);
    let reference = |name: &str| {
        layouts
            .iter()
            .filter(|l| l["name"] == name)
            .map(|l| l["reference"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    // A name two masters share is qualified; a unique one is not.
    assert_eq!(
        reference("Title and Content"),
        ["Light/Title and Content", "Dark/Title and Content"]
    );
    assert_eq!(reference("Two Content"), ["Two Content"]);
    // Title and Content and Accent Band share a signature in the Light master; the Dark
    // master's Title and Content is its own family.
    let families = brief["families"].as_array().expect("families");
    let light = families
        .iter()
        .find(|f| f["master"] == "Light" && f["signature"] == "title + content")
        .expect("Light title + content family");
    assert_eq!(
        light["layouts"],
        serde_json::json!(["Light/Title and Content", "Accent Band"])
    );
    assert!(
        families
            .iter()
            .any(|f| f["master"] == "Dark" && f["signature"] == "title + content")
    );
    // The logo is protected artwork; the dark layouts are flagged.
    let two = layouts.iter().find(|l| l["name"] == "Two Content").unwrap();
    assert_eq!(
        two["protected_artwork"],
        serde_json::json!([[872.0, 28.0, 40.0, 40.0]])
    );
    assert_eq!(two["content_regions"].as_array().unwrap().len(), 2);
    assert!(
        layouts
            .iter()
            .any(|l| l["name"] == "Accent Band" && l["dark"] == true)
    );
    // The three sample slides, with their layouts, titles and sizes.
    let samples = brief["samples"].as_array().expect("samples");
    assert_eq!(samples.len(), 3);
    assert_eq!(samples[1]["layout"], "Light/Title and Content");
    assert_eq!(
        samples[1]["title"],
        "Sample content slide with a 36 pt title"
    );
    assert_eq!(samples[1]["font_sizes_pt"], serde_json::json!([36.0]));
    assert_eq!(samples[1]["content_sha256"].as_str().unwrap().len(), 64);
    assert!(brief["quirks"].as_array().unwrap().iter().any(|q| {
        q.as_str()
            .unwrap()
            .contains("'Title and Content' is a layout in Light, Dark")
    }));
}

#[test]
fn template_inspect_writes_the_brief_and_a_contact_sheet() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = presentlib(&[
        "template".as_ref(),
        "inspect".as_ref(),
        rev(1).as_os_str(),
        "-o".as_ref(),
        dir.path().as_os_str(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = std::fs::read_to_string(dir.path().join("TEMPLATE.md")).expect("TEMPLATE.md");
    assert!(md.contains("### Dark · title + content"), "{md}");
    assert!(
        md.contains("`placeholder=\"idx:2\"` obj [512, 108, 400, 360], 18 pt, Arial"),
        "{md}"
    );
    let previews = dir.path().join("previews");
    for n in 1..=9 {
        assert!(
            previews.join(format!("layout-{n:02}.svg")).is_file(),
            "layout {n}"
        );
    }
    for n in 1..=3 {
        assert!(
            previews.join(format!("sample-{n:02}.svg")).is_file(),
            "sample {n}"
        );
    }
    let index = std::fs::read_to_string(previews.join("index.html")).expect("index.html");
    assert!(index.contains("layout=\"Dark/Title and Content\""));
}

#[test]
fn init_template_seeds_a_project_that_conforms() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("talk");
    let out = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--template".as_ref(),
        rev(1).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for file in [
        "deck.html",
        "theme.css",
        "template-policy.json",
        "template/fixture-rev1.potx",
        "template/TEMPLATE.md",
        "template/template.json",
        "template/.gitignore",
    ] {
        assert!(project.join(file).is_file(), "{file}");
    }
    let deck = std::fs::read_to_string(project.join("deck.html")).unwrap();
    assert!(
        deck.contains("template=\"template/fixture-rev1.potx\" bind=\"auto\" footers=\"template\"")
    );
    assert!(deck.contains("<slide layout=\"Dark/Title and Content\">"));
    assert!(deck.contains("<h1>What should the audience take away?</h1>"));
    let policy: presentlib_ir::TemplatePolicy =
        serde_json::from_slice(&std::fs::read(project.join("template-policy.json")).unwrap())
            .expect("policy");
    assert_eq!(
        policy.fidelity_profile,
        Some(presentlib_ir::TemplateFidelityProfile::Guided)
    );
    let sha = presentlib_parse::sha256_hex(&std::fs::read(rev(1)).unwrap());
    assert_eq!(policy.accepted_revisions, [sha]);

    let deck_path = project.join("deck.html");
    let lint = presentlib(&["lint".as_ref(), deck_path.as_os_str(), "--strict".as_ref()]);
    let stdout = String::from_utf8_lossy(&lint.stdout);
    assert!(
        lint.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&lint.stderr)
    );
    assert!(
        stdout.contains("template conformance: 7/7 slides conform"),
        "{stdout}"
    );
    assert!(stdout.contains("B 0 with own values"), "{stdout}");
}

#[test]
fn fidelity_profiles_report_dimensions_and_gate_template_departures() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("talk");
    let init = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--template".as_ref(),
        rev(1).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let deck = project.join("deck.html");
    let source = std::fs::read_to_string(&deck).unwrap();
    let changed = source.replacen(
        "<h1>What should the audience take away?</h1>",
        "<h1 style=\"position:absolute;left:0pt;top:0pt;width:20pt;height:20pt\">What should the audience take away?</h1>",
        1,
    );
    assert_ne!(source, changed, "found a generated title placeholder");
    std::fs::write(&deck, changed).unwrap();

    let default_profile = presentlib(&["lint".as_ref(), deck.as_os_str()]);
    let default_output = String::from_utf8_lossy(&default_profile.stdout).into_owned()
        + &String::from_utf8_lossy(&default_profile.stderr);
    assert!(default_profile.status.success(), "{default_output}");
    assert!(
        default_output.contains("fidelity guided"),
        "{default_output}"
    );
    assert!(
        default_output.contains("7/7 slides conform"),
        "{default_output}"
    );

    let legacy = presentlib(&[
        "lint".as_ref(),
        deck.as_os_str(),
        "--template-fidelity".as_ref(),
    ]);
    let legacy_output = String::from_utf8_lossy(&legacy.stdout).into_owned()
        + &String::from_utf8_lossy(&legacy.stderr);
    assert!(legacy.status.success(), "{legacy_output}");

    let run = |profile: &str| {
        presentlib(&[
            "lint".as_ref(),
            deck.as_os_str(),
            "--fidelity".as_ref(),
            profile.as_ref(),
        ])
    };
    let guided = run("guided");
    let guided_output = String::from_utf8_lossy(&guided.stdout).into_owned()
        + &String::from_utf8_lossy(&guided.stderr);
    assert!(guided.status.success(), "{guided_output}");
    assert!(guided_output.contains("[safe-area]"), "{guided_output}");
    assert!(
        guided_output.contains("text overflows box horizontally")
            && guided_output.contains("text overflows box vertically"),
        "{guided_output}"
    );
    assert!(guided_output.contains("Layout advisory"), "{guided_output}");
    assert!(guided_output.contains("Theme "), "{guided_output}");
    assert!(guided_output.contains("Master/Footer "), "{guided_output}");

    let strict = run("strict");
    let strict_output = String::from_utf8_lossy(&strict.stdout).into_owned()
        + &String::from_utf8_lossy(&strict.stderr);
    assert!(!strict.status.success(), "{strict_output}");
    assert!(strict_output.contains("Layout failed"), "{strict_output}");
    assert!(
        strict_output.contains("text overflows box horizontally")
            && strict_output.contains("text overflows box vertically"),
        "{strict_output}"
    );

    let brand_only = run("brand-only");
    let brand_output = String::from_utf8_lossy(&brand_only.stdout).into_owned()
        + &String::from_utf8_lossy(&brand_only.stderr);
    assert!(brand_only.status.success(), "{brand_output}");
    assert!(brand_output.contains("Layout N/A"), "{brand_output}");
    assert!(!brand_output.contains("[safe-area]"), "{brand_output}");
    assert!(
        brand_output.contains("text overflows box horizontally")
            && brand_output.contains("text overflows box vertically"),
        "{brand_output}"
    );

    let guided_output_path = project.join("guided.pptx");
    let guided_build = presentlib(&[
        "build".as_ref(),
        deck.as_os_str(),
        "--fidelity".as_ref(),
        "guided".as_ref(),
        "--output".as_ref(),
        guided_output_path.as_os_str(),
    ]);
    assert!(
        guided_build.status.success(),
        "{}{}",
        String::from_utf8_lossy(&guided_build.stdout),
        String::from_utf8_lossy(&guided_build.stderr)
    );
    assert!(guided_output_path.is_file());

    let strict_output_path = project.join("strict.pptx");
    let strict_build = presentlib(&[
        "build".as_ref(),
        deck.as_os_str(),
        "--fidelity".as_ref(),
        "strict".as_ref(),
        "--output".as_ref(),
        strict_output_path.as_os_str(),
    ]);
    assert!(!strict_build.status.success());
    assert!(!strict_output_path.exists());
}

#[test]
fn init_refresh_keeps_the_accepted_revision_and_drift_is_reported() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path();
    let init = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--template".as_ref(),
        rev(1).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(init.status.success());
    let refresh = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--refresh".as_ref(),
        rev(2).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(
        refresh.status.success(),
        "{}",
        String::from_utf8_lossy(&refresh.stderr)
    );
    let sha2 = presentlib_parse::sha256_hex(&std::fs::read(rev(2)).unwrap());
    let rev_copy = project
        .join("template")
        .join(format!("rev-{}", &sha2[..12]))
        .join("fixture-rev2.potx");
    assert!(rev_copy.is_file());
    assert!(project.join("template/fixture-rev1.potx").is_file());
    // A second template can't be added with --template.
    let again = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--template".as_ref(),
        rev(2).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("--refresh"));

    let deck = project.join("deck.html");
    let accepted = presentlib(&["lint".as_ref(), deck.as_os_str(), "--strict".as_ref()]);
    assert!(accepted.status.success());
    let drifted = presentlib(&[
        "lint".as_ref(),
        deck.as_os_str(),
        "--strict".as_ref(),
        "--template".as_ref(),
        rev_copy.as_os_str(),
    ]);
    let output = String::from_utf8_lossy(&drifted.stdout).into_owned()
        + &String::from_utf8_lossy(&drifted.stderr);
    assert!(!drifted.status.success());
    assert!(
        output.contains("[drift]") && output.contains("template diff"),
        "{output}"
    );
    // Rev 2 renames Two Content, so that slide no longer conforms.
    assert!(output.contains("6/7 slides conform"), "{output}");
}

// Plan step 9: deeper list levels and decompile of template placeholders.

/// Build `html` (one deck) against rev 1 and return the pptx and the laid-out deck.
fn build_on_rev1(html: &str) -> (Vec<u8>, presentlib_layout::LayoutDeck) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("deck.html");
    std::fs::write(&path, html).unwrap();
    let deck = parse_deck_file_with_template(&path, Some(&rev(1))).expect("parses");
    let laid = layout_deck(&style_deck(&deck));
    let pptx = render_pptx_bytes(&laid, Some(dir.path())).expect("renders");
    (pptx, laid)
}

/// `(text, lvl, sz)` of each paragraph on slide `n`.
fn paragraphs(pptx: &[u8], n: usize) -> Vec<(String, Option<String>, Option<String>)> {
    let xml = part(pptx, &format!("ppt/slides/slide{n}.xml"));
    let doc = roxmltree::Document::parse(&xml).expect("slide xml");
    doc.descendants()
        .filter(|n| n.has_tag_name((A_NS, "p")))
        .map(|p| {
            let text: String = p
                .descendants()
                .filter(|n| n.has_tag_name((A_NS, "t")))
                .filter_map(|t| t.text())
                .collect();
            let lvl = p
                .children()
                .find(|c| c.has_tag_name((A_NS, "pPr")))
                .and_then(|ppr| ppr.attribute("lvl"))
                .map(str::to_owned);
            let sz = p
                .descendants()
                .find(|n| n.has_tag_name((A_NS, "rPr")))
                .and_then(|rpr| rpr.attribute("sz"))
                .map(str::to_owned);
            (text, lvl, sz)
        })
        .filter(|(text, ..)| !text.is_empty())
        .collect()
}

const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

#[test]
fn nested_list_levels_inherit_the_layout_levels() {
    let (pptx, laid) = build_on_rev1(
        r#"<deck>
  <slide layout="Light/Title and Content">
    <h1 placeholder="title">Levels</h1>
    <ul placeholder="idx:1"><li>One<ul><li>Two<ul><li>Three</li></ul></li></ul></li></ul>
  </slide>
  <slide layout="Light/Title and Content">
    <h1 placeholder="title">Own size</h1>
    <ul placeholder="idx:1" style="font-size: 20pt"><li>One<ul><li>Two</li></ul></li></ul>
  </slide>
</deck>"#,
    );
    // The fixture's body style is 18, 16 and 14 pt at levels 1 to 3. Every level inherits.
    let p = paragraphs(&pptx, 1);
    for (text, lvl) in [("One", "0"), ("Two", "1"), ("Three", "2")] {
        let row = p.iter().find(|(t, ..)| t == text).expect(text);
        assert_eq!(row.1.as_deref(), Some(lvl), "{text}");
        assert_eq!(row.2, None, "{text} writes no size");
    }
    // The preview and layout use the same sizes.
    let list = laid.slides[0]
        .root
        .children
        .iter()
        .find(|n| matches!(n.node.kind, presentlib_ir::NodeKind::Bullets { .. }))
        .expect("list");
    assert_eq!(&list.style.list_level_font_sizes[..2], &[16.0, 14.0]);
    // A list that sets its own size keeps it at every level.
    let own = paragraphs(&pptx, 2);
    assert!(
        own.iter()
            .filter(|(t, ..)| t == "One" || t == "Two")
            .all(|(_, _, sz)| sz.as_deref() == Some("2000")),
        "{own:?}"
    );
}

#[test]
fn template_sample_slides_decompile_with_their_titles_and_inherited_bullets() {
    let project = presentlib_decompile::decompile_pptx_bytes(
        &std::fs::read(rev(1)).unwrap(),
        &presentlib_decompile::DecompileOptions::default(),
    )
    .expect("the fixture decompiles");
    let html = &project.files.deck_html;
    // Title placeholders are headings, whatever their size.
    assert!(
        html.contains("placeholder=\"ctrTitle\">Sample cover headline</h1>"),
        "{html}"
    );
    assert!(
        html.contains("placeholder=\"title\">Sample content slide"),
        "{html}"
    );
    // The body paragraphs take their bullets from the master's body style.
    let list = html
        .split("<ul")
        .nth(1)
        .expect("a list on the content sample");
    assert!(list.contains("placeholder=\"idx:1\""), "{list}");
    assert!(list.contains("<li>First sample point</li>"), "{list}");
    assert!(
        project.report.warnings.is_empty(),
        "{:?}",
        project.report.warnings
    );
}

// Plan step 6: sample slides.

#[test]
fn extract_slide_normalizes_a_sample_against_its_layout() {
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("samples");
    for n in ["1", "2"] {
        let run = presentlib(&[
            "template".as_ref(),
            "extract-slide".as_ref(),
            rev(1).as_os_str(),
            n.as_ref(),
            "-o".as_ref(),
            out.as_os_str(),
        ]);
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
    let cover = std::fs::read_to_string(out.join("slide-01.html")).unwrap();
    // The cover inherits everything; its only note is that it shows no footer.
    assert_eq!(cover.matches("\n     - ").count(), 1, "{cover}");
    assert!(cover.contains("add no-footer to the slide"), "{cover}");
    assert!(cover.contains("<slide layout=\"Title Slide\">"), "{cover}");
    assert!(
        cover.contains("<h1 lang=\"en-GB\" placeholder=\"ctrTitle\">Sample cover headline</h1>"),
        "{cover}"
    );

    let content = std::fs::read_to_string(out.join("slide-02.html")).unwrap();
    // Named by its unambiguous layout name, bound, and inheriting the frames.
    assert!(
        content.contains("<slide layout=\"Light/Title and Content\">"),
        "{content}"
    );
    assert!(
        content.contains("<ul lang=\"en-GB\" placeholder=\"idx:1\">"),
        "{content}"
    );
    // The one property the sample authors is kept and noted.
    assert!(
        content.contains("sets 36 pt where the layout gives 28 pt"),
        "{content}"
    );
    let css = std::fs::read_to_string(out.join("slide-02.css")).unwrap();
    assert_eq!(css.trim(), ".sample2-1 {\n  font-size: 36pt;\n}");
    assert!(out.join("slide-02.svg").is_file());
}

#[test]
fn extract_slide_keeps_the_signed_picture_crop() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("deck.html");
    let pptx = dir.path().join("source.pptx");
    let out = dir.path().join("samples");
    image::RgbaImage::new(32, 32)
        .save(dir.path().join("square.png"))
        .unwrap();
    std::fs::write(&source, r#"<deck><slide><img src="square.png" width="90pt" height="60pt" fit="stretch" crop="-10%, 15%, 0%, 5%" /></slide></deck>"#).unwrap();
    let built = presentlib(&[
        "build".as_ref(),
        source.as_os_str(),
        "-o".as_ref(),
        pptx.as_os_str(),
    ]);
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let original = std::fs::read(&pptx).unwrap();
    assert!(
        part(&original, "ppt/slides/slide1.xml")
            .contains(r#"<a:srcRect l="5000" t="-10000" r="15000" b="0"/>"#)
    );
    let result = presentlib(&[
        "template".as_ref(),
        "extract-slide".as_ref(),
        pptx.as_os_str(),
        "1".as_ref(),
        "--no-preview".as_ref(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = std::fs::read_to_string(out.join("slide-01.html")).unwrap();
    assert!(
        html.contains(r#"fit="stretch" crop="-0.1 0.15 0 0.05""#),
        "{html}"
    );
}

#[test]
fn verbatim_reuse_needs_an_approval_tied_to_the_slide_content() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path();
    let init = presentlib(&[
        "init".as_ref(),
        project.as_os_str(),
        "--template".as_ref(),
        rev(1).as_os_str(),
        "--no-previews".as_ref(),
    ]);
    assert!(init.status.success());
    let deck = project.join("deck.html");
    let html = std::fs::read_to_string(&deck).unwrap().replace(
        "</deck>",
        "  <slide pptx=\"template/fixture-rev1.potx\" slide-number=\"2\" />\n</deck>",
    );
    std::fs::write(&deck, html).unwrap();
    let lint = |extra: &[&std::ffi::OsStr]| {
        let mut args: Vec<&std::ffi::OsStr> = vec!["lint".as_ref(), deck.as_os_str()];
        args.extend_from_slice(extra);
        let out = presentlib(&args);
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned()
                + &String::from_utf8_lossy(&out.stderr),
        )
    };

    // Unapproved: refused, even without --strict.
    let (ok, output) = lint(&[]);
    assert!(!ok);
    assert!(
        output.contains("[reuse] slide 2 of template/fixture-rev1.potx is not approved"),
        "{output}"
    );

    let policy = project.join("template-policy.json");
    let approve = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .current_dir(project)
        .args([
            "template",
            "approve-slide",
            "template/fixture-rev1.potx",
            "2",
        ])
        .args(["--purpose", "the approved content slide"])
        .output()
        .unwrap();
    assert!(
        approve.status.success(),
        "{}",
        String::from_utf8_lossy(&approve.stderr)
    );
    let (ok, output) = lint(&["--strict".as_ref()]);
    assert!(ok, "{output}");

    // The approval is for the slide's content: a stale hash is refused, naming the slide.
    let mut stale: presentlib_ir::TemplatePolicy =
        serde_json::from_slice(&std::fs::read(&policy).unwrap()).unwrap();
    let approved = stale.approved_slides[0].clone();
    assert_eq!(approved.slide, "ppt/slides/slide2.xml");
    stale.approved_slides[0].content_sha256 = "0".repeat(64);
    std::fs::write(&policy, serde_json::to_string(&stale).unwrap()).unwrap();
    let (ok, output) = lint(&[]);
    assert!(!ok);
    assert!(
        output.contains("changed since it was approved for \"the approved content slide\""),
        "{output}"
    );

    // A new accepted revision whose slide is unchanged keeps the approval.
    let mut accepted = stale;
    accepted.approved_slides[0] = approved;
    accepted
        .accepted_revisions
        .push(presentlib_parse::sha256_hex(
            &std::fs::read(rev(2)).unwrap(),
        ));
    std::fs::write(&policy, serde_json::to_string(&accepted).unwrap()).unwrap();
    std::fs::copy(rev(2), project.join("template/fixture-rev2.potx")).unwrap();
    let html = std::fs::read_to_string(&deck).unwrap().replace(
        "pptx=\"template/fixture-rev1.potx\"",
        "pptx=\"template/fixture-rev2.potx\"",
    );
    std::fs::write(&deck, html).unwrap();
    let (ok, output) = lint(&[]);
    assert!(ok, "{output}");
}

// Plan step 7: extended templates.

/// Two layouts for rev 1: one on the Dark master with footer fields, one on the first master.
const EXTENSION: &str = r#"<!doctype html>
<deck title="Fixture extension">
  <style>
    .ph { position: absolute; }
    .t { left: 48pt; top: 32pt; width: 864pt; height: 60pt; }
    .q { left: 96pt; top: 140pt; width: 768pt; height: 220pt; font-size: 32pt; color: accent1; font-family: heading; }
    .f { left: 48pt; top: 500pt; width: 600pt; height: 24pt; }
    .n { left: 792pt; top: 500pt; width: 120pt; height: 24pt; text-align: right; }
    .mark { position: absolute; left: 48pt; top: 132pt; width: 6pt; height: 236pt; background: accent2; }
  </style>
  <layout name="Quote" type="obj" master="Dark">
    <box class="mark" />
    <h1 class="ph t" placeholder="title">Click to edit title</h1>
    <p class="ph q" placeholder="body">Click to add the quotation</p>
    <p class="ph f" placeholder="ftr">Fixture Co. internal</p>
    <p class="ph n" placeholder="sldNum"><slide-number /></p>
  </layout>
  <layout name="Big Number" type="cust">
    <h1 class="ph t" placeholder="title">Click to edit title</h1>
    <p class="ph q" placeholder="idx:3">0</p>
  </layout>
</deck>
"#;

/// Run `template build` on `source` (written to a temp dir) with `args`; returns the dir, the
/// output path and the command's output.
fn template_build(
    source: &str,
    args: &[&str],
) -> (tempfile::TempDir, PathBuf, std::process::Output) {
    let dir = tempfile::tempdir().expect("tempdir");
    let src = dir.path().join("template-source.html");
    std::fs::write(&src, source).unwrap();
    let out = dir.path().join("extended.potx");
    let mut all: Vec<&std::ffi::OsStr> =
        vec!["template".as_ref(), "build".as_ref(), src.as_os_str()];
    all.extend(args.iter().map(|a| std::ffi::OsStr::new(*a)));
    all.extend(["-o".as_ref(), out.as_os_str()]);
    let output = presentlib(&all);
    (dir, out, output)
}

fn zip_names(pptx: &[u8]) -> Vec<String> {
    let zip = ZipArchive::new(Cursor::new(pptx)).expect("zip");
    zip.file_names()
        .map(|n| n.expect("name").into_owned())
        .collect()
}

#[test]
fn template_build_adds_layouts_to_a_copy_of_the_base() {
    let base = rev(1);
    let base_bytes = std::fs::read(&base).unwrap();
    let (_dir, out, output) = template_build(EXTENSION, &["--base", base.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read(&base).unwrap(),
        base_bytes,
        "the base is never written"
    );
    let ext = std::fs::read(&out).unwrap();

    // Everything in the base is still there, and the two layouts come after its own.
    let names = zip_names(&ext);
    for name in zip_names(&base_bytes) {
        assert!(names.contains(&name), "{name} was dropped");
    }
    let quote = part(&ext, "ppt/slideLayouts/slideLayout10.xml");
    let big = part(&ext, "ppt/slideLayouts/slideLayout11.xml");
    assert!(quote.contains(r#"type="obj""#) && quote.contains(r#"<p:cSld name="Quote">"#));
    assert!(big.contains(r#"type="cust""#) && big.contains(r#"<p:cSld name="Big Number">"#));

    // Quote is on the Dark master, Big Number on the first; their ids are new and unique.
    let quote_rels = part(&ext, "ppt/slideLayouts/_rels/slideLayout10.xml.rels");
    assert!(
        quote_rels.contains(r#"Target="../slideMasters/slideMaster2.xml""#),
        "{quote_rels}"
    );
    let big_rels = part(&ext, "ppt/slideLayouts/_rels/slideLayout11.xml.rels");
    assert!(
        big_rels.contains(r#"Target="../slideMasters/slideMaster1.xml""#),
        "{big_rels}"
    );
    assert!(
        part(&ext, "ppt/slideMasters/_rels/slideMaster2.xml.rels")
            .contains(r#"Target="../slideLayouts/slideLayout10.xml""#)
    );
    let mut seen = HashSet::new();
    for id in ids_of(&part(&ext, "ppt/presentation.xml"), "p:sldMasterId")
        .into_iter()
        .chain(ids_of(
            &part(&ext, "ppt/slideMasters/slideMaster1.xml"),
            "p:sldLayoutId",
        ))
        .chain(ids_of(
            &part(&ext, "ppt/slideMasters/slideMaster2.xml"),
            "p:sldLayoutId",
        ))
    {
        assert!(id >= 2_147_483_648, "id {id}");
        assert!(seen.insert(id), "id {id} repeats");
    }
    assert_eq!(seen.len(), 2 + 9 + 2);

    // The content types list the new parts, and the package is a template.
    let types = part(&ext, "[Content_Types].xml");
    assert!(types.contains(r#"PartName="/ppt/slideLayouts/slideLayout11.xml""#));
    assert!(types.contains("presentationml.template.main+xml"));

    check_extended_placeholders(&quote, &big);

    // The extended template reads back, with the base's sample slides.
    let tpl = presentlib_parse::load_template(&out).expect("reads back");
    assert_eq!(tpl.layouts.len(), 11);
    assert_eq!(tpl.samples.len(), 3);
    let quote = tpl.layouts.iter().find(|l| l.name == "Quote").unwrap();
    assert_eq!(quote.master_name.as_deref(), Some("Dark"));
}

fn check_extended_placeholders(quote: &str, big: &str) {
    // Placeholders without an idx take the master's (footer 11, slide number 12, content 1);
    // an explicit idx is kept.
    for ph in [
        r#"<p:ph idx="1" type="body"/>"#,
        r#"<p:ph idx="11" type="ftr"/>"#,
        r#"<p:ph idx="12" type="sldNum"/>"#,
    ] {
        assert!(quote.contains(ph), "{ph} in {quote}");
    }
    assert!(big.contains(r#"<p:ph idx="3"/>"#), "{big}");

    // What the author wrote is the layout's list style; the rest is the master's. The title
    // has no size, face or colour of its own, the quotation its 32 pt, accent1 and heading font.
    let title = quote
        .split("<p:sp>")
        .find(|s| s.contains(r#"type="title""#))
        .unwrap();
    assert!(
        !title.contains(" sz=") && !title.contains("solidFill") && !title.contains("typeface"),
        "{title}"
    );
    let body = quote
        .split("<p:sp>")
        .find(|s| s.contains(r#"type="body""#))
        .unwrap();
    assert!(
        body.contains(
            r#"<a:lvl1pPr><a:buNone/><a:defRPr sz="3200"><a:solidFill><a:schemeClr val="accent1"/>"#
        ),
        "{body}"
    );
    assert!(body.contains(r#"<a:latin typeface="+mj-lt"/>"#));
    assert!(
        body.contains(r#"<a:rPr lang="en-US" dirty="0"/><a:t>Click to add the quotation</a:t>"#)
    );
    // The artwork is theme-linked too.
    assert!(quote.contains(r#"<a:schemeClr val="accent2"/>"#));
}

#[test]
fn a_deck_on_the_extended_template_inherits_the_new_layout() {
    let base = rev(1);
    let (dir, out, output) = template_build(EXTENSION, &["--base", base.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let deck = dir.path().join("deck.html");
    std::fs::write(
        &deck,
        r#"<deck template="extended.potx" footers="template">
  <slide layout="Quote"><h1 placeholder="title">The quote layout</h1><p placeholder="body">Design is how it works.</p></slide>
</deck>"#,
    )
    .unwrap();
    let pptx = dir.path().join("deck.pptx");
    let build = presentlib(&[
        "build".as_ref(),
        deck.as_os_str(),
        "--strict".as_ref(),
        "-o".as_ref(),
        pptx.as_os_str(),
    ]);
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let pptx = std::fs::read(&pptx).unwrap();
    let rels = part(&pptx, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("slideLayout10.xml"), "{rels}");
    // Class A: the slide's text takes everything from the layout.
    let quote = shape_with_text(&pptx, 1, "Design is how it works.");
    assert!(
        !quote.contains(" sz=") && !quote.contains("solidFill"),
        "{quote}"
    );
    assert!(shape_with_text(&pptx, 1, "Fixture Co. internal").contains(r#"type="ftr""#));
    let _ = out;
}

#[test]
fn template_build_refuses_to_overwrite_the_base_or_repeat_a_layout_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let base = dir.path().join("brand.potx");
    std::fs::copy(rev(1), &base).unwrap();
    let src = dir.path().join("template-source.html");
    std::fs::write(&src, EXTENSION).unwrap();
    let run = |out: &Path, source: &Path| {
        presentlib(&[
            "template".as_ref(),
            "build".as_ref(),
            source.as_os_str(),
            "--base".as_ref(),
            base.as_os_str(),
            "-o".as_ref(),
            out.as_os_str(),
        ])
    };
    let refused = run(&base, &src);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("is the base template"));
    assert_eq!(
        std::fs::read(&base).unwrap(),
        std::fs::read(rev(1)).unwrap()
    );

    let clash = dir.path().join("clash.html");
    std::fs::write(
        &clash,
        EXTENSION.replace(r#"name="Quote""#, r#"name="Title and Content""#),
    )
    .unwrap();
    let refused = run(&dir.path().join("out.potx"), &clash);
    assert!(!refused.status.success());
    assert!(
        String::from_utf8_lossy(&refused.stderr)
            .contains("master 'Dark' already has a layout named 'Title and Content'"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
}

#[test]
fn template_build_without_a_base_writes_the_source_deck_as_the_template() {
    let source = r#"<!doctype html>
<deck title="Own template" size="16:9">
  <style>
    :root { --primary: #00739C; --text: #1E2329; --muted: #5A6470; }
    .ph { position: absolute; }
    .t { left: 48pt; top: 24pt; width: 864pt; height: 64pt; font-size: 24pt; font-weight: bold; color: text; }
    .b { left: 48pt; top: 100pt; width: 864pt; height: 380pt; font-size: 16pt; color: text; }
    .f { left: 48pt; top: 498pt; width: 720pt; height: 28pt; font-size: 9pt; color: muted; }
  </style>
  <layout name="Blank" type="blank"><p class="ph f" placeholder="ftr:11"></p><slot /></layout>
  <layout name="Title and Content" type="obj">
    <h1 class="ph t" placeholder="title">Click to edit title</h1>
    <ul class="ph b" placeholder="idx:1"><li>Click to edit text<ul><li>Second level</li></ul></li></ul>
    <p class="ph f" placeholder="ftr:11"></p>
    <slot />
  </layout>
  <slide layout="Title and Content"><h1>A sample slide</h1></slide>
</deck>
"#;
    let (_dir, out, output) = template_build(source, &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ext = std::fs::read(&out).unwrap();
    // A declared Blank takes the built-in blank layout's place; no layout name repeats.
    let tpl = presentlib_parse::parse_template(&ext).expect("reads back");
    let names: Vec<&str> = tpl.layouts.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Blank", "Title and Content"]);
    assert_eq!(tpl.samples.len(), 1);
    let blank = part(&ext, "ppt/slideLayouts/slideLayout1.xml");
    assert!(
        blank.contains(r#"type="blank""#) && blank.contains(r#"<p:ph type="ftr" idx="11"/>"#),
        "{blank}"
    );
    // An empty footer still carries its text style.
    assert!(
        blank.contains(r#"<a:defRPr sz="900" b="0" i="0"><a:solidFill><a:schemeClr val="tx2"/>"#),
        "{blank}"
    );
    // With no base master to inherit from, every property is written, as theme references.
    let layout = part(&ext, "ppt/slideLayouts/slideLayout2.xml");
    assert!(layout.contains(r#"<a:defRPr sz="2400" b="1" i="0"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/>"#), "{layout}");
    assert!(layout.contains(r#"<a:lvl2pPr marL="406400""#), "{layout}");
    assert!(layout.contains(
        r#"<a:pPr lvl="1"/><a:r><a:rPr lang="en-US" dirty="0"/><a:t>Second level</a:t>"#
    ));
    assert!(part(&ext, "[Content_Types].xml").contains("presentationml.template.main+xml"));
}

// Plan step 8: diff and migration.

/// `fixture-rev2.potx` with `edits` (part name, from, to) applied, written to `dir/name`.
fn rev2_variant(dir: &Path, name: &str, edits: &[(&str, &str, &str)]) -> PathBuf {
    use std::io::Write as _;
    let bytes = std::fs::read(rev(2)).unwrap();
    let mut source = ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for i in 0..source.len() {
        let mut file = source.by_index(i).unwrap();
        let entry = file.name().expect("name").into_owned();
        let mut text = Vec::new();
        file.read_to_end(&mut text).unwrap();
        for (part, from, to) in edits {
            if *part == entry {
                let xml = String::from_utf8(text).unwrap();
                assert!(xml.contains(from), "{entry} has no {from}");
                text = xml.replace(from, to).into_bytes();
            }
        }
        zip.start_file(entry, options).unwrap();
        zip.write_all(&text).unwrap();
    }
    let path = dir.join(name);
    std::fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
    path
}

const MIGRATE_DECK: &str = r#"<!-- kept as written -->
<deck title="Migrate"   template="fixture-rev1.potx" footers="template">
  <slide layout="Title Only">
    <h1 placeholder="title">Inherited</h1>
  </slide>
  <slide layout="Title Only">
    <h1 placeholder="title" style="font-size: 28pt">Explicit</h1>
  </slide>
  <slide layout='Two Content'>
    <h1 placeholder="title">Two</h1>
    <p placeholder="idx:2">Right</p>
  </slide>
  <include src="part.html"/>
</deck>
"#;

const MIGRATE_PART: &str = r#"<slide layout="Two Content">
  <h1 placeholder="title">Included</h1>
  <p placeholder="idx:1">Left</p>
</slide>
"#;

/// A project with `deck` on rev 1, `part.html`, rev 1 and 2 and a policy accepting rev 1.
fn migrate_project(deck: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("deck.html"), deck).unwrap();
    std::fs::write(dir.path().join("part.html"), MIGRATE_PART).unwrap();
    for n in [1, 2] {
        std::fs::copy(rev(n), dir.path().join(format!("fixture-rev{n}.potx"))).unwrap();
    }
    let sha = presentlib_parse::load_template(&rev(1)).unwrap().sha256;
    std::fs::write(
        dir.path().join("template-policy.json"),
        format!("{{\"accepted_revisions\":[\"{sha}\"]}}\n"),
    )
    .unwrap();
    dir
}

fn migrate(dir: &Path, to: &Path, extra: &[&str]) -> (bool, String, String) {
    let deck = dir.join("deck.html");
    let mut all: Vec<&std::ffi::OsStr> = vec![
        "template".as_ref(),
        "migrate".as_ref(),
        deck.as_os_str(),
        "--to".as_ref(),
        to.as_os_str(),
    ];
    all.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
    let out = presentlib(&all);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn template_diff_labels_each_match_and_lists_the_changes() {
    let out = presentlib(&[
        "template".as_ref(),
        "diff".as_ref(),
        rev(1).as_os_str(),
        rev(2).as_os_str(),
    ]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    assert!(
        text.contains("Light/Two Content -> Light/Two Columns (signature)"),
        "{text}"
    );
    assert!(
        text.contains("Light/Title Only -> Light/Title Only (name)"),
        "{text}"
    );
    assert!(text.contains("title: 28 -> 32 pt"), "{text}");
    assert!(text.contains("Light: accent1 #0B6E99 -> #7A3E9D"), "{text}");
    assert!(
        text.contains("Light: heading font Arial -> Trebuchet MS"),
        "{text}"
    );
}

#[test]
fn migrate_dry_run_reports_and_writes_nothing() {
    let dir = migrate_project(MIGRATE_DECK);
    let to = dir.path().join("fixture-rev2.potx");
    let (ok, out, err) = migrate(dir.path(), &to, &[]);
    assert!(ok, "{out}{err}");
    assert!(
        out.contains("slide 3: Two Content -> Two Columns (signature)"),
        "{out}"
    );
    assert!(
        out.contains("edit part.html: slide 4 layout=\"Two Content\" -> \"Two Columns\""),
        "{out}"
    );
    assert!(
        out.contains("keeps its own value (class B): slide 2 <h1>: size"),
        "{out}"
    );
    assert!(
        !out.contains("[drift]"),
        "the check runs on the advanced policy: {out}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("deck.html")).unwrap(),
        MIGRATE_DECK
    );
    let sheet = std::fs::read_to_string(dir.path().join("build/migrate/index.html")).unwrap();
    assert!(
        sheet.contains("after-03.svg") && dir.path().join("build/migrate/before-04.svg").exists()
    );
}

#[test]
fn migrate_write_edits_spans_and_keeps_the_intent_of_each_title() {
    let dir = migrate_project(MIGRATE_DECK);
    let to = dir.path().join("fixture-rev2.potx");
    let (ok, out, err) = migrate(dir.path(), &to, &["--write", "--no-sheet"]);
    assert!(ok, "{out}{err}");
    let deck = std::fs::read_to_string(dir.path().join("deck.html")).unwrap();
    let expected = MIGRATE_DECK
        .replace("fixture-rev1.potx", "fixture-rev2.potx")
        .replace("layout='Two Content'", "layout='Two Columns'");
    assert_eq!(deck, expected, "only the values change");
    let included = std::fs::read_to_string(dir.path().join("part.html")).unwrap();
    assert_eq!(included, MIGRATE_PART.replace("Two Content", "Two Columns"));
    let policy = std::fs::read_to_string(dir.path().join("template-policy.json")).unwrap();
    let rev2_sha = presentlib_parse::load_template(&rev(2)).unwrap().sha256;
    assert!(
        policy.contains(&rev2_sha)
            && !policy.contains(&presentlib_parse::load_template(&rev(1)).unwrap().sha256)
    );

    // The intent regression: after the rebuild the inherited title follows rev 2's 32 pt, and
    // the explicit 28 pt stays.
    let deck = parse_deck_file_with_template(&dir.path().join("deck.html"), None).unwrap();
    let laid = layout_deck(&style_deck(&deck));
    let pptx = render_pptx_bytes(&laid, Some(dir.path())).unwrap();
    let inherited = shape_with_text(&pptx, 1, "Inherited");
    assert!(!inherited.contains("sz=\""), "{inherited}");
    assert!(shape_with_text(&pptx, 2, "Explicit").contains("sz=\"2800\""));
    assert!(part(&pptx, "ppt/slideMasters/slideMaster1.xml").contains("sz=\"3200\""));
    let again = migrate(dir.path(), &to, &[]);
    assert!(
        again.0 && again.1.contains("already built on this revision"),
        "{}",
        again.1
    );
}

#[test]
fn migrate_needs_accept_for_a_match_by_position_only() {
    let dir = migrate_project(
        r#"<deck template="fixture-rev1.potx" footers="template">
  <slide layout="Two Pictures"><h1 placeholder="title">Pictures</h1></slide>
</deck>
"#,
    );
    let layout = "ppt/slideLayouts/slideLayout4.xml";
    let to = rev2_variant(
        dir.path(),
        "reordered.potx",
        &[
            (layout, "name=\"Two Pictures\"", "name=\"Gallery\""),
            (layout, "idx=\"13\"", "idx=\"15\""),
            (layout, "idx=\"14\"", "idx=\"16\""),
        ],
    );
    let (ok, out, err) = migrate(dir.path(), &to, &["--write", "--no-sheet"]);
    assert!(!ok, "{out}");
    assert!(out.contains("Two Pictures -> Gallery (position)"), "{out}");
    assert!(
        err.contains("only by its position; confirm with --accept \"Two Pictures=Gallery\""),
        "{err}"
    );
    assert!(
        std::fs::read_to_string(dir.path().join("deck.html"))
            .unwrap()
            .contains("Two Pictures")
    );

    let (ok, out, err) = migrate(
        dir.path(),
        &to,
        &["--write", "--no-sheet", "--accept", "Two Pictures=Gallery"],
    );
    assert!(ok, "{out}{err}");
    assert!(out.contains("(accepted)"), "{out}");
    assert!(
        std::fs::read_to_string(dir.path().join("deck.html"))
            .unwrap()
            .contains("layout=\"Gallery\"")
    );
}

#[test]
fn migrate_stops_on_an_ambiguous_match_and_lists_computed_values() {
    let dir = migrate_project(
        r#"<deck template="fixture-rev1.potx" footers="template">
  <script>const L = "Two Content";</script>
  <slide layout="Title and Content"><h1 placeholder="title">Content</h1></slide>
  <slide layout="{{ L }}"><h1 placeholder="title">Computed</h1></slide>
</deck>
"#,
    );
    let to = rev2_variant(
        dir.path(),
        "renamed.potx",
        &[
            (
                "ppt/slideLayouts/slideLayout2.xml",
                "name=\"Title and Content\"",
                "name=\"Content\"",
            ),
            (
                "ppt/slideLayouts/slideLayout7.xml",
                "name=\"Accent Band\"",
                "name=\"Band\"",
            ),
        ],
    );
    let (ok, out, err) = migrate(dir.path(), &to, &["--no-sheet"]);
    assert!(!ok, "{out}");
    assert!(
        err.contains("layout 'Title and Content' matches Content, Band"),
        "{err}"
    );
    assert!(
        out.contains("layout=\"{{ L }}\" is computed by the deck; change it to give"),
        "{out}"
    );
}

#[test]
fn a_decompiled_deck_is_not_checked_against_its_own_source() {
    let dir = tempfile::tempdir().expect("tempdir");
    let built = dir.path().join("probe.pptx");
    std::fs::write(&built, build_probe(1)).unwrap();
    let out = dir.path().join("decompiled");
    let decompiled = presentlib(&[
        "decompile".as_ref(),
        built.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(
        decompiled.status.success(),
        "{}",
        String::from_utf8_lossy(&decompiled.stderr)
    );
    let deck = out.join("deck.html");
    assert!(
        std::fs::read_to_string(&deck)
            .unwrap()
            .contains(r#"template-fidelity="off""#)
    );
    let lint = |extra: &[&str]| {
        let mut all: Vec<&std::ffi::OsStr> = vec!["lint".as_ref(), deck.as_os_str()];
        all.extend(extra.iter().map(|a| std::ffi::OsStr::new(*a)));
        String::from_utf8_lossy(&presentlib(&all).stdout).into_owned()
    };
    assert!(!lint(&["--strict"]).contains("template conformance:"));
    assert!(
        lint(&["--template-fidelity"]).contains("template conformance:"),
        "an explicit request still runs"
    );
}

#[test]
fn template_build_accepts_the_inspected_master_name_and_keeps_placeholder_anchors() {
    let dir = tempfile::tempdir().unwrap();
    let base = rev2_variant(
        dir.path(),
        "unnamed.potx",
        &[(
            "ppt/slideMasters/slideMaster1.xml",
            r#"<p:cSld name="Light">"#,
            "<p:cSld>",
        )],
    );
    let inspect = presentlib(&[
        "template".as_ref(),
        "inspect".as_ref(),
        base.as_os_str(),
        "--json".as_ref(),
    ]);
    assert!(inspect.status.success());
    let brief: serde_json::Value = serde_json::from_slice(&inspect.stdout).unwrap();
    let master = brief["masters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|master| master["part"] == "ppt/slideMasters/slideMaster1.xml")
        .unwrap();
    let name = master["name"].as_str().unwrap();
    assert_eq!(name, "Master 1");
    let source = format!(
        r#"<deck>
      <layout name="Anchors" master="{name}">
        <h1 placeholder="title" x="40pt" y="20pt" width="600pt" height="80pt" style="vertical-align: bottom">Title</h1>
        <ul placeholder="body" x="40pt" y="120pt" width="600pt" height="200pt" valign="middle"><li>Body</li></ul>
      </layout>
    </deck>"#
    );
    let (_dir, out, output) = template_build(&source, &["--base", base.to_str().unwrap()]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let template = presentlib_parse::load_template(&out).unwrap();
    let anchors = template
        .layouts
        .iter()
        .find(|layout| layout.name == "Anchors")
        .unwrap();
    assert_eq!(
        anchors.master_path.as_deref(),
        Some("ppt/slideMasters/slideMaster1.xml")
    );
    assert_eq!(
        anchors.placeholder("title").unwrap().text.anchor,
        Some(presentlib_ir::VAlign::Bottom)
    );
    assert_eq!(
        anchors.placeholder("body").unwrap().text.anchor,
        Some(presentlib_ir::VAlign::Middle)
    );
}

#[test]
fn template_chrome_measures_sizes_from_layout_runs_and_fields() {
    let dir = tempfile::tempdir().unwrap();
    let part_name = "ppt/slideLayouts/slideLayout1.xml";
    rev2_variant(
        dir.path(),
        "chrome.potx",
        &[
            (part_name, r#"cy="304800""#, r#"cy="203200""#),
            (
                part_name,
                r#"dirty="0"/><a:t>Fixture Co. internal"#,
                r#"dirty="0" sz="700"/><a:t>Fixture Co. internal"#,
            ),
            (
                part_name,
                r#"lang="en-GB"/><a:t>&#8249;#&#8250;"#,
                r#"lang="en-GB" sz="600"/><a:t>&#8249;#&#8250;"#,
            ),
        ],
    );
    let html = dir.path().join("deck.html");
    std::fs::write(
        &html,
        r#"<deck template="chrome.potx" footers="template">
      <slide layout="Title Slide"><h1 placeholder="title">Cover</h1></slide>
    </deck>"#,
    )
    .unwrap();
    let out = dir.path().join("deck.pptx");
    let build = presentlib(&[
        "build".as_ref(),
        html.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
        "--strict".as_ref(),
        "--svg".as_ref(),
        dir.path().as_os_str(),
    ]);
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let text = paragraphs(&std::fs::read(out).unwrap(), 1);
    assert!(
        text.contains(&("Fixture Co. internal".into(), None, Some("700".into()))),
        "{text:?}"
    );
    assert!(
        text.contains(&("1".into(), None, Some("600".into()))),
        "{text:?}"
    );
    let svg = std::fs::read_to_string(dir.path().join("slide-1.svg")).unwrap();
    let dom = roxmltree::Document::parse(&svg).unwrap();
    for (label, size) in [("Fixture Co. internal", 7.0), ("1", 6.0)] {
        let font_size = dom
            .descendants()
            .find(|node| node.is_text() && node.text() == Some(label))
            .unwrap()
            .ancestors()
            .find_map(|node| node.attribute("font-size"))
            .unwrap();
        assert_eq!(font_size.parse::<f32>().unwrap(), size);
    }
}

#[test]
fn extracted_sample_tabs_survive_preview_and_rebuild_without_explicit_stops() {
    let dir = tempfile::tempdir().unwrap();
    let base = rev2_variant(
        dir.path(),
        "tabs.potx",
        &[(
            "ppt/slides/slide1.xml",
            "Sample cover headline",
            "Sample&#9;&#9;headline",
        )],
    );
    let extract = presentlib(&[
        "template".as_ref(),
        "extract-slide".as_ref(),
        base.as_os_str(),
        "1".as_ref(),
        "-o".as_ref(),
        dir.path().as_os_str(),
    ]);
    assert!(
        extract.status.success(),
        "{}",
        String::from_utf8_lossy(&extract.stderr)
    );
    let snippet = std::fs::read_to_string(dir.path().join("slide-01.html")).unwrap();
    assert!(snippet.contains("Sample&#9;&#9;headline"), "{snippet}");
    assert!(!snippet.contains("tab-stops="), "{snippet}");
    let svg = std::fs::read_to_string(dir.path().join("slide-01.svg")).unwrap();
    let dom = roxmltree::Document::parse(&svg).unwrap();
    let offset = dom
        .descendants()
        .find(|node| node.is_text() && node.text() == Some("headline"))
        .and_then(|node| {
            node.ancestors()
                .find_map(|ancestor| ancestor.attribute("dx"))
        })
        .unwrap();
    assert!(offset.parse::<f32>().unwrap() >= 72.0);
    let html = dir.path().join("deck.html");
    std::fs::write(
        &html,
        format!("<deck template=\"tabs.potx\">{snippet}</deck>"),
    )
    .unwrap();
    let out = dir.path().join("deck.pptx");
    let build = presentlib(&[
        "build".as_ref(),
        html.as_os_str(),
        "-o".as_ref(),
        out.as_os_str(),
    ]);
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let text = paragraphs(&std::fs::read(out).unwrap(), 1);
    assert!(
        text.iter().any(|(text, ..)| text == "Sample\t\theadline"),
        "{text:?}"
    );
}

#[test]
fn display_math_in_a_bound_text_slot() {
    let (pptx, _) = build_on_rev1(
        r#"<deck><slide layout="Light/Title and Content">
      <h1 placeholder="title">Series</h1>
      <p placeholder="idx:1">
        <p>Before</p>
        <math size="22">\sum_{i=1}^n i</math><p>After</p></p>
    </slide></deck>"#,
    );
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let body = doc
        .descendants()
        .find(|n| n.has_tag_name("txBody") && n.descendants().any(|t| t.text() == Some("Before")))
        .unwrap();
    let rows: Vec<_> = body
        .children()
        .filter(|n| n.has_tag_name((A_NS, "p")))
        .collect();
    assert_eq!(rows.len(), 3, "{xml}");
    assert!(rows[0].descendants().any(|n| n.text() == Some("Before")));
    assert!(rows[2].descendants().any(|n| n.text() == Some("After")));
    assert!(
        rows[1]
            .descendants()
            .any(|n| n.has_tag_name("limLoc") && n.attributes().any(|a| a.value() == "undOvr"))
    );
    let equation = rows[1];
    assert!(equation.descendants().any(|n| n.has_tag_name("oMathPara")));
    assert!(
        equation
            .descendants()
            .any(|n| n.has_tag_name("spcPct") && n.attribute("val") == Some("100000"))
    );
    assert!(
        equation
            .descendants()
            .any(|n| n.attribute("sz") == Some("2200"))
    );
}

#[test]
fn display_math_spacing_is_local_to_the_equation_paragraph() {
    let (pptx, _) = build_on_rev1(
        r#"<deck><slide layout="Light/Title and Content">
          <h1 placeholder="title">Series</h1>
          <p placeholder="idx:1">
            <p>Before</p>
            <math size="20" margin-top="7pt" margin-bottom="8pt">x</math>
            <math size="20" margin-top="1pt" style="margin-top:0.4em;margin-bottom:12px">y</math>
            <math>z</math>
            <p>After</p>
          </p>
        </slide></deck>"#,
    );
    let xml = part(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let body = doc
        .descendants()
        .find(|n| n.has_tag_name("txBody") && n.descendants().any(|t| t.text() == Some("Before")))
        .unwrap();
    let spacing = |row: roxmltree::Node<'_, '_>, name: &str| {
        row.descendants()
            .find(|n| n.has_tag_name((A_NS, name)))
            .and_then(|el| el.first_element_child())
            .filter(|el| el.has_tag_name((A_NS, "spcPts")))
            .and_then(|el| el.attribute("val"))
            .map(|val| val.parse::<i32>().unwrap())
    };
    let points: Vec<_> = body
        .children()
        .filter(|n| n.has_tag_name((A_NS, "p")))
        .map(|row| (spacing(row, "spcBef"), spacing(row, "spcAft")))
        .collect();
    assert_eq!(
        points,
        [
            (None, None),
            (Some(700), Some(800)),
            (Some(800), Some(900)),
            (Some(0), Some(0)),
            (None, None)
        ]
    );
}
