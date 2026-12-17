use std::io::Cursor;
use std::path::{Path, PathBuf};

use presentlib_ir::DiagnosticLevel;
use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy, read_asset};
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

#[test]
fn untrusted_decks_are_static_and_use_only_virtual_assets() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("disk.html"), "<p>Disk content</p>").unwrap();
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        virtual_assets: [
            ("slides/one.html", r#"<include src="../parts/body.html"/>"#),
            ("parts/body.html", r#"<p id="label">Virtual content</p><image src="tile.svg" width="24pt" height="24pt"/>"#),
            ("slides/deck.css", "#label { color: #163072 }"),
            ("tile.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#),
        ].into_iter().map(|(path, content)| (PathBuf::from(path), content.as_bytes().into())).collect(),
        ..CompileOptions::default()
    };
    options.run(|| {
        let html = r#"<deck><script>throw new Error('templates are disabled');</script>
          <link href="slides/deck.css" rel="stylesheet"/><slide src="slides/one.html"/></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
        assert!(svg.contains("Virtual content") && svg.contains("#163072"));
        assert!(svg.contains("data:image/svg+xml;base64,"));
        let bytes = render_pptx_bytes(&layout, None).unwrap();
        let mut pkg = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(pkg.by_name("ppt/media/image2.svg").is_ok());
        assert!(read_asset(Some(temp.path()), Path::new("disk.html")).is_err());
        assert!(
            parse_deck_str(
                r#"<deck><include src="disk.html"/></deck>"#,
                Some(temp.path())
            )
            .is_err()
        );
    });
    assert!(read_asset(Some(temp.path()), Path::new("disk.html")).is_ok());
}

#[test]
fn restricted_profiles_cannot_opt_into_external_assets_or_network_images() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let outside = temp.path().join("shared");
    std::fs::create_dir(&project).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("theme.css"), ".card { color: red }").unwrap();
    let path = Path::new("../shared/theme.css");
    assert!(read_asset(Some(&project), path).is_err());
    assert!(
        SecurityPolicy::restricted()
            .with_external_asset_root(outside.clone())
            .is_err()
    );
    assert!(
        SecurityPolicy::untrusted()
            .with_network_image_references()
            .is_err()
    );
    CompileOptions {
        security: SecurityPolicy::trusted_local()
            .with_external_asset_root(outside)
            .unwrap(),
        ..CompileOptions::default()
    }
    .run(|| assert!(read_asset(Some(&project), path).is_ok()));
    assert!(read_asset(Some(&project), path).is_err());
}

#[test]
fn compiler_budgets_apply_to_html_assets_and_archive_parts() {
    let options = CompileOptions {
        limits: ResourceLimits {
            html_depth: 2,
            asset_bytes: 4,
            zip_part_bytes: 4,
            ..ResourceLimits::default()
        },
        virtual_assets: [(PathBuf::from("deck.css"), b"six bytes".as_slice().into())].into(),
        ..CompileOptions::default()
    };
    options.run(|| {
        let html = "<deck><slide><box><box/></box></slide></deck>";
        assert!(
            parse_deck_str(html, None)
                .unwrap_err()
                .to_string()
                .contains("nesting")
        );
        assert!(read_asset(None, Path::new("deck.css")).is_err());
        let mut remaining = 1_000;
        assert!(presentlib_ir::security::read_zip_part(&b"short"[..], 2, &mut remaining).is_err());
        assert_eq!(remaining, 1_000);
    });
}

#[test]
fn related_text_files_share_the_deck_source_budget() {
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        limits: ResourceLimits {
            input_bytes: 200,
            ..ResourceLimits::default()
        },
        virtual_assets: [
            ("part.html", format!("<p>{}</p>", "text ".repeat(20))),
            (
                "first.css",
                format!("p {{ color: red }} /* {} */", "a".repeat(68)),
            ),
            (
                "second.css",
                format!("p {{ color: blue }} /* {} */", "b".repeat(68)),
            ),
        ]
        .into_iter()
        .map(|(path, content)| (PathBuf::from(path), content.into_bytes().into()))
        .collect(),
    };
    options.run(|| {
        let single = r#"<deck><slide><include src="part.html"/></slide></deck>"#;
        assert!(parse_deck_str(single, None).is_ok());

        let repeated =
            r#"<deck><slide><include src="part.html"/><include src="part.html"/></slide></deck>"#;
        let with_styles =
            r#"<deck><link href="first.css"/><link href="second.css"/><slide/></deck>"#;
        for source in [repeated, with_styles] {
            let error = parse_deck_str(source, None).unwrap_err();
            assert!(error.to_string().contains("combined deck sources"));
        }
    });
}

