use std::process::Command;

use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;

#[test]
fn build_reports_omitted_svg_fallback_effect_without_removing_the_vector() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("deck.html");
    let output = directory.path().join("deck.pptx");
    std::fs::write(&input, r##"<deck><slide><svg viewBox="0 0 20 20" width="80" height="80"><defs><clipPath id="c"><rect width="10" height="10"/></clipPath></defs><rect width="20" height="20" fill="#369" clip-path="url(#c)"/></svg></slide></deck>"##).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .arg("build")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(build.status.success(), "{stderr}");
    assert!(
        stderr.contains("SVG PNG fallback does not fully render clip paths"),
        "{stderr}"
    );
    let package = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
    assert!(
        package
            .file_names()
            .filter_map(Result::ok)
            .any(|name| name.starts_with("ppt/media/") && name.ends_with(".svg"))
    );
}

#[test]
fn implicit_gradient_stops_agree_in_svg_and_powerpoint() {
    use std::io::{Cursor, Read};

    let source = r##"<deck><style>
        .linear { background: linear-gradient(#f00 20%, #0f0, #00f 90%) }
        .radial { background: radial-gradient(#f00 20%, #0f0, #00f 90%) }
    </style><slide><row>
        <box class="linear" width="150pt" height="70pt"><p>Linear</p></box>
        <box class="radial" width="150pt" height="70pt"><p>Radial</p></box>
    </row></slide></deck>"##;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    let svgs = presentlib_svg::render_deck_svgs(&deck, Default::default());
    assert_eq!(
        svgs[0].matches("offset=\"55.0%\"").count(),
        2,
        "{}",
        svgs[0]
    );
    let bytes = render_pptx_bytes(&deck, None).unwrap();
    let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    package
        .by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert_eq!(xml.matches("<a:gs pos=\"55000\">").count(), 2);
}

#[test]
fn compatibility_gate_reports_skipped_markup_and_css_before_writing() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("deck.html");
    let css = directory.path().join("deck.css");
    let pptx = directory.path().join("out.pptx");
    std::fs::write(
        &css,
        ".card { filter: blur(2pt) }\n.card:unsupported { color: red }\n.card { width: var(--missing) }\n",
    )
    .unwrap();
    std::fs::write(
        &input,
        r#"<deck><link rel="stylesheet" href="deck.css" />
        <slide>
          <card class="card"><unknown>Label</unknown></card>
          <icon name="rocekt" />
          <icon name="arrow_right" />
        </slide>
        </deck>"#,
    )
    .unwrap();

    let cli = env!("CARGO_BIN_EXE_presentlib");
    let strict = Command::new(cli)
        .args(["lint", "--strict"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        strict.status.success(),
        "{}",
        String::from_utf8_lossy(&strict.stderr)
    );
    for command in ["lint", "build"] {
        let mut process = Command::new(cli);
        process.args([command, "--fail-on-unsupported"]).arg(&input);
        if command == "build" {
            process.arg("-o").arg(&pptx);
        }
        let result = process.output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success(), "{stderr}");
        assert!(
            stderr.contains("error [1:1]") && stderr.contains("deck.css"),
            "{stderr}"
        );
        assert!(
            stderr.contains("error [2:") && stderr.contains("unsupported or invalid CSS selector"),
            "{stderr}"
        );
        assert!(
            stderr.contains("error [3:") && stderr.contains("unresolved or unsupported CSS value"),
            "{stderr}"
        );
        assert!(
            stderr.contains("error [slide 1 (3:") && stderr.contains("<unknown>"),
            "{stderr}"
        );
        assert!(
            stderr
                .lines()
                .any(|line| line.starts_with("error [slide 1 (4:")
                    && line.contains("Did you mean 'rocket'?")),
            "{stderr}"
        );
        assert!(!stderr.contains("arrow_right"), "{stderr}");
        assert!(!pptx.exists());
    }
}

#[test]
fn fail_on_unsupported_does_not_promote_supported_approximations() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("deck.html");
    std::fs::write(
        &input,
        r#"<deck><slide><p tab-stops="100pt">Approximation</p></slide></deck>"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_presentlib"))
        .args(["lint", "--fail-on-unsupported"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("approximated"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn css_counters_follow_document_order_and_stay_editable() {
    use std::io::{Cursor, Read};

    let source = r#"<deck><style>
        :root { counter-reset: figure 3 }
        .caption { counter-increment: figure }
        .caption::before { content: "Figure " counter(figure) ": " }
        .nested { counter-reset: figure 20 }
        .nested::before { content: "Start " counter(figure) }
        .nested::after { content: "End " counter(figure) }
        .hidden { display: none }
        .hidden p { counter-increment: figure 100 }
    </style><slide>
        <p class="caption">First</p>
        <box><box class="nested"><p class="caption">Nested</p></box></box>
        <box class="hidden"><p>Hidden</p></box>
    </slide><slide><p class="caption">Second</p></slide></deck>"#;
    let deck = layout_deck(&style_deck(&parse_deck_str(source, None).unwrap()));
    assert!(
        deck.diagnostics
            .iter()
            .all(|item| !item.message.contains("counter"))
    );
    let bytes = render_pptx_bytes(&deck, None).unwrap();
    let mut package = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut slide = |number| {
        let mut xml = String::new();
        package
            .by_name(&format!("ppt/slides/slide{number}.xml"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        xml
    };
    let first = slide(1);
    for label in ["Figure 4: ", "Start 20", "Figure 21: ", "End 21"] {
        assert!(first.contains(&format!(">{label}</a:t>")), "{label}");
    }
    assert!(slide(2).contains(">Figure 5: </a:t>"));
}
