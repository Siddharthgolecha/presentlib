use std::io::{Cursor, Read};

use presentlib_decompile::{DecompileOptions, LayoutMode, decompile_pptx_bytes};
use presentlib_ir::DiagnosticLevel;
use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};
use zip::ZipArchive;

fn read_zip_entry(bytes: &[u8], name: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("valid pptx zip");
    let mut file = zip.by_name(name).expect("zip entry exists");
    let mut s = String::new();
    file.read_to_string(&mut s).expect("utf-8 xml");
    s
}

fn read_chartex_workbook_sheet(bytes: &[u8], chart: &str) -> String {
    let mut pptx = ZipArchive::new(Cursor::new(bytes)).expect("valid pptx zip");
    let mut embedded = Vec::new();
    pptx.by_name(chart)
        .expect("chart relationship target exists")
        .read_to_end(&mut embedded)
        .expect("read embedded workbook");
    let mut workbook = ZipArchive::new(Cursor::new(embedded)).expect("valid embedded workbook");
    let mut sheet = String::new();
    workbook
        .by_name("xl/worksheets/sheet1.xml")
        .expect("workbook sheet exists")
        .read_to_string(&mut sheet)
        .expect("workbook sheet is UTF-8");
    sheet
}

#[test]
fn hidden_slides_keep_physical_links_and_start_number_round_trips() {
    let source = r##"<deck start-slide-number="17">
      <slide name="Start" notes="Talk notes"><p><slide-number /></p><a href="#slide-2">Open appendix</a>
        <zoom target="Appendix" width="220pt" height="100pt" />
      </slide>
      <slide hidden name="Appendix"><p><slide-number /></p></slide>
      <slide hidden="FaLsE"><p><slide-number /></p></slide>
    </deck>"##;
    let parsed = parse_deck_str(source, None).unwrap();
    assert_eq!(parsed.metadata.start_slide_number, Some(17));
    assert!(!parsed.slides[0].hidden);
    assert!(parsed.slides[1].hidden);
    assert!(!parsed.slides[2].hidden);

    let layout = layout_deck(&style_deck(&parsed));
    assert!(layout.slides[1].hidden);
    assert_eq!(layout.slides[0].slide_number, 17);
    assert_eq!(layout.slides[1].slide_number, 18);
    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    assert!(svgs[0].contains(">17<"), "{}", svgs[0]);
    assert!(svgs[1].contains(">18<"), "{}", svgs[1]);

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let presentation = read_zip_entry(&pptx, "ppt/presentation.xml");
    assert!(presentation.contains("firstSlideNum=\"17\""));
    let visible = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    let hidden = read_zip_entry(&pptx, "ppt/slides/slide2.xml");
    assert!(!visible.contains(" show=\"0\""));
    assert!(hidden.contains(" show=\"0\""));
    assert!(!read_zip_entry(&pptx, "ppt/slides/slide3.xml").contains(" show=\"0\""));
    assert!(visible.contains("<a:fld") && visible.contains("<a:t>17</a:t>"));
    assert!(hidden.contains("<a:fld") && hidden.contains("<a:t>18</a:t>"));
    assert!(visible.contains("sldId=\"257\""), "{visible}");
    let rels = read_zip_entry(&pptx, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("Target=\"slide2.xml\""), "{rels}");
    assert!(rels.contains("notesSlide1.xml"), "{rels}");
    assert!(!rels.contains("notesSlide17.xml"), "{rels}");

    let decompiled = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert!(decompiled.parsed_slides[1].hidden);
    assert!(
        decompiled
            .files
            .deck_html
            .contains("start-slide-number=\"17\"")
    );
    assert!(
        decompiled
            .files
            .deck_html
            .contains("<slide class=\"slide-2\" hidden")
    );
    assert!(decompiled.files.deck_html.contains("<zoom target=\"2\""));
}

#[test]
fn native_verify_reports_hidden_slides_and_start_number() {
    let work = tempfile::tempdir().unwrap();
    let source = work.path().join("deck.html");
    std::fs::write(
        &source,
        r#"<deck start-slide-number="0">
        <slide hidden="false"><p>Visible</p></slide>
        <slide hidden><p>Hidden</p></slide>
        </deck>"#,
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--fail-on-loss", "--json"])
        .arg(&source)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["slide_settings"],
        serde_json::json!({
            "start_slide_number": 0,
            "hidden_slides": [2],
            "rebuilt_start_slide_number": 0,
            "rebuilt_hidden_slides": [2],
            "preserved": true,
        })
    );
}

#[test]
fn slide_numbering_defaults_to_one_in_preview_and_presentation() {
    let deck = parse_deck_str("<deck><slide><p><slide-number /></p></slide></deck>", None).unwrap();
    assert_eq!(deck.metadata.start_slide_number, None);
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains(">1<"), "{svg}");
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let presentation = read_zip_entry(&pptx, "ppt/presentation.xml");
    assert!(!presentation.contains("firstSlideNum="));
    let slide = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(slide.contains("<a:t>1</a:t>"));
}

#[test]
fn zero_start_slide_number_round_trips_without_shifting_physical_links() {
    let deck = parse_deck_str(
        r##"<deck start-slide-number="0">
          <slide><p><slide-number /></p><a href="#slide-2">Next</a></slide>
          <slide><p><slide-number /></p></slide>
        </deck>"##,
        None,
    )
    .unwrap();
    assert_eq!(deck.metadata.start_slide_number, Some(0));

    let layout = layout_deck(&style_deck(&deck));
    assert_eq!(layout.slides[0].slide_number, 0);
    assert_eq!(layout.slides[1].slide_number, 1);
    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    assert!(svgs[0].contains(">0<"), "{}", svgs[0]);
    assert!(svgs[1].contains(">1<"), "{}", svgs[1]);

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let presentation = read_zip_entry(&pptx, "ppt/presentation.xml");
    assert!(presentation.contains("firstSlideNum=\"0\""));
    let first_slide = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(first_slide.contains("<a:t>0</a:t>"));
    let rels = read_zip_entry(&pptx, "ppt/slides/_rels/slide1.xml.rels");
    assert!(rels.contains("Target=\"slide2.xml\""), "{rels}");

    let decompiled = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert!(
        decompiled
            .files
            .deck_html
            .contains("start-slide-number=\"0\"")
    );
    assert!(decompiled.files.deck_html.contains("href=\"#slide-2\""));
}