#[test]
fn animation_bytes_are_bounded_during_cascade_and_paragraph_layout() {
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        limits: ResourceLimits {
            input_bytes: 4096,
            ..ResourceLimits::default()
        },
        ..CompileOptions::default()
    };
    options.run(|| {
        let source = |text: &str| {
            format!(
                "<deck><style>p {{ animation: pptx-entrance-fade }}</style><slide>{text}</slide></deck>"
            )
        };
        let normal = parse_deck_str(&source("<p>First</p><p>Second</p>"), None).unwrap();
        let layout = layout_deck_with(&style_deck(&normal), LayoutOptions::default());
        assert_eq!(layout.slides[0].animations.effects().count(), 2);

        let wide = parse_deck_str(&source(&"<p>Agenda</p>".repeat(40)), None).unwrap();
        let styled = style_deck(&wide);
        assert!(styled.diagnostics.iter().any(|diagnostic| {
            diagnostic.level == DiagnosticLevel::Error
                && diagnostic.message.contains("deck animation byte limit")
        }));

        let paragraphs = format!(
            "<ol style='animation:pptx-entrance-fade; animation-build:paragraph'>{}</ol>",
            "<li>Agenda item</li>".repeat(40)
        );
        let deck = parse_deck_str(&source(&paragraphs), None).unwrap();
        let styled = style_deck(&deck);
        assert!(styled.diagnostics.iter().all(|d| d.level != DiagnosticLevel::Error));
        let layout = layout_deck_with(&styled, LayoutOptions::default());
        assert!(layout.slides[0].animations.is_empty());
        assert!(layout.diagnostics.iter().any(|diagnostic| {
            diagnostic.level == DiagnosticLevel::Error
                && diagnostic.slide == Some(1)
                && diagnostic.message.contains("timeline limit")
        }));
    });
}

#[test]
fn restricted_layout_does_not_call_the_host_diagram_provider() {
    use presentlib_layout::diagram::{DiagramProvider, DiagramRequest, RenderedDiagram};
    use presentlib_layout::layout_deck_with_diagram_provider;

    struct Provider;
    impl DiagramProvider for Provider {
        fn render(&self, _: &str, _: &DiagramRequest<'_>) -> Result<RenderedDiagram, String> {
            panic!("restricted input reached an external provider");
        }
    }

    CompileOptions {
        security: SecurityPolicy::restricted(),
        ..CompileOptions::default()
    }
    .run(|| {
        let deck = parse_deck_str(
            r#"<deck><slide><diagram engine="custom">A to B</diagram></slide></deck>"#,
            None,
        )
        .unwrap();
        let layout = layout_deck_with_diagram_provider(
            &style_deck(&deck),
            LayoutOptions::default(),
            Some(&Provider),
        );
        assert!(layout.diagnostics.iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("external diagram providers are disabled")
        }));
    });
}

#[test]
fn static_slot_billion_laughs_and_table_and_grid_amplifications_are_bounded() {
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        ..CompileOptions::default()
    };
    options.run(|| {
        // 1. Static component <slot> exponential amplification ("billion laughs")
        let mut bomb = String::from("<deck>");
        for i in 0..19 {
            bomb.push_str(&format!(
                "<component name=\"c{i}\"><c{}><slot/><slot/></c{}></component>",
                i + 1,
                i + 1
            ));
        }
        bomb.push_str("<component name=\"c19\"><slot/><slot/></component>");
        bomb.push_str("<slide><c0><p>a</p></c0></slide></deck>");
        assert!(parse_deck_str(&bomb, None).is_err());

        // 2. Unbounded colspan / rowspan / prime-LCM nested tables / grid columns
        let table_html = r#"<deck><slide>
            <table><tr><td colspan="99999999" rowspan="99999999">x</td></tr></table>
            <grid columns="99999999"><p>a</p></grid>
        </slide></deck>"#;
        let deck = parse_deck_str(table_html, None).unwrap();
        let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        assert_eq!(laid.slides.len(), 1);

        let primes = [2, 3, 5, 7, 11, 13, 17, 19, 23];
        let mut nested = String::from("<deck><slide><table>");
        for p in primes {
            let tds = "<td>x</td>".repeat(p);
            nested.push_str(&format!("<tr><td><table><tr>{tds}</tr></table></td></tr>"));
        }
        nested.push_str("</table></slide></deck>");
        assert!(parse_deck_str(&nested, None).is_ok());
    });
}

