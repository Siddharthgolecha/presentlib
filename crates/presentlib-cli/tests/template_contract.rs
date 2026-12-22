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
#[ignore = "plan step 9: decompile a content placeholder whose frame comes from the master"]
fn decompile_keeps_body_text_in_a_master_framed_content_placeholder() {
    // `Title and Content` has an untyped `idx="1"` slot with no frame of its own; the frame comes
    // from the master's body placeholder. Today decompile drops the bound list ("placeholder
    // binding omitted (idx:1): shape could not be recovered") and its text with it, while the
    // round-trip report still says 100% text retention.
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

#[test]
#[ignore = "plan step 3: unbound flow content lays out in the free content region"]
fn unbound_flow_content_clears_the_title() {
    // Today the box lands at (0, 0) across the full width, over the title band and the logo.
    let xml = part(&build_probe(1), "ppt/slides/slide7.xml");
    let box_shape = xml
        .split("<p:sp>")
        .find(|shape| shape.contains(r#"name="box""#))
        .expect("slide 7 has the flow box");
    let y: i64 = box_shape
        .split("<a:off ")
        .nth(1)
        .and_then(|rest| rest.split("y=\"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .and_then(|value| value.parse().ok())
        .expect("box has an offset");
    // The title band ends at 92 pt (28 + 64) in rev 1.
    assert!(y >= 92 * 12_700, "flow box starts at y = {} pt", y / 12_700);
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