#[test]
fn dark_theme_marks_fall_back_to_the_same_highlight_in_svg_and_powerpoint() {
    let deck = parse_deck_str(
        r#"<deck theme="dark"><slide>
          <p><mark bg="unknown-swatch">Fallback</mark> <mark>Default</mark></p>
        </slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let tree = roxmltree::Document::parse(svg).unwrap();
    let colors: Vec<_> = tree
        .descendants()
        .filter(|node| node.has_tag_name("rect") && node.attribute("rx") == Some("2"))
        .filter_map(|node| node.attribute("fill"))
        .collect();
    assert_eq!(colors, ["#665500", "#665500"]);

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    let tree = roxmltree::Document::parse(&xml).unwrap();
    let colors: Vec<_> = tree
        .descendants()
        .filter(|node| node.has_tag_name("highlight"))
        .filter_map(|node| node.first_element_child()?.attribute("val"))
        .collect();
    assert_eq!(colors, ["665500", "665500"]);
}

#[test]
fn rtl_table_visual_overlay_follows_its_cell_in_svg() {
    let deck = parse_deck_str(
        r##"<deck><slide><table dir="rtl" width="400pt" height="110pt">
          <tr><td><shape kind="ellipse" color="#009900"/></td><td>Second cell</td></tr>
        </table></slide></deck>"##,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let tree = roxmltree::Document::parse(svg).unwrap();
    let ellipse = tree
        .descendants()
        .find(|node| node.has_tag_name("ellipse"))
        .unwrap();
    let center: f32 = ellipse.attribute("cx").unwrap().parse().unwrap();
    let table = &layout.slides[0].root.children[0].rect;
    assert!((center - (table.x + table.width * 0.75)).abs() < 0.01);
}

#[test]
fn narrow_table_cell_keeps_metric_overlays_in_bounds() {
    let deck = parse_deck_str(
        r#"<deck><slide><table width="100pt" height="55pt" col-widths="1,24">
          <tr><td><data-bar value="15" max="30" track="border"/>
          <sparkline values="1,3,2"/></td><td>Wide cell</td></tr>
        </table></slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let tree = roxmltree::Document::parse(svg).unwrap();
    let overlay = |name| {
        tree.descendants()
            .find(|node| node.attribute("data-overlay") == Some(name))
            .unwrap()
    };
    for kind in ["data-bar-track", "data-bar"] {
        let width: f32 = overlay(kind).attribute("width").unwrap().parse().unwrap();
        assert_eq!(width, 0.0, "{kind}");
    }
    let xs: Vec<f32> = overlay("sparkline")
        .attribute("points")
        .unwrap()
        .split_whitespace()
        .map(|point| point.split_once(',').unwrap().0.parse().unwrap())
        .collect();
    assert_eq!(xs, vec![2.0, 2.0, 2.0]);
}

#[test]
fn decompile_keeps_native_layout_artwork_and_placeholder_bindings() {
    let source = r#"<deck>
        <layout name="Footer layout">
            <p x="40pt" y="42pt" width="450pt" height="56pt">Body prompt</p>
            <p x="40pt" y="482pt" width="450pt" height="32pt">Layout footer</p>
            <slot />
        </layout>
        <slide layout="Footer layout"><p>Prototype slide</p></slide>
    </deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let pptx = render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).unwrap();
    let mut template = presentlib_parse::parse_template(&pptx).unwrap();
    let native = template
        .layouts
        .iter_mut()
        .find(|layout| layout.name == "Footer layout")
        .unwrap();
    native
        .placeholders
        .push(presentlib_ir::TemplatePlaceholder {
            ph_type: Some("body".into()),
            ph_idx: Some("1".into()),
            x_pt: 40.0,
            y_pt: 42.0,
            width_pt: 450.0,
            height_pt: 56.0,
            text: Default::default(),
            levels: Vec::new(),
            default_text: None,
        });
    let layout_part = native.zip_path.clone();
    let entry = template
        .preserved_entries
        .iter_mut()
        .find(|entry| entry.zip_path == layout_part)
        .unwrap();
    let xml = std::str::from_utf8(&entry.bytes).unwrap();
    let shape_start = xml.find("<p:sp>").unwrap();
    let layout_xml = format!(
        "{}{}",
        &xml[..shape_start],
        xml[shape_start..].replacen(
            "<p:nvPr/>",
            r#"<p:nvPr><p:ph type="body" idx="1"/></p:nvPr>"#,
            1,
        )
    );
    entry.bytes = layout_xml.as_bytes().to_vec();

    let mut authored = parse_deck_str(
        r#"<deck><slide layout="Footer layout" show-master-artwork="false">
            <p placeholder="body" x="60pt" y="65pt">Editable body</p>
            <notes>Source slide notes</notes>
        </slide></deck>"#,
        None,
    )
    .unwrap();
    authored.template_pkg = Some(std::sync::Arc::new(template));
    let pptx = render_pptx_bytes(&layout_deck(&style_deck(&authored)), None).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("original.pptx");
    std::fs::write(&file, &pptx).unwrap();
    let output = dir.path().join("editable");
    let report = presentlib_decompile::decompile_pptx_file(
        &file,
        &output,
        &DecompileOptions {
            verify_roundtrip: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
    let roundtrip = report.roundtrip.unwrap();
    assert!(roundtrip.compile_ok, "{roundtrip:?}");
    assert_eq!(roundtrip.overall_text_retention_pct, 100.0);
    let html_path = output.join("deck.html");
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(html.contains(r#"template="assets/template.pptx""#));
    assert!(html.contains(r#"placeholder="idx:1""#));
    assert!(!html.contains("Layout footer"));
    let template_asset = std::fs::read(output.join("assets/template.pptx")).unwrap();
    let asset = ZipArchive::new(Cursor::new(template_asset)).unwrap();
    assert!(
        !asset.file_names().map(Result::unwrap).any(|name| {
            name.starts_with("ppt/slides/") || name.starts_with("ppt/notesSlides/")
        })
    );
    let rebuilt_deck = presentlib_parse::parse_deck_file(&html_path).unwrap();
    let rebuilt = render_pptx_bytes(&layout_deck(&style_deck(&rebuilt_deck)), None).unwrap();
    assert_eq!(read_zip_entry(&rebuilt, &layout_part), layout_xml);
    let slide = read_zip_entry(&rebuilt, "ppt/slides/slide1.xml");
    assert!(slide.contains(r#"<p:ph type="body" idx="1"/>"#));
    assert!(slide.contains(r#"showMasterSp="0""#));
}

#[test]
fn html5_semantics_widgets_links_lists_tables_and_advisories_compile_natively() {
    let html = r#"<!doctype html>
<deck title="HTML5 Parity" lang="en-GB" size="16:9">
  <style>
    chart {
      --gridline-color: #CBD5E1;
      --gridline-width: 1pt;
      --gridline-dash: dashed;
    }
  </style>
  <component name="info-card">
    <box class="base-card" padding="10pt">
      <slot name="title"><h4>Default Title</h4></slot>
      <slot><p>Default body</p></slot>
    </box>
  </component>
  <slide name="Overview">
    <h4>Section Heading</h4>
    <h5>Subheading</h5>
    <h6>Fine Print</h6>
    <blockquote cite="https://example.com">
      <p>Built with <kbd>Ctrl</kbd> + <small>native</small> <ins>HTML5</ins> <q>primitives</q>.</p>
    </blockquote>
    <figure>
      <progress value="70" max="100"></progress>
      <figcaption>Release completion: 70%</figcaption>
    </figure>
    <meter value="0.85" min="0" max="1" low="0.3" high="0.7" optimum="0.9"></meter>
    <fieldset>
      <legend>Checklist</legend>
      <label><input type="checkbox" checked />Native PowerPoint shapes</label>
    </fieldset>
    <dl>
      <dt>Term</dt>
      <dd>Definition</dd>
    </dl>
    <ol type="A" start="3">
      <li>Third item</li>
      <li>Fourth item</li>
    </ol>
    <p dir="rtl" lang="ar-SA">مرحبا بالعالم</p>
    <p hidden>Should not appear</p>
    <a href="https://example.com" title="Visit Example">
      <info-card id="linked-card" class="accent" data-role="cta">
        <h4 slot="title">Custom Title</h4>
        <p>Click card</p>
      </info-card>
    </a>
    <table>
      <caption>Quarterly metrics</caption>
      <colgroup><col width="40%" /><col width="60%" /></colgroup>
      <thead><tr><th scope="col">Quarter</th><th scope="col">Value</th></tr></thead>
      <tbody><tr><td>Q1</td><td>100</td></tr></tbody>
      <tfoot><tr><td>Total</td><td>100</td></tr></tfoot>
    </table>
    <canvas width="100" height="40"></canvas>
  </slide>
</deck>"#;

    let deck = parse_deck_str(html, None).expect("parse html5 deck");
    assert!(
        deck.diagnostics
            .iter()
            .any(|d| d.level == DiagnosticLevel::Advisory && d.message.contains("<canvas>")),
        "expected HTML advisory for <canvas>, got: {:?}",
        deck.diagnostics
    );

    let styled = style_deck(&deck);
    assert!(
        styled
            .diagnostics
            .iter()
            .any(|d| d.level == DiagnosticLevel::Advisory && d.message.contains("<canvas>"))
    );

    let laid = layout_deck(&styled);
    let svgs = render_deck_svgs(&laid, SvgOptions::default());
    assert_eq!(svgs.len(), 1);
    assert!(svgs[0].contains("https://example.com"));
    assert!(svgs[0].contains("Visit Example"));
    assert!(svgs[0].contains("Custom Title"));
    assert!(!svgs[0].contains("Should not appear"));

    let pptx = render_pptx_bytes(&laid, None).expect("render pptx");
    let slide1 = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(slide1.contains("a:hlinkClick"));
    assert!(slide1.contains("tooltip=\"Visit Example\""));
    assert!(slide1.contains("rtl=\"1\""));
    assert!(slide1.contains("lang=\"ar-SA\""));
    assert!(slide1.contains("type=\"alphaUcPeriod\""));
    assert!(slide1.contains("startAt=\"3\""));
    assert!(slide1.contains("lastRow=\"1\""));
    assert!(slide1.contains("Quarterly metrics"));
    assert!(!slide1.contains("Should not appear"));

    let decompiled = decompile_pptx_bytes(
        &pptx,
        &DecompileOptions {
            layout_mode: LayoutMode::Exact,
            ..Default::default()
        },
    )
    .expect("decompile pptx");
    let html_out = &decompiled.files.deck_html;
    assert!(html_out.contains("type=\"A\""));
    assert!(html_out.contains("start=\"3\""));
    assert!(html_out.contains("dir=\"rtl\""));
    assert!(html_out.contains("lang=\"ar-SA\""));
    assert!(html_out.contains("href=\"https://example.com\""));
}

#[test]
fn css_companion_features_style_widgets_lists_rtl_captions_pseudos_and_axes() {
    let html = r#"<!doctype html>
<deck title="CSS Companion Parity" size="16:9">
  <style>
    progress {
      accent-color: #10B981;
      background: #E5E7EB;
      border-radius: 2pt;
    }
    label:checked {
      accent-color: #6366F1;
    }
    ol.roman {
      list-style-type: lower-roman;
    }
    .rtl-css {
      direction: rtl;
    }
    p:dir(rtl) {
      color: #0F766E;
    }
    p:lang(ar) {
      font-weight: bold;
    }
    a:link {
      color: #2563EB;
    }
    table.bottom-cap {
      caption-side: bottom;
    }
    table.bottom-cap caption {
      color: #64748B;
    }
    chart axis[pos="left"] {
      gridline-color: #94A3B8;
      gridline-width: 1.25pt;
      gridline-dash: dashed;
    }
  </style>
  <slide name="CSS">
    <progress value="60" max="100"></progress>
    <label><input type="checkbox" checked />Styled check</label>
    <ol class="roman">
      <li>First</li>
      <li>Second</li>
    </ol>
    <p class="rtl-css">CSS RTL</p>
    <box dir="rtl"><p lang="ar-SA">مرحبا</p></box>
    <a href="https://example.com"><box><p>Linked card</p></box></a>
    <table class="bottom-cap">
      <caption>Bottom caption</caption>
      <thead><tr><th>Item</th><th>Val</th></tr></thead>
      <tbody><tr><td>A</td><td>1</td></tr></tbody>
    </table>
    <chart kind="column" categories="Q1, Q2">
      <series name="Rev" values="10, 20" />
      <axis pos="left" />
    </chart>
  </slide>
</deck>"#;

    let deck = parse_deck_str(html, None).expect("parse deck");
    let styled = style_deck(&deck);
    assert!(
        styled.diagnostics.is_empty(),
        "expected zero CSS/HTML advisories, got: {:?}",
        styled.diagnostics
    );

    let laid = layout_deck(&styled);
    let svgs = render_deck_svgs(&laid, SvgOptions::default());
    assert_eq!(svgs.len(), 1);
    let svg = &svgs[0].to_ascii_lowercase();
    assert!(svg.contains("#10b981"));
    assert!(svg.contains("#e5e7eb"));
    assert!(svg.contains("#6366f1"));
    assert!(svg.contains("stroke=\"#94a3b8\""));
    assert!(svg.contains("stroke-dasharray=\"4 3\""));

    let pptx = render_pptx_bytes(&laid, None).expect("render pptx");
    let slide1 = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(slide1.contains("val=\"10B981\""));
    assert!(slide1.contains("val=\"E5E7EB\""));
    assert!(slide1.contains("val=\"6366F1\""));
    assert!(slide1.contains("type=\"romanLcPeriod\""));
    assert!(slide1.contains("rtl=\"1\""));
    assert!(slide1.contains("val=\"64748B\""));
    assert!(slide1.contains("val=\"0F766E\""));

    let chart1 = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    assert!(chart1.contains("val=\"94A3B8\""));
    assert!(chart1.contains("<a:prstDash val=\"dash\"/>"));
}

#[test]
fn native_properties_survive_compile_and_have_static_previews() {
    let source = r#"<deck><slide show-master-artwork="false">
      <p width="300pt" height="72pt" text-columns="2" text-column-gap="14pt"
          paragraph-margin="20pt" hanging-indent="10pt" tab-stops="42pt:right">Plan</p>
      <ol width="320pt" height="70pt" animate="appear" animate-by="paragraph" numbering="decimal-paren">
        <li>Count cases</li><li>Assign a reviewer</li>
      </ol>
      <shape kind="arrow" width="100pt" height="30pt" tip-adjustment="65%" shaft-adjustment="40%"
          animate="blinds-in" animate-group="next" />
      <shape kind="rounded" width="100pt" height="30pt" corner-adjustment="15%"
          animate="fly-out" animate-group="next" />
      <connector x1="24pt" y1="300pt" x2="240pt" y2="315pt" line-cap="round"
          line-join="bevel" arrow-start="diamond" arrow-end="open" arrow-end-length="large"/>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let bytes = render_pptx_bytes(&layout, None).unwrap();
    let slide = read_zip_entry(&bytes, "ppt/slides/slide1.xml");
    for fragment in [
        r#"showMasterSp="0""#,
        r#"numCol="2""#,
        r#"marL="254000""#,
        r#"indent="-127000""#,
        r#"<a:tab pos="533400" algn="r""#,
        r#"<a:buAutoNum type="arabicParenR""#,
        r#"<p:pRg st="1" end="1""#,
        r#"filter="blinds(horizontal)""#,
        r#"nodeType="withEffect""#,
        r#"fmla="val 65000""#,
        r#"cap="rnd""#,
        "<a:bevel",
        r#"<a:headEnd type="diamond""#,
        r#"<a:tailEnd type="arrow" w="med" len="lg""#,
    ] {
        assert!(slide.contains(fragment), "missing {fragment}");
    }
    let svgs = render_deck_svgs(&layout, SvgOptions::default());
    assert!(svgs[0].contains("stroke-linecap=\"round\""));
    assert!(svgs[0].contains("marker-start"));
    assert!(svgs[0].contains("1)"));
}

#[test]
fn strict_build_checks_text_against_individual_columns() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deck.html");
    let output = dir.path().join("deck.pptx");
    let build = |source: &str| {
        std::fs::write(&input, source).unwrap();
        std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
            .args(["build", "--strict"])
            .arg(&input)
            .arg("-o")
            .arg(&output)
            .output()
            .unwrap()
    };
    let source = r#"<deck><slide><p width="240pt" height="50pt" font-size="16pt"
        text-columns="2" text-column-gap="150pt">One two six red blue gray tan green four</p>
        </slide></deck>"#;
    let overflow = build(source);
    assert!(!overflow.status.success());
    assert!(String::from_utf8_lossy(&overflow.stderr).contains("text overflows box vertically"));
    assert!(!output.exists());
    let fits = build(&source.replace("50pt", "140pt"));
    assert!(
        fits.status.success(),
        "{}",
        String::from_utf8_lossy(&fits.stderr)
    );
}

#[test]
fn native_report_distinguishes_invalid_controls_and_retains_text_controls() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deck.html");
    std::fs::write(
        &input,
        r#"<deck><slide>
        <p id="invalid" width="400pt" height="60pt" text-columns="17" animate="teleport">Invalid</p>
        <p id="tabbed" width="400pt" height="60pt" tab-stops="48pt:right">Tab</p>
        <p id="columns" width="400pt" height="80pt" text-columns="2">Columns</p>
        <p id="vertical" width="50pt" height="70pt" text-writing="vertical">Vertical</p>
        <p id="marked" width="200pt" height="40pt" bullet-char="»">Marked</p>
        <p id="numbered" width="200pt" height="40pt" numbering="upper-roman" numbering-start="1">Numbered</p>
        </slide></deck>"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
            .args(args)
            .arg(&input)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let inspect = run(&["inspect", "--native"]);
    let features = inspect["features"].as_array().unwrap();
    for (attribute, support) in [
        ("animate", "unsupported"),
        ("tab-stops", "approximated"),
        ("text-columns", "native"),
    ] {
        assert!(
            features
                .iter()
                .any(|item| item["attribute"] == attribute && item["support"] == support)
        );
    }
    for wrong in ["text-columns=17", "animate=teleport"] {
        assert!(inspect["diagnostics"].to_string().contains(wrong));
    }
    let destination = dir.path().join("verify");
    let report = run(&[
        "verify",
        "--native",
        "--json",
        "-o",
        destination.to_str().unwrap(),
    ]);
    let features = report["features"].as_array().unwrap();
    for id in ["tabbed", "columns", "vertical", "marked", "numbered"] {
        let matching: Vec<_> = features.iter().filter(|item| item["id"] == id).collect();
        assert!(
            !matching.is_empty() && matching.iter().all(|item| item["round_trip"] == "retained"),
            "{id}: {matching:?}"
        );
    }
    assert!(
        features
            .iter()
            .any(|item| item["id"] == "invalid" && item["round_trip"] == "not_measured")
    );
}

#[test]
fn quarterly_review_retains_native_controls_in_both_decompile_modes() {
    let work = tempfile::tempdir().unwrap();
    let cli = env!("CARGO_BIN_EXE_presentlib");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/guide/08-integration/extensions/deck.html");
    let run = |args: &[&str]| {
        let output = std::process::Command::new(cli)
            .args(args)
            .current_dir(work.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    };
    let source = source.to_str().unwrap();
    let report: serde_json::Value =
        serde_json::from_slice(&run(&["verify", "--native", "--json", source])).unwrap();
    assert_eq!(report["lost"], serde_json::json!({}));
    assert_eq!(report["animations"][0]["preserved"], true);
    run(&["build", source, "-o", "original.pptx"]);
    run(&["decompile", "original.pptx", "--exact", "-o", "exact"]);
    run(&["build", "exact/deck.html", "-o", "exact.pptx"]);
    let original = std::fs::read(work.path().join("original.pptx")).unwrap();
    let exact = std::fs::read(work.path().join("exact.pptx")).unwrap();
    let original = read_zip_entry(&original, "ppt/slides/slide2.xml");
    let exact = read_zip_entry(&exact, "ppt/slides/slide2.xml");
    for signature in [
        r#"marL="304800""#,
        r#"indent="-177800""#,
        "arabicParenR",
        r#"numCol="2""#,
        r#"spcCol="304800""#,
        r#"name="adj" fmla="val 18000""#,
        r#"name="adj" fmla="val 25000""#,
        r#"name="adj1" fmla="val 40000""#,
        r#"name="adj2" fmla="val 65000""#,
        r#"filter="slide(fromRight)""#,
        r#"p:pRg st="1" end="1""#,
    ] {
        assert!(
            original.contains(signature) && exact.contains(signature),
            "{signature}"
        );
    }
}

#[test]
fn static_templates_forward_geometry_and_morph_in_both_compiler_profiles() {
    use presentlib_ir::security::{CompileOptions, SecurityPolicy};

    let html = r##"<deck size="16:9"><style>.placed { background:#00aa88 }</style>
      <template id="badge"><group class="badge"><p>Badge</p></group></template>
      <template id="pair"><shape decorative width="8pt" height="8pt"/><p>Pair</p></template>
      <template id="fragment"><p>First</p><p>Second</p></template>
      <template id="named"><shape morph-id="body-id" decorative width="5pt" height="5pt"/></template>
      <slide>
        <badge id="fixed" class="placed" style="padding:4pt" x="30pt" y="42pt"
          width="160pt" height="55pt" morph-id="from-call"/>
        <pair id="pair-group" x="210pt" y="30pt" width="160pt" height="80pt"/>
        <fragment/>
        <named/>
      </slide></deck>"##;
    for security in [SecurityPolicy::trusted_local(), SecurityPolicy::untrusted()] {
        let (layout, pptx) = CompileOptions {
            security,
            ..Default::default()
        }
        .run(|| {
            let layout = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
            let pptx = render_pptx_bytes(&layout, None).unwrap();
            (layout, pptx)
        });
        assert!(layout.diagnostics.is_empty(), "{:?}", layout.diagnostics);
        let roots = &layout.slides[0].root.children;
        assert_eq!(roots.len(), 5);
        let fixed = &roots[0];
        assert_eq!(fixed.node.classes, ["badge", "placed"]);
        assert_eq!(fixed.node.tag, "group");
        assert_eq!(fixed.rect.x, 30.0);
        assert_eq!(fixed.rect.y, 42.0);
        assert_eq!(fixed.rect.width, 160.0);
        assert_eq!(fixed.rect.height, 55.0);
        assert_eq!(fixed.style.padding.top, 4.0);
        assert_eq!(roots[1].children.len(), 2);
        let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
        for name in ["!!from-call", "!!body-id"] {
            assert!(xml.contains(name), "{xml}");
        }
    }
}

#[test]
fn preview_reflows_tracked_text_and_respects_inheritance_opacity_and_entrance_state() {
    let html = r##"<deck><slide style="font-family:Arial; font-size:20pt; font-weight:700; color:#117744; line-height:24pt">
      <group><p id="tracked" width="108pt" opacity="0.4" style="letter-spacing:8pt">ABCD EFGH</p></group>
      <p style="animation-trigger:with-previous"
         animate-sequence='[{"effect":"entrance-fade"}]'>Hidden on entry</p>
      <group x="-120pt" width="100pt" allow-offslide><p>Off slide</p></group>
      <shape kind="octagon" decorative width="40pt" height="40pt"/>
    </slide></deck>"##;
    let layout = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    assert!(layout.diagnostics.is_empty(), "{:?}", layout.diagnostics);
    let tracked = &layout.slides[0].root.children[0].children[0];
    assert_eq!(tracked.style.font_family, "Arial");
    assert_eq!(tracked.style.font_size, 20.0);
    assert_eq!(tracked.style.font_weight.numeric(), 700);
    assert_eq!(tracked.style.line_height_pt, Some(24.0));
    assert_eq!(tracked.style.color.to_css(), "#117744");
    assert_eq!(layout.slides[0].animations.entry.len(), 1);
    let svg = |initial_animation_state| {
        render_deck_svgs(
            &layout,
            SvgOptions {
                initial_animation_state,
                ..Default::default()
            },
        )
        .remove(0)
    };
    let regular = svg(false);
    assert!(regular.contains("Hidden on entry"));
    let opening = svg(true);
    assert!(
        opening.contains("ABCD</text>") && opening.contains("EFGH</text>"),
        "{opening}"
    );
    assert!(opening.contains(r#"<g opacity="0.400">"#));
    assert!(!opening.contains("Hidden on entry"));
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(
        xml.contains("prst=\"octagon\"") && xml.contains("val=\"40000\""),
        "{xml}"
    );
    assert!(xml.contains("Hidden on entry"));
}

#[test]
fn blank_series_cells_keep_their_category_in_previews_and_native_charts() {
    let source = r#"<deck><slide><chart kind="line" categories="a,b,c,d,e">
        <series name="Series" values="1, , 2, , 3" />
    </chart></slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert_eq!(svg.matches(r#"r="3""#).count(), 3);
    assert!(!svg.contains("NaN"));

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let chart = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    let chart = roxmltree::Document::parse(&chart).unwrap();
    let cache = chart
        .descendants()
        .find(|node| node.has_tag_name("numCache"))
        .unwrap();
    let points: Vec<_> = cache
        .children()
        .filter(|point| point.has_tag_name("pt"))
        .map(|point| {
            (
                point.attribute("idx").unwrap(),
                point.first_element_child().unwrap().text().unwrap(),
            )
        })
        .collect();
    assert_eq!(points, [("0", "1"), ("2", "2"), ("4", "3")]);
    assert!(
        chart
            .descendants()
            .any(|n| n.has_tag_name("dispBlanksAs") && n.attribute("val") == Some("gap"))
    );

    let mut zip = ZipArchive::new(Cursor::new(&pptx)).unwrap();
    let mut workbook = Vec::new();
    zip.by_name("ppt/embeddings/chart1.xlsx")
        .unwrap()
        .read_to_end(&mut workbook)
        .unwrap();
    let sheet = read_zip_entry(&workbook, "xl/worksheets/sheet1.xml");
    let sheet = roxmltree::Document::parse(&sheet).unwrap();
    for (cell, expected) in [
        ("B2", Some("1")),
        ("B3", None),
        ("B4", Some("2")),
        ("B5", None),
        ("B6", Some("3")),
    ] {
        let value = sheet
            .descendants()
            .find(|n| n.has_tag_name("c") && n.attribute("r") == Some(cell))
            .and_then(|n| n.children().find(|n| n.has_tag_name("v")))
            .and_then(|v| v.text());
        assert_eq!(value, expected, "{cell}");
    }

    let decompiled = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert!(decompiled.files.deck_html.contains(r#"values="1,,2,,3""#));
}

#[test]
fn line_and_area_preview_fit_labels_before_skipping_at_a_uniform_interval() {
    for kind in ["line", "area"] {
        for (count, width) in [(16, 424), (176, 500)] {
            let categories = (0..count).map(|n| format!("Y{n:03}")).collect::<Vec<_>>();
            let values = vec!["1"; count].join(",");
            let source = format!(
                r#"<deck><slide><chart kind="{kind}" width="{width}pt" height="200pt"
                    categories="{}"><series values="{values}"/></chart></slide></deck>"#,
                categories.join(",")
            );
            let deck = parse_deck_str(&source, None).unwrap();
            let layout = layout_deck(&style_deck(&deck));
            let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
            let preview = roxmltree::Document::parse(svg).unwrap();
            let shown: Vec<usize> = preview
                .descendants()
                .filter(|node| node.has_tag_name("text"))
                .filter_map(|node| node.text()?.strip_prefix('Y')?.parse().ok())
                .collect();
            if count == 16 {
                assert_eq!(shown, (0..count).collect::<Vec<_>>());
            } else {
                let step = shown[1] - shown[0];
                assert!(step > 1);
                assert_eq!(shown, (0..count).step_by(step).collect::<Vec<_>>());
            }
        }
    }
}

#[test]
fn negative_columns_keep_fills_and_bottom_categories_with_hidden_references() {
    let source = r##"<deck><slide>
      <chart kind="stacked_column" width="420pt" height="280pt" categories="Bus,Rail,Tram">
        <series name="Normal" values="1,-2,3"/>
        <series name="Exception" values="1,2,-3"/>
        <ref-line value="2.5" label="Upper limit" color="#A12345"/>
        <ref-line value="-2.5" color="#A12345"/>
      </chart>
    </slide></deck>"##;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let doc = roxmltree::Document::parse(svg).unwrap();
    let category_x = |name| {
        doc.descendants()
            .find(|node| node.has_tag_name("text") && node.text() == Some(name))
            .unwrap()
            .attribute("x")
            .unwrap()
    };
    let rules: Vec<_> = doc
        .descendants()
        .filter(|node| node.has_tag_name("line") && node.attribute("stroke") == Some("#a12345"))
        .collect();
    assert_eq!(rules.len(), 2);
    for rule in rules {
        assert_eq!(rule.attribute("x1"), Some(category_x("Bus")));
        assert_eq!(rule.attribute("x2"), Some(category_x("Tram")));
    }
    let label = doc
        .descendants()
        .find(|node| node.has_tag_name("text") && node.text() == Some("Upper limit"))
        .unwrap();
    assert_eq!(label.attribute("x"), Some(category_x("Tram")));
    assert_eq!(label.attribute("text-anchor"), Some("middle"));

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let chart = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    let doc = roxmltree::Document::parse(&chart).unwrap();
    assert_eq!(chart.matches(r#"<c:invertIfNegative val="0"/>"#).count(), 2);
    let cat_axis = doc
        .descendants()
        .find(|node| node.has_tag_name("catAx"))
        .unwrap();
    assert!(
        cat_axis.children().any(|node| {
            node.has_tag_name("tickLblPos") && node.attribute("val") == Some("low")
        })
    );
    let hidden: Vec<_> =
        doc.descendants()
            .filter(|node| node.has_tag_name("legendEntry"))
            .map(|entry| {
                assert!(entry.children().any(|node| {
                    node.has_tag_name("delete") && node.attribute("val") == Some("1")
                }));
                entry
                    .children()
                    .find(|node| node.has_tag_name("idx"))
                    .unwrap()
                    .attribute("val")
                    .unwrap()
            })
            .collect();
    assert_eq!(hidden, ["2", "3"]);
    let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert_eq!(project.files.deck_html.matches("<series ").count(), 2);
    assert_eq!(project.files.deck_html.matches("<ref-line ").count(), 2);
    assert!(project.files.deck_html.contains(r#"label="Upper limit""#));
    assert!(!project.files.deck_html.contains("<data-labels "));
}

#[test]
fn line_preview_uses_one_category_font_size_at_the_last_tick() {
    let source = r#"<deck><slide>
       <chart kind="line" width="175pt" height="150pt"
              categories="P0,,,,,P5,,,,,P10,,,,,P8 26/27">
         <axis pos="bottom" label-interval="5"/>
         <series values="1,2,1,2,1,2,1,2,1,2,1,2,1,2,1,2"/>
       </chart>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let doc = roxmltree::Document::parse(svg).unwrap();
    let sizes: Vec<_> = doc
        .descendants()
        .filter(|node| {
            node.has_tag_name("text") && node.text().is_some_and(|label| label.starts_with('P'))
        })
        .filter_map(|node| node.attribute("font-size"))
        .collect();
    assert_eq!(sizes, ["10"; 4]);
    assert!(svg.contains(">P8 26/27</text>"));
}

#[test]
fn line_preview_places_default_labels_right_and_honors_explicit_above() {
    let source = r#"<deck><slide>
      <chart kind="line" width="380pt" height="220pt" categories="A,B,C">
        <series values="56,47,36" label-points="1,2"/>
      </chart>
    </slide><slide>
      <chart kind="line" width="380pt" height="220pt" categories="A,B,C">
        <series values="56,47,36" label-points="1,2"/>
        <data-labels position="above"/>
      </chart>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let slides = render_deck_svgs(&layout, SvgOptions::default());
    for (svg, explicit_above) in slides.iter().zip([false, true]) {
        let doc = roxmltree::Document::parse(svg).unwrap();
        let mut points = doc
            .descendants()
            .filter(|node| node.has_tag_name("circle"))
            .skip(1);
        for value in ["47", "36"] {
            let point = points.next().unwrap();
            let label = doc
                .descendants()
                .find(|node| node.has_tag_name("text") && node.text() == Some(value))
                .unwrap();
            let coord = |node: roxmltree::Node<'_, '_>, axis| {
                node.attribute(axis).unwrap().parse::<f32>().unwrap()
            };
            if explicit_above {
                assert_eq!(label.attribute("text-anchor"), Some("middle"));
                assert_eq!(label.attribute("x"), point.attribute("cx"));
                assert!(coord(label, "y") < coord(point, "cy"));
            } else {
                assert_eq!(label.attribute("text-anchor"), Some("start"));
                assert!(coord(label, "x") > coord(point, "cx"));
                assert!((coord(label, "y") - coord(point, "cy")).abs() < 5.0);
            }
        }
    }
}

#[test]
fn chart_axis_and_legend_styles_match_and_r2_has_a_native_layout() {
    let deck = parse_deck_str(
        r#"<deck><slide>
      <chart kind="combo" width="420pt" height="240pt" categories="A,B,C">
        <series name="Generation" kind="column" values="10,20,30">
          <trendline type="linear" display-r2 />
        </series>
        <series name="Demand" kind="line" marker="square" color="purple" values="15,22,35"/>
        <legend pos="top"/>
      </chart>
    </slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let generation = svg.find(">Generation</text>").unwrap();
    let demand = svg.find(">Demand</text>").unwrap();
    let trend = svg.find(">Linear (Generation)</text>").unwrap();
    assert!(generation < demand && demand < trend);
    let preview = roxmltree::Document::parse(svg).unwrap();
    let demand = preview
        .descendants()
        .find(|n| n.has_tag_name("text") && n.text() == Some("Demand"))
        .unwrap();
    let key = demand.prev_sibling_element().unwrap();
    assert!(key.has_tag_name("rect"));
    assert!(key.prev_sibling_element().unwrap().has_tag_name("line"));

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    for (tag, size, color) in [
        ("valAx", "850", "525252"),
        ("catAx", "1000", "525252"),
        ("legend", "900", "161616"),
        ("trendlineLbl", "850", "525252"),
    ] {
        let label = doc.descendants().find(|n| n.has_tag_name(tag)).unwrap();
        let text = label.children().find(|n| n.has_tag_name("txPr")).unwrap();
        let run = text
            .descendants()
            .find(|n| n.has_tag_name("defRPr"))
            .unwrap();
        assert_eq!(run.attribute("sz"), Some(size), "{tag}");
        let fill = run
            .descendants()
            .find(|n| n.has_tag_name("srgbClr"))
            .unwrap();
        assert_eq!(fill.attribute("val"), Some(color), "{tag}");
    }
    let manual = doc
        .descendants()
        .find(|n| n.has_tag_name("manualLayout"))
        .unwrap();
    let position = |name| {
        manual
            .children()
            .find(|n| n.has_tag_name(name))
            .unwrap()
            .attribute("val")
            .unwrap()
            .parse::<f32>()
            .unwrap()
    };
    assert!(position("x") > 0.75);
    assert!(position("y") < 0.20);
}

#[test]
fn tiny_stacked_bar_segments_keep_requested_labels() {
    let deck = parse_deck_str(
        r#"<deck><slide>
      <chart kind="stacked-bar-100" width="180pt" height="120pt" categories="France">
        <series values="5" label-points="0" format="0"/>
        <series values="95"/>
      </chart>
    </slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains(">5</text>"));
}

#[test]
fn native_radar_scatter_and_treemap_keep_the_preview_structure() {
    let deck = parse_deck_str(
        r#"<deck><slide>
      <chart kind="radar" width="200pt" height="170pt" categories="A,B,C">
        <series values="1,2,3"/>
      </chart>
      <chart kind="scatter" width="240pt" height="170pt">
        <series x="-2,0,1" values="2,-1,3"/>
        <axis pos="bottom" title="Time"/>
      </chart>
      <chart kind="treemap" width="240pt" height="170pt" show-values="true">
        <item path="Group/First" value="9"/>
        <item label="Standalone" value="7"/>
        <item path="Group/Second" value="5"/>
      </chart>
    </slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let radar = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    assert!(radar.contains(r#"<c:radarStyle val="filled"/>"#));
    let val = radar.split_once("<c:valAx>").unwrap().1;
    assert!(val.contains(r#"<c:tickLblPos val="none"/>"#));
    assert!(val.contains(r#"<c:majorTickMark val="none"/>"#));
    let scatter = read_zip_entry(&pptx, "ppt/charts/chart2.xml");
    assert_eq!(scatter.matches(r#"<c:crosses val="min"/>"#).count(), 2);
    assert!(scatter.contains(r#"sz="950" lang="en-US" b="0""#));
    let treemap = read_zip_entry(&pptx, "ppt/charts/chartEx3.xml");
    assert!(treemap.contains(r#"<cx:pt idx="2">Standalone</cx:pt>"#));
    assert_eq!(treemap.matches("<cx:dataPt ").count(), 4);
    assert!(treemap.contains("<cx:separator> · </cx:separator>"));
    let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert!(project.files.deck_html.contains(r#"label="Standalone""#));
    assert!(project.files.deck_html.contains(r#"path="Group/Second""#));
}

#[test]
fn waterfall_shares_its_scale_and_labels_decreases_below_the_bar() {
    let deck = parse_deck_str(
        r#"<deck><slide>
      <chart kind="waterfall" width="420pt" height="240pt" show-values="true" format="0">
        <item label="Start" value="382" total />
        <item label="Drop" value="-107"/>
        <item label="Finish" value="275" total />
      </chart>
    </slide></deck>"#,
        None,
    )
    .unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let preview = roxmltree::Document::parse(svg).unwrap();
    let negative = preview
        .descendants()
        .find(|node| node.has_tag_name("text") && node.text() == Some("-107"))
        .unwrap();
    let bar = negative.prev_sibling_element().unwrap();
    let coord =
        |node: roxmltree::Node<'_, '_>, attr| node.attribute(attr).unwrap().parse::<f32>().unwrap();
    assert!(bar.has_tag_name("rect"));
    assert!(coord(negative, "y") > coord(bar, "y") + coord(bar, "height"));
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let chart = read_zip_entry(&pptx, "ppt/charts/chartEx1.xml");
    assert!(chart.contains(r#"<cx:valScaling min="0" max="400" majorUnit="100"/>"#));
    let style = read_zip_entry(&pptx, "ppt/charts/style1.xml");
    let style = roxmltree::Document::parse(&style).unwrap();
    for (tag, color) in [
        ("valueAxis", "525252"),
        ("categoryAxis", "161616"),
        ("dataLabel", "161616"),
    ] {
        let label = style.descendants().find(|n| n.has_tag_name(tag)).unwrap();
        let size = label.children().find(|n| n.has_tag_name("defRPr")).unwrap();
        assert_eq!(size.attribute("sz"), Some("850"));
        let fill = label
            .descendants()
            .find(|n| n.has_tag_name("srgbClr"))
            .unwrap();
        assert_eq!(fill.attribute("val"), Some(color));
    }
}

#[test]
fn data_label_previews_wrap_and_shift_inside_the_chart_frame() {
    let source = r#"<deck><slide>
      <chart kind="line" width="450pt" height="200pt" categories="A,B,C,D">
        <series marker="none" values="20,40,55,81.7" label-points="3"
                format='"Latin America &amp; Caribbean "0.0"%"'/>
        <series marker="none" values="15,30,43,62.8" label-points="3"
                format='"South Asia "0.0"%"'/>
        <plot-area x="0.12" y="0.12" w="0.88" h="0.75"/>
      </chart>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    let doc = roxmltree::Document::parse(svg).unwrap();
    let label = doc
        .descendants()
        .find(|node| node.has_tag_name("text") && node.text() == Some("South Asia 62.8%"))
        .unwrap();
    assert_eq!(label.attribute("font-size"), Some("10"));
    let line = doc
        .descendants()
        .filter(|node| node.has_tag_name("polyline"))
        .nth(1)
        .unwrap();
    let last = line
        .attribute("points")
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap();
    let point_x: f32 = last.split_once(',').unwrap().0.parse().unwrap();
    let label_x: f32 = label.attribute("x").unwrap().parse().unwrap();
    assert!(label_x < point_x, "label must shift left to fit");

    let lines: Vec<_> = doc
        .descendants()
        .filter(|node| node.has_tag_name("tspan"))
        .filter_map(|node| node.text())
        .collect();
    assert_eq!(lines, ["Latin America &", "Caribbean 81.7%"]);

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    let chart = roxmltree::Document::parse(&xml).unwrap();
    let font_size = |node: roxmltree::Node<'_, '_>| {
        node.children()
            .find(|child| child.has_tag_name("txPr"))
            .unwrap()
            .descendants()
            .find(|child| child.has_tag_name("defRPr"))
            .unwrap()
            .attribute("sz")
            .unwrap()
            .parse::<u32>()
            .unwrap()
    };
    for tag in ["dLbls", "dLbl"] {
        let labels: Vec<_> = chart
            .descendants()
            .filter(|node| node.has_tag_name(tag))
            .map(font_size)
            .collect();
        assert_eq!(labels, [1000; 2]);
    }
}

#[test]
fn native_line_and_scatter_smoothing_round_trips_without_affecting_radar() {
    let source = r#"<deck><slide>
       <chart kind="line" categories="A,B,C">
         <series name="Straight" values="1,3,1"/>
         <series name="Curve" smooth="true" values="3,1,3"/>
       </chart>
       <chart kind="combo" categories="A,B,C">
         <series kind="column" values="1,3,1"/>
         <series kind="line" values="3,1,3"/>
       </chart>
       <chart kind="scatter">
         <series marker="none" x="1,2,3" values="1,3,1"/>
         <series smooth="true" marker="none" x="1,2,3" values="3,1,3"/>
       </chart>
       <chart kind="radar" categories="A,B,C"><series values="1,3,1"/></chart>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    for (index, expected) in [
        (1, vec!["0", "1"]),
        (2, vec!["0"]),
        (3, vec!["0", "1"]),
        (4, vec![]),
    ] {
        let xml = read_zip_entry(&pptx, &format!("ppt/charts/chart{index}.xml"));
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let actual: Vec<_> = doc
            .descendants()
            .filter(|node| node.has_tag_name("smooth"))
            .filter_map(|node| node.attribute("val"))
            .collect();
        assert_eq!(actual, expected, "chart {index}");
    }
    let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    assert_eq!(
        project.files.deck_html.matches(r#"smooth="true""#).count(),
        2
    );
    assert_eq!(
        project.files.deck_html.matches(r#"marker="none""#).count(),
        2
    );
}

#[test]
fn single_series_bar_and_column_palette_round_trips_as_point_colours() {
    for kind in ["bar", "column"] {
        let source = format!(
            r##"<deck><slide><chart kind="{kind}" categories="A,B,C"
                colors="#A12345,#218765,#132ABC"><series values="1,2,3"/></chart></slide></deck>"##
        );
        let deck = parse_deck_str(&source, None).unwrap();
        let layout = layout_deck(&style_deck(&deck));
        let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
        let pptx = render_pptx_bytes(&layout, None).unwrap();
        let xml = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
        let chart = roxmltree::Document::parse(&xml).unwrap();
        let points: Vec<_> = chart
            .descendants()
            .filter(|node| node.has_tag_name("dPt"))
            .map(|node| {
                let index = node
                    .children()
                    .find(|child| child.has_tag_name("idx"))
                    .unwrap();
                let color = node
                    .descendants()
                    .find(|child| child.has_tag_name("srgbClr"))
                    .unwrap();
                (
                    index.attribute("val").unwrap(),
                    color.attribute("val").unwrap(),
                )
            })
            .collect();
        assert_eq!(points, [("0", "A12345"), ("1", "218765"), ("2", "132ABC")]);
        for (_, hex) in points {
            assert!(
                svg.to_ascii_uppercase()
                    .contains(&format!("FILL=\"#{hex}\""))
            );
        }
        let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(
            project
                .files
                .deck_html
                .to_ascii_lowercase()
                .contains(r##"colors="#a12345,#218765,#132abc""##)
        );
    }
}

#[test]
fn horizontal_bar_reference_is_a_chart_drawing_and_survives_decompile() {
    for (kind, max, value) in [
        ("bar", 10.0, 6.0),
        ("stacked_bar", 10.0, 6.0),
        ("stacked_bar_100", 1.0, 0.6),
    ] {
        let source = format!(
            r#"<deck><slide><chart kind="{kind}" categories="Run 1,Run 2">
          <series name="A" values="1,2"/>
          <series name="B" values="2,2"/>
          <axis pos="bottom" min="0" max="{max}"/>
          <ref-line axis="bottom" value="{value}" label="Target" dashed/>
        </chart></slide></deck>"#
        );
        let deck = parse_deck_str(&source, None).unwrap();
        let layout = layout_deck(&style_deck(&deck));
        let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
        let preview = roxmltree::Document::parse(svg).unwrap();
        let line = preview
            .descendants()
            .find(|node| node.attribute("class") == Some("chart-reference-line"))
            .unwrap();
        assert_eq!(line.attribute("x1"), line.attribute("x2"));
        assert_ne!(line.attribute("y1"), line.attribute("y2"));
        assert!(svg.contains(">Target</text>"));

        let pptx = render_pptx_bytes(&layout, None).unwrap();
        let chart = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
        assert_eq!(chart.matches("<c:ser>").count(), 2);
        assert!(!chart.contains("<c:lineChart>"));
        assert!(chart.contains(r#"<c:userShapes r:id="rId2"/>"#));
        let rels = read_zip_entry(&pptx, "ppt/charts/_rels/chart1.xml.rels");
        assert!(rels.contains(r#"chartUserShapes" Target="drawing1.xml""#));
        let content_types = read_zip_entry(&pptx, "[Content_Types].xml");
        assert!(content_types.contains("drawingml.chartshapes+xml"));
        let drawing = read_zip_entry(&pptx, "ppt/charts/drawing1.xml");
        assert!(drawing.contains("<cdr:cxnSp>") && drawing.contains("<a:t>Target</a:t>"));

        let decompiled = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
        assert!(decompiled.files.deck_html.contains(&format!(
            r#"<ref-line axis="bottom" value="{value}" label="Target""#
        )));
    }
}

#[test]
fn math_font_and_align_apply_to_editable_and_preview_equations() {
    let layout = layout_deck(&style_deck(&parse_deck_str(r#"<deck><style>:root { --font-math: 'IBM Plex Math'; }</style><slide>
      <col x="40pt" y="30pt" width="280pt"><math style="text-align: right">\tfrac12+\bar{x}\xrightarrow{f}\overset{n}{y}</math></col>
      <p>Inline <m>\frac12</m></p>
    </slide></deck>"#, None).unwrap()));
    let math = &layout.slides[0].root.children[0].children[0];
    assert_eq!(math.rect.width, 280.0);
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains("IBM Plex Math"));
    assert!(!svg.contains("Georgia"));
    let xml = read_zip_entry(
        &render_pptx_bytes(&layout, None).unwrap(),
        "ppt/slides/slide1.xml",
    );
    for expected in [
        "<m:f>",
        "<m:limUpp>",
        "<m:bar>",
        "⟶",
        "typeface=\"IBM Plex Math\"",
        "<m:jc m:val=\"right\"/>",
    ] {
        assert!(xml.contains(expected), "{expected}: {xml}");
    }
}

#[test]
fn chartex_round_trip_keeps_literal_formats_and_label_color() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deck.html");
    let source = r##"<deck><slide><chart kind="waterfall" label-color="#2468AC" format='"Done"' width="420pt" height="220pt"><item label="Loss" value="-4" /></chart></slide></deck>"##;
    std::fs::write(&path, source).unwrap();
    let layout = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(
        svg.lines()
            .any(|line| line.contains(">Done</text>") && line.contains("#2468ac")),
        "{svg}"
    );
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--fail-on-loss", "-o"])
        .arg(dir.path().join("verify"))
        .arg(path)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&result.stdout);
    assert!(
        result.status.success(),
        "{report}\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        report.contains("ChartEx data label color=2468AC: 1 / 1 / 0"),
        "{report}"
    );
}

#[test]
fn math_alignment_and_group_connector_offsets_match_in_preview_and_pptx() {
    let source = r#"<deck><slide>
        <math x="40pt" y="40pt" width="300pt" height="40pt" text-align="left" morph-id="equation">E=mc^2</math>
        <math x="40pt" y="90pt" width="300pt" height="40pt" style="text-align:right">E=mc^2</math>
        <group x="200.5pt" y="150.5pt" width="200pt" height="90pt">
          <connector x1="0pt" y1="30pt" x2="90pt" y2="30pt" arrow="none" morph-id="route"/>
        </group>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(svg.contains(r#"<text x="40.00""#));
    let group = &layout.slides[0].root.children[2];
    assert_eq!(
        group.children[0].connector_points,
        Some((200.5, 180.5, 290.5, 180.5)),
    );
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let slide = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    for marker in [
        r#"<m:jc m:val="left"/>"#,
        r#"<m:jc m:val="right"/>"#,
        r#"name="!!equation""#,
        r#"name="!!route""#,
    ] {
        assert!(slide.contains(marker), "{marker}");
    }
}

#[test]
fn aligned_equation_rows_keep_native_column_tabs() {
    let source = r#"<deck><slide>
      <math>\begin{aligned}A_0&amp;=x\\A_{k+1}&amp;=y\\&amp;\quad+q\end{aligned}</math>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let bytes = render_pptx_bytes(&layout, None).unwrap();
    let slide = read_zip_entry(&bytes, "ppt/slides/slide1.xml");
    let xml = roxmltree::Document::parse(&slide).unwrap();
    let rows = xml
        .descendants()
        .find(|n| n.has_tag_name("eqArr"))
        .unwrap()
        .children()
        .filter(|n| n.has_tag_name("e"))
        .map(|row| {
            row.descendants()
                .filter(|n| n.has_tag_name("t"))
                .filter_map(|n| n.text())
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, ["A0&=x", "Ak+1&=y", "&\u{2003}+q"]);
}

#[test]
fn equation_prose_inherits_the_face_and_native_spaces_round_trip() {
    let source = r#"<deck><slide>
      <h1>Growth <m>\text{time}</m></h1>
      <p>Complexity <m>O(\sqrt{N})\ \text{time}</m></p>
      <math style="font-family:Arial">a\times b\quad \text{steps}\,f(s,a,b)\;\log n</math>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let bytes = render_pptx_bytes(&layout, None).unwrap();
    let slide = read_zip_entry(&bytes, "ppt/slides/slide1.xml");
    let xml = roxmltree::Document::parse(&slide).unwrap();
    let prose_fonts: Vec<_> = xml
        .descendants()
        .filter(|node| {
            node.has_tag_name((
                "http://schemas.openxmlformats.org/officeDocument/2006/math",
                "r",
            ))
        })
        .filter(|run| run.descendants().any(|child| child.has_tag_name("nor")))
        .filter_map(|run| {
            run.descendants()
                .find(|child| child.has_tag_name("latin"))?
                .attribute("typeface")
        })
        .collect();
    assert_eq!(prose_fonts, ["+mj-lt", "+mn-lt", "Arial"]);
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(
        svg.lines()
            .any(|line| line.contains("font-family=\"Arial\"") && line.contains(">steps</text>"))
    );
    let decompiled = decompile_pptx_bytes(&bytes, &DecompileOptions::default()).unwrap();
    let html = &decompiled.files.deck_html;
    for token in [
        r"\text{time}",
        r"\text{steps}",
        r"\quad",
        r"\,",
        r"\;",
        r"\operatorname{log}",
        "×",
    ] {
        assert!(html.contains(token), "{token} missing from {html}");
    }
}

#[test]
fn per_series_label_positions_and_selected_point_formats_rebuild() {
    let source = r#"<deck><slide><chart kind="line" width="420pt" height="220pt" categories="A,B,C">
      <data-labels position="below" visible="false"/>
      <series values="7,8,9" label-points="1" format='"L"00' label-position="above"/>
      <series values="2,3,4" label-points="1" format='"M"00'/>
    </chart></slide></deck>"#;
    let layout = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let preview = &render_deck_svgs(&layout, SvgOptions::default())[0];
    for expected in [">L08</text>", ">M03</text>"] {
        assert!(preview.contains(expected), "{expected}: {preview}");
    }
    assert!(!preview.contains(">L07</text>"));
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let project = decompile_pptx_bytes(&pptx, &DecompileOptions::default()).unwrap();
    let html = &project.files.deck_html;
    for expected in ["label-position=\"above\"", "label-position=\"below\""] {
        assert!(html.contains(expected), "{html}");
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("deck.html");
    std::fs::write(&path, source).unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "--fail-on-loss", "-o"])
        .arg(dir.path().join("verify"))
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
}

#[test]
fn borderless_codeblock_has_no_card_or_title_stroke() {
    let source = r#"<deck><slide><codeblock title="Code" style="border: none">answer = 42</codeblock></slide></deck>"#;
    let layout = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let preview = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert_eq!(
        preview
            .matches("stroke=\"none\" stroke-width=\"0.00\"")
            .count(),
        2,
        "{preview}"
    );
    let xml = read_zip_entry(
        &render_pptx_bytes(&layout, None).unwrap(),
        "ppt/slides/slide1.xml",
    );
    let doc = roxmltree::Document::parse(&xml).unwrap();
    for name in ["codeblock", "codeblock-title"] {
        let properties = doc
            .descendants()
            .find(|node| node.has_tag_name("cNvPr") && node.attribute("name") == Some(name))
            .unwrap();
        let shape = properties
            .parent_element()
            .unwrap()
            .parent_element()
            .unwrap();
        assert!(
            shape
                .children()
                .find(|node| node.has_tag_name("spPr"))
                .and_then(|props| props.children().find(|node| node.has_tag_name("ln")))
                .is_some_and(|line| line.children().any(|node| node.has_tag_name("noFill"))),
            "{name}: {xml}"
        );
    }
}

#[test]
fn chart_categories_and_label_controls_survive_native_export() {
    let source = r#"<deck><slide><chart kind="line" categories="Jan,,Mar,Apr" show-values="true">
       <series values="1,2,3,4"/>
       <axis pos="bottom" label-interval="2"/>
       <data-labels position="below"/>
    </chart></slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
    assert!(
        svg.contains(">Jan</text>") && svg.contains(">Mar</text>") && !svg.contains(">Apr</text>")
    );
    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let chart = read_zip_entry(&pptx, "ppt/charts/chart1.xml");
    assert!(chart.contains(r#"<c:tickLblSkip val="2"/>"#));
    assert!(chart.contains(r#"<c:dLblPos val="b"/>"#));
    let parsed = roxmltree::Document::parse(&chart).unwrap();
    let cache = parsed
        .descendants()
        .find(|node| {
            node.has_tag_name("strCache")
                && node
                    .ancestors()
                    .any(|ancestor| ancestor.has_tag_name("cat"))
        })
        .unwrap();
    let labels: Vec<_> = cache
        .children()
        .filter(|node| node.has_tag_name("pt"))
        .map(|point| {
            point
                .first_element_child()
                .and_then(|value| value.text())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(labels, ["Jan", "", "Mar", "Apr"]);
}

#[test]
fn native_smartart_round_trip_reports_layout_styles_and_palette() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.html");
    std::fs::write(
        &deck,
        r##"<deck><slide>
          <smartart type="steps" quick-style="outline" color-scheme="dark-outline" colors="#123456, #654321"
              width="360pt" height="140pt" alt="Two steps">
            <item>First</item><item>Second</item>
          </smartart>
        </slide></deck>"##,
    )
    .unwrap();
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native"])
        .arg(deck)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = String::from_utf8_lossy(&result.stdout);
    for expected in [
        "smartArt frame: 1 / 1 / 0",
        "layout/StepUpProcess: 1 / 1 / 0",
        "quickstyle/simple3: 1 / 1 / 0",
        "colors/accent1_4: 1 / 1 / 0",
        "smartArt palette=123456,654321: 1 / 1 / 0",
    ] {
        assert!(report.contains(expected), "{report}");
    }
}

#[test]
fn chart_presentation_controls_survive_native_verification() {
    let dir = tempfile::tempdir().unwrap();
    let source = r##"<deck><style>:root { --font-body: Liberation Serif; }</style>
      <slide><chart kind="scatter" width="450pt" height="230pt">
        <series name="Connected" color="#087654" marker="diamond" connect-points values="0.000001,0.001" x="1,2" show-values label-color="#321654" />
        <axis pos="left" scale="log" format="0E+0" />
        <ref-line value="0.0001" label="Target" label-size="16pt" />
      </chart></slide>
      <slide><chart categories="A,B" show-values width="450pt" height="230pt">
        <series name="Estimate" values="5,7"><error-bars value="2" color="#4161A1" /></series>
      </chart></slide>
      <slide><chart kind="bubble" width="450pt" height="230pt" show-values>
        <series name="Bubble" values="2,7" x="1,2" sizes="5,6" label-color="#921654" />
      </chart></slide>
    </deck>"##;
    let layout = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let previews = render_deck_svgs(&layout, SvgOptions::default());
    assert!(previews[0].contains(">1E-6<"));
    assert!(previews[0].contains("stroke-width=\"1.5\""));
    assert!(previews[0].contains("font-size=\"16\""));
    assert!(
        previews[1].contains("stroke=\"#4161A1\"") || previews[1].contains("stroke=\"#4161a1\"")
    );
    let bytes = render_pptx_bytes(&layout, None).unwrap();
    let column = read_zip_entry(&bytes, "ppt/charts/chart2.xml");
    assert!(column.contains("<c:dLblPos val=\"inBase\"/>"));
    assert!(column.contains("typeface=\"Liberation Serif\""));
    let project = decompile_pptx_bytes(&bytes, &DecompileOptions::default()).unwrap();
    assert!(
        project.files.deck_html.contains("label-size=\"16pt\""),
        "{}",
        project.files.deck_html
    );
    let path = dir.path().join("deck.html");
    std::fs::write(&path, source).unwrap();
    let report = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "-o"])
        .arg(dir.path().join("verify"))
        .arg(path)
        .output()
        .unwrap();
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let text = String::from_utf8_lossy(&report.stdout);
    for setting in [
        "scatter connects points=true",
        "axis l format=\"0E+0\"",
        "error bars axis=? direction=both type=fixedVal color=4161A1",
        "data label color=921654",
        "data label color=321654",
    ] {
        assert!(
            text.lines()
                .any(|line| line.contains(setting) && line.ends_with("1 / 1 / 0")),
            "{setting}: {text}"
        );
    }
}

#[test]
fn native_chart_report_tracks_labels_gap_and_exact_axis_units() {
    let dir = tempfile::tempdir().unwrap();
    let deck = dir.path().join("deck.html");
    std::fs::write(
        &deck,
        r##"<deck><slide>
            <chart kind="stacked_bar_100" categories="A,B" gap-width="50">
              <series name="One" values="25,40" show-values="true" format='0"%"' label-color="#123456"/>
              <series name="Two" values="75,60"/>
              <axis pos="bottom" major-interval="0.25" minor-interval="0.05"/>
            </chart>
          </slide></deck>"##,
    )
    .unwrap();
    let report = std::process::Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["verify", "--native", "-o"])
        .arg(dir.path().join("verify"))
        .arg(deck)
        .output()
        .unwrap();
    assert!(
        report.status.success(),
        "{}",
        String::from_utf8_lossy(&report.stderr)
    );
    let text = String::from_utf8_lossy(&report.stdout);
    for setting in [
        "axis b majorUnit=0.25",
        "axis b minorUnit=0.05",
        "barChart gapWidth=50",
        "series 0 data label color=123456",
        "series 0 data label format=",
        "series 0 data labels showVal=true",
    ] {
        assert!(
            text.lines()
                .any(|line| line.contains(setting) && line.ends_with("1 / 1 / 0")),
            "{setting}: {text}"
        );
    }
}

#[test]
fn table_fonts_and_empty_paragraphs_agree_in_powerpoint_and_previews() {
    let source = r#"<deck size="1920x1080"><slide>
        <p x="40pt" y="40pt" width="500pt" style="font-size: 28pt; line-height: 40pt">
          Before<br /><br />After
        </p>
        <table x="40pt" y="200pt" width="600pt" style="font-size: 32pt">
          <tr><th>Heading</th><td>Inherited <span style="font-size: 42pt">Larger</span></td></tr>
          <tr><td style="font-size: 24pt">Override</td><td>Alpha<br /><br />Omega</td></tr>
        </table>
    </slide></deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let pptx = render_pptx_bytes(&deck, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    let doc = roxmltree::Document::parse(&xml).unwrap();
    for (label, size) in [
        ("Heading", "3200"),
        ("Inherited ", "3200"),
        ("Larger", "4200"),
        ("Override", "2400"),
    ] {
        let text = doc
            .descendants()
            .find(|node| node.has_tag_name("t") && node.text() == Some(label))
            .unwrap();
        assert_eq!(
            text.parent()
                .unwrap()
                .first_element_child()
                .unwrap()
                .attribute("sz"),
            Some(size),
            "{xml}"
        );
    }
    let first = doc
        .descendants()
        .find(|node| node.has_tag_name("txBody"))
        .unwrap();
    let paragraphs: Vec<_> = first
        .children()
        .filter(|node| node.has_tag_name("p"))
        .collect();
    assert_eq!(paragraphs.len(), 3, "{xml}");
    assert!(paragraphs[1].children().all(|node| !node.has_tag_name("r")));
    let mark = paragraphs[1]
        .children()
        .find(|node| node.has_tag_name("endParaRPr"))
        .unwrap();
    assert_eq!(mark.attribute("sz"), Some("2800"));

    let svg = &render_deck_svgs(&deck, SvgOptions::default())[0];
    let svg = roxmltree::Document::parse(svg).unwrap();
    let text = |label| {
        svg.descendants()
            .find(|node| node.is_text() && node.text() == Some(label))
            .unwrap()
    };
    for (label, size) in [
        ("Heading", "32"),
        ("Inherited ", "32"),
        ("Larger", "42"),
        ("Override", "24"),
    ] {
        let actual = text(label)
            .ancestors()
            .find_map(|node| node.attribute("font-size"))
            .unwrap();
        assert_eq!(
            actual.parse::<f32>().unwrap(),
            size.parse::<f32>().unwrap(),
            "{label}"
        );
    }
    let y = |label| {
        text(label)
            .ancestors()
            .find_map(|node| node.attribute("y"))
            .unwrap()
            .parse::<f32>()
            .unwrap()
    };
    assert!((y("After") - y("Before") - 80.0).abs() < 0.01);
}

#[test]
fn tight_line_spacing_is_written_for_text_and_tables() {
    let source = r#"<deck><slide>
        <p style="font-size: 20pt; line-height: 0.9">Paragraph one<br/>Paragraph two</p>
        <table style="font-size: 20pt; line-height: 0.9"><tr><td>Cell one<br/>Cell two</td></tr></table>
        <p style="font-size: 20pt; line-height: 0pt">Minimum</p>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let laid = layout_deck(&style_deck(&deck));
    assert!(
        laid.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("below the supported minimum"))
    );
    let pptx = render_pptx_bytes(&laid, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    let document = roxmltree::Document::parse(&xml).unwrap();
    for in_table in [false, true] {
        assert!(document.descendants().any(|node| {
            node.has_tag_name("spcPct")
                && node.attribute("val") == Some("75000")
                && node.ancestors().any(|ancestor| ancestor.has_tag_name("tc")) == in_table
        }));
    }
    assert!(xml.contains(r#"<a:spcPts val="100"/>"#));
    let svg = render_deck_svgs(&laid, SvgOptions::default());
    let document = roxmltree::Document::parse(&svg[0]).unwrap();
    let baseline = |label| {
        document
            .descendants()
            .find(|node| node.is_text() && node.text() == Some(label))
            .unwrap()
            .ancestors()
            .find_map(|node| node.attribute("y"))
            .unwrap()
            .parse::<f32>()
            .unwrap()
    };
    for (first, second) in [("Paragraph one", "Paragraph two"), ("Cell one", "Cell two")] {
        assert!((baseline(second) - baseline(first) - 18.0).abs() < 0.05);
    }
}

#[test]
fn contained_pictures_use_centered_aspect_preserving_transforms() {
    let source = r#"<deck><slide>
        <img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=" fit="contain" x="10pt" y="20pt" width="300pt" height="100pt" />
        <svg viewBox="0 0 400 100" x="10pt" y="150pt" width="300pt" height="200pt"><circle cx="50" cy="50" r="40"/></svg>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let pptx = render_pptx_bytes(&layout_deck(&style_deck(&deck)), None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    for (x, y, w, h) in [(110, 20.0, 100, 100), (10, 212.5, 300, 75)] {
        let transform = format!(
            r#"<a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/>"#,
            x * 12700,
            y * 12700.0,
            w * 12700,
            h * 12700
        );
        assert!(xml.contains(&transform), "{xml}");
    }
}

#[test]
fn flex_stretched_contain_picture_stays_square_in_svg_and_powerpoint() {
    let source = r#"<deck><slide>
        <div style="display:flex; flex-direction:column; align-items:stretch; position:absolute; left:10pt; top:20pt; width:300pt; height:100pt">
            <img src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=" fit="contain" height="100pt" />
        </div>
    </slide></deck>"#;
    let laid = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let image = &laid.slides[0].root.children[0].children[0];
    assert_eq!((image.rect.width, image.rect.height), (300.0, 100.0));
    let pptx = render_pptx_bytes(&laid, None).unwrap();
    let xml = read_zip_entry(&pptx, "ppt/slides/slide1.xml");
    assert!(xml.contains(r#"<a:off x="1397000" y="254000"/><a:ext cx="1270000" cy="1270000"/>"#));
    let svg = render_deck_svgs(&laid, SvgOptions::default());
    let document = roxmltree::Document::parse(&svg[0]).unwrap();
    let image = document
        .descendants()
        .find(|node| node.has_tag_name("image"))
        .unwrap();
    for (name, value) in [
        ("x", 110.0),
        ("y", 20.0),
        ("width", 100.0),
        ("height", 100.0),
    ] {
        assert_eq!(
            image.attribute(name).unwrap().parse::<f32>().unwrap(),
            value
        );
    }
}

// This end-to-end fixture deliberately validates all three native ChartEx kinds together.
#[allow(clippy::cognitive_complexity, clippy::too_many_lines)]
#[test]
fn native_chartex_histogram_box_whisker_and_sunburst_round_trip() {
    let source = r#"<deck><slide>
      <chart kind="histogram" title="Travel times" bin-width="5">
        <series name="Minutes" values="-2,0,1,5,9,10" />
      </chart>
      <chart kind="box-whisker" title="Ward observations" quartile-method="inclusive">
        <series name="Observations" />
        <item label="Ward A" value="10" /><item label="Ward A" value="11" />
        <item label="Ward A" value="12" /><item label="Ward A" value="13" />
        <item label="Ward A" value="14" /><item label="Ward A" value="15" />
        <item label="Ward A" value="100" />
        <item label="Ward B" value="3" /><item label="Ward B" value="5" />
        <item label="Ward B" value="7" />
      </chart>
      <chart kind="sunburst" title="Sales mix" show-values="true">
        <item path="Food/Fruit/Apples" value="12" />
        <item path="Food/Fruit/Pears" value="8" />
        <item path="Food/Vegetables/Carrots" value="6" />
        <item path="Drink/Tea/Black" value="9" />
      </chart>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let layout = layout_deck(&style_deck(&deck));
    let svg = render_deck_svgs(&layout, SvgOptions::default()).remove(0);
    let preview = roxmltree::Document::parse(&svg).unwrap();
    let bins: Vec<_> = preview
        .descendants()
        .filter(|node| node.attribute("class") == Some("histogram-bin"))
        .map(|node| {
            (
                node.attribute("data-lower").unwrap(),
                node.attribute("data-upper").unwrap(),
                node.attribute("data-count").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        bins,
        [
            ("-5", "0", "1"),
            ("0", "5", "2"),
            ("5", "10", "2"),
            ("10", "15", "1")
        ]
    );
    assert!(preview.descendants().any(|node| node.attribute("class")
        == Some("box-whisker-outlier")
        && node.attribute("data-value") == Some("100")));
    let ward_a_box = preview
        .descendants()
        .find(|node| {
            node.attribute("class") == Some("box-whisker-box")
                && node.attribute("data-sample") == Some("Ward A")
        })
        .unwrap();
    assert_eq!(ward_a_box.attribute("data-q1"), Some("11.5"));
    assert_eq!(ward_a_box.attribute("data-median"), Some("13"));
    assert_eq!(ward_a_box.attribute("data-q3"), Some("14.5"));
    assert_eq!(
        preview
            .descendants()
            .filter(|node| node.attribute("class") == Some("sunburst-segment"))
            .count(),
        9,
        "{svg}"
    );

    let pptx = render_pptx_bytes(&layout, None).unwrap();
    let histogram = read_zip_entry(&pptx, "ppt/charts/chartEx1.xml");
    assert!(histogram.contains(r#"layoutId="clusteredColumn""#));
    assert!(
        histogram
            .contains("<cx:binning intervalClosed=\"l\"><cx:binSize>5</cx:binSize></cx:binning>")
    );
    assert!(histogram.contains("<cx:numDim type=\"val\"><cx:f>Sheet1!$A$2:$A$7</cx:f>"));
    let histogram_sheet = read_chartex_workbook_sheet(&pptx, "ppt/embeddings/chart1.xlsx");
    assert_eq!(histogram_sheet.matches("<c r=").count(), 7);
    for raw in ["-2", "0", "1", "5", "9", "10"] {
        assert!(
            histogram_sheet.contains(&format!("<v>{raw}</v>")),
            "{histogram_sheet}"
        );
    }

    let box_whisker = read_zip_entry(&pptx, "ppt/charts/chartEx2.xml");
    assert!(box_whisker.contains(r#"layoutId="boxWhisker""#));
    assert!(box_whisker.contains(r#"outliers="1" nonoutliers="0""#));
    assert!(box_whisker.contains(r#"quartileMethod="inclusive""#));
    assert!(box_whisker.contains("<cx:pt idx=\"6\">Ward A</cx:pt>"));
    let box_sheet = read_chartex_workbook_sheet(&pptx, "ppt/embeddings/chart2.xlsx");
    assert!(box_sheet.contains("Ward A") && box_sheet.contains("<v>100</v>"));
    assert_eq!(box_sheet.matches("<row r=").count(), 11);

    let sunburst = read_zip_entry(&pptx, "ppt/charts/chartEx3.xml");
    assert!(sunburst.contains(r#"layoutId="sunburst""#));
    assert!(sunburst.contains("<cx:numDim type=\"size\">"));
    assert!(sunburst.contains("<cx:pt idx=\"0\">Fruit</cx:pt>"));
    let sunburst_sheet = read_chartex_workbook_sheet(&pptx, "ppt/embeddings/chart3.xlsx");
    assert!(sunburst_sheet.contains("Food") && sunburst_sheet.contains("Fruit"));

    let project = decompile_pptx_bytes(
        &pptx,
        &DecompileOptions {
            extract_data_js: false,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(project.files.deck_html.contains(r#"kind="histogram""#));
    assert!(project.files.deck_html.contains(r#"bin-width="5""#));
    assert!(project.files.deck_html.contains(r#"kind="box-whisker""#));
    assert!(
        project
            .files
            .deck_html
            .contains(r#"label="Ward A" value="100""#)
    );
    assert!(project.files.deck_html.contains(r#"kind="sunburst""#));
    assert!(
        project
            .files
            .deck_html
            .contains(r#"path="Food/Fruit/Apples""#)
    );

    let work = tempfile::tempdir().unwrap();
    std::fs::write(work.path().join("styles.css"), &project.files.styles_css).unwrap();
    if let Some(css) = &project.files.exact_overrides_css {
        std::fs::write(work.path().join("exact-overrides.css"), css).unwrap();
    }
    let rebuilt = parse_deck_str(&project.files.deck_html, Some(work.path())).unwrap();
    let rebuilt = render_pptx_bytes(&layout_deck(&style_deck(&rebuilt)), None).unwrap();
    for (index, layout_name) in [(1, "clusteredColumn"), (2, "boxWhisker"), (3, "sunburst")] {
        let chart = read_zip_entry(&rebuilt, &format!("ppt/charts/chartEx{index}.xml"));
        assert!(
            chart.contains(&format!(r#"layoutId="{layout_name}""#)),
            "{chart}"
        );
    }
    let rebuilt_histogram = read_chartex_workbook_sheet(&rebuilt, "ppt/embeddings/chart1.xlsx");
    assert_eq!(rebuilt_histogram.matches("<c r=").count(), 7);
    let rebuilt_box = read_chartex_workbook_sheet(&rebuilt, "ppt/embeddings/chart2.xlsx");
    assert!(rebuilt_box.contains("Ward A") && rebuilt_box.contains("<v>100</v>"));
    let rebuilt_sunburst = read_chartex_workbook_sheet(&rebuilt, "ppt/embeddings/chart3.xlsx");
    assert!(rebuilt_sunburst.contains("Food") && rebuilt_sunburst.contains("Apples"));
}