#[test]
fn selector_backtracking_and_cumulative_include_depth_are_bounded() {
    // 1. Exponential selector backtracking completes rapidly
    let mut rules = String::from("a");
    for _ in 0..25 {
        rules.push_str(" ~ a");
    }
    let siblings = "<box class='a'/>".repeat(50);
    let html =
        format!("<deck><style>{rules} {{ color: red; }}</style><slide>{siblings}</slide></deck>");
    let deck = parse_deck_str(&html, None).unwrap();
    let _ = style_deck(&deck);

    // 2. Cumulative <include> nesting depth exceeds limit
    let mut virtual_assets = std::collections::BTreeMap::new();
    let nested = format!("{}<p>x</p>{}", "<div>".repeat(80), "</div>".repeat(80));
    virtual_assets.insert(PathBuf::from("part.html"), nested.into_bytes().into());
    CompileOptions {
        security: SecurityPolicy::untrusted(),
        virtual_assets,
        ..CompileOptions::default()
    }
    .run(|| {
        let deep = format!(
            "<deck><slide>{}<include src=\"part.html\"/>{}</slide></deck>",
            "<div>".repeat(40),
            "</div>".repeat(40)
        );
        assert!(parse_deck_str(&deep, None).is_err());
    });
}

#[test]
fn svg_and_pptx_outputs_escape_preview_font_face_and_bound_svg_rasterizer() {
    // 1. @font-face CSS breakout and non-font asset are rejected
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        virtual_assets: [(
            PathBuf::from("notfont.ttf"),
            b"not-a-font-payload".as_slice().into(),
        )]
        .into(),
        ..CompileOptions::default()
    };
    options.run(|| {
        let html = r#"<deck>
            <style>@font-face { font-family: "x'; background: url(https://evil.example/); /*"; src: url("notfont.ttf"); }</style>
            <slide><p>hello</p></slide>
        </deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
        assert!(!svg.contains("https://evil.example/"));
    });

    // 2. Huge coordinates in inline <svg> fallback rasterizer do not hang PPTX export
    let big_svg = r##"<deck><slide>
        <svg width="50pt" height="50pt" viewBox="0 0 100 100">
            <line x1="-1e20" y1="50" x2="1e20" y2="50" stroke="#000" stroke-width="1e9"/>
        </svg>
    </slide></deck>"##;
    let deck = parse_deck_str(big_svg, None).unwrap();
    let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    assert!(render_pptx_bytes(&laid, None).is_ok());

    // 3. Treemap deep hierarchy completes safely in SVG and is rejected by ChartEx validation in PPTX
    let deep_path = "a/".repeat(25) + "leaf";
    let treemap = format!(
        "<deck><slide><chart kind=\"treemap\"><item label=\"x\" value=\"10\" path=\"{deep_path}\"/></chart></slide></deck>"
    );
    let deck = parse_deck_str(&treemap, None).unwrap();
    let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    assert_eq!(render_deck_svgs(&laid, SvgOptions::default()).len(), 1);
    let bytes = render_pptx_bytes(&laid, None).unwrap();
    let mut pkg = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    assert!(pkg.by_name("ppt/charts/chartEx1.xml").is_err());
}

#[test]
fn taffy_grid_auto_line_non_finite_and_pre_zero_font_never_crash() {
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        ..CompileOptions::default()
    };
    options.run(|| {
        // 1. Taffy grid negative-implicit placement bug (`auto / 1`)
        // 2. Non-finite grid dimensions & extreme fr tracks (`find_size_of_fr` loop guard)
        // 3. Multi-line `white-space: pre` with multi-byte UTF-8 and zero `font-size`
        // 4. Huge `box-shadow` clamped in SVG filter region
        // 5. Extreme `<ol>` / `<ul>` integers and timeline item counts
        let html = format!(
            r##"<deck><slide>
                <grid><box style="grid-column: auto / 1; grid-row: 1"><p>ok</p></box></grid>
                <grid style="width: NaNpt; grid-template-columns: 1fr"><box>a</box></grid>
                <grid style="width: 1e38in; grid-template-columns: 1e38fr 1e38fr"><box>b</box></grid>
                <row><grid style="grid-template-columns: 1fr"><svg viewbox="0 0 inf inf"><rect width="10" height="10"/></svg></grid></row>
                <p style="white-space: pre">{}</p>
                <p style="font-size: 0pt; line-height: 20pt">invisible</p>
                <box width="100pt" height="100pt" style="background:#000; box-shadow: 10000pt 0 10000pt #000"/>
                <ol reversed start="-2147483648"><li>A</li><li>B</li></ol>
                <ol><li value="2147483647">A</li><li>B</li></ol>
                <ul indent="-1e30pt"><li>C</li></ul>
                <smartart type="timeline" gap="inf">{}</smartart>
                <chart kind="pie" values="NaN, 10, 20"/>
                <chart kind="bubble"><series values="10,20" sizes="-5, NaN"/></chart>
                <chart kind="column"><axis pos="left" min="1e17" max="1e17" major-interval="1"/><series values="1e17"/></chart>
                <chart kind="waterfall"><item label="A"/></chart>
            </slide></deck>"##,
            "é\na\n€b",
            "<item>step</item>".repeat(20)
        );
        let deck = parse_deck_str(&html, None).unwrap();
        let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        assert!(!svgs[0].contains("NaN"));
        assert!(!svgs[0].contains("stdDeviation=\"5000"));
        assert!(render_pptx_bytes(&laid, None).is_ok());
    });
}

