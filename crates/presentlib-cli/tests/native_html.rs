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
fn native_report_distinguishes_invalid_controls_and_round_trip_loss() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deck.html");
    std::fs::write(
        &input,
        r#"<deck><slide>
        <p id="invalid" width="400pt" height="60pt" text-columns="17" animate="teleport">Invalid</p>
        <p id="tabbed" width="400pt" height="60pt" tab-stops="48pt:right">Tab</p>
        <p id="columns" width="400pt" height="80pt" text-columns="2">Columns</p>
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
    assert!(
        features
            .iter()
            .any(|item| item["id"] == "tabbed" && item["round_trip"] == "lost")
    );
    assert!(
        features
            .iter()
            .any(|item| item["id"] == "invalid" && item["round_trip"] == "not_measured")
    );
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