#[test]
fn component_slot_depth_multiplication_style_budget_and_css_caps_are_enforced() {
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        ..CompileOptions::default()
    };
    options.run(|| {
        // 1. Nested component `<slot>` depth multiplication rejected instead of stack overflow
        let wrap1 = format!(
            "<component name=\"w1\">{}<slot/>{}</component>",
            "<div>".repeat(30),
            "</div>".repeat(30)
        );
        let wrap2 = format!(
            "<component name=\"w2\">{}<slot/>{}</component>",
            "<w1>".repeat(10),
            "</w1>".repeat(10)
        );
        let slide = format!("{}<p>x</p>{}", "<w2>".repeat(6), "</w2>".repeat(6));
        let slot_deep = format!("<deck>{wrap1}{wrap2}<slide>{slide}</slide></deck>");
        assert!(parse_deck_str(&slot_deep, None).is_err());

        // 2. `<style>` passthrough inside static component expansion respects byte budget
        let big_css = "/*x*/".repeat(250_000);
        let style_bomb = format!(
            "<deck><component name=\"s\"><style>{big_css}</style><p>s</p></component><slide>{}</slide></deck>",
            "<s/>".repeat(10)
        );
        assert!(parse_deck_str(&style_bomb, None).is_err());

        // 3. `dedent_code` on many leading blank lines finishes fast (O(N))
        let pre_html = format!("<deck><slide><pre>{}ok</pre></slide></deck>", "\n".repeat(40_000));
        assert!(parse_deck_str(&pre_html, None).is_ok());

        // 4. CSS custom property doubling + deep nested overrides stay bounded
        let mut root_vars = String::from(":root { --v0: \"AAAAAAAA\"; ");
        for i in 1..=9 {
            root_vars.push_str(&format!("--v{i}: var(--v{}) var(--v{}); ", i - 1, i - 1));
        }
        for i in 0..400 {
            root_vars.push_str(&format!("--p{i}: var(--v9); "));
        }
        root_vars.push('}');
        let nested_divs = format!(
            "{}<p style=\"color: var(--p0, red)\">x</p>{}",
            "<div style=\"--x: 1\">".repeat(40),
            "</div>".repeat(40)
        );
        let var_html = format!("<deck><style>{root_vars}</style><slide>{nested_divs}</slide></deck>");
        let deck = parse_deck_str(&var_html, None).unwrap();
        let _ = style_deck(&deck);

        // 5. Generated `content: attr(...)` stays capped cleanly
        let gen_attr = "A".repeat(70_000);
        let gen_html = format!(
            "<deck><style>p::before {{ content: attr(data-x) attr(data-x); }}</style><slide><p data-x=\"{gen_attr}\">hi</p></slide></deck>"
        );
        let deck = parse_deck_str(&gen_html, None).unwrap();
        let _ = style_deck(&deck);

        // 7. Repeated `<header>` across slides hits lowered byte budget cleanly
        let header_blob = "H".repeat(200_000);
        let many_slides = format!(
            "<deck><header><p>{header_blob}</p></header>{}</deck>",
            "<slide><p>s</p></slide>".repeat(200)
        );
        assert!(parse_deck_str(&many_slides, None).is_err());
    });

    // 6. Scripted <style> passthrough & mid-string interpolation budget
    let big_script_css = "/*y*/".repeat(250_000);
    let script_style = format!(
        "<deck><slide><div p-for=\"i in 60\"><style>{big_script_css}</style></div></slide></deck>"
    );
    assert!(parse_deck_str(&script_style, None).is_err());

    let interp = r#"<deck><script>export const big = "A".repeat(2_000_000);</script><slide><p>"#
        .to_string()
        + &"{{ big }}".repeat(50)
        + "</p></slide></deck>";
    assert!(parse_deck_str(&interp, None).is_err());
}

#[test]
fn nested_table_box_overlays_preserve_inner_shapes_without_exponential_clone() {
    let html = format!(
        "<deck><slide><table><tr><td>{}<shape kind=\"ellipse\" color=\"#00aa00\"/>{}</td></tr></table></slide></deck>",
        "<box>".repeat(20),
        "</box>".repeat(20)
    );
    let deck = parse_deck_str(&html, None).unwrap();
    let laid = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
    let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
    assert!(svg.contains("<ellipse"));
}
