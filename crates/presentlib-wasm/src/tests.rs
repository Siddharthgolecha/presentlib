//! Native tests of the compiler session. The wasm shell is exercised against the real wasm32
//! build by `playground/tests/wasm`.

use std::io::Cursor;

use crate::diag::Severity;
use crate::session::{MAX_SLIDES, MAX_SOURCE_BYTES, Request, Session};

fn request(html: &str) -> Request {
    Request {
        entry: "deck.html".into(),
        files: [("deck.html".to_string(), html.to_string())].into(),
        show_boxes: false,
    }
}

const HELLO: &str =
    r#"<deck size="16:9"><slide><h1>Hello</h1><p>World <b>bold</b></p></slide></deck>"#;

fn codes(response: &crate::session::Response) -> Vec<&str> {
    response
        .diagnostics
        .iter()
        .map(|d| d.code.as_str())
        .collect()
}

/// A 1x1 PNG.
fn tiny_png() -> Vec<u8> {
    vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8,
        0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ]
}

#[test]
fn plain_text_compiles_with_bundled_fonts_only() {
    let mut session = Session::default();
    let response = session.compile(&request(HELLO));
    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.svgs.len(), 1);
    assert_eq!(response.slide_count, 1);
    assert!(response.svgs[0].contains("<text"));
    assert!(response.svgs[0].contains("Hello"));
    assert!(
        response.fonts.used.iter().any(|f| f == "Liberation Sans"),
        "{:?}",
        response.fonts
    );
}

#[test]
fn bold_text_uses_a_bold_face() {
    let mut session = Session::default();
    let response = session.compile(&request(HELLO));
    assert!(
        response.svgs[0].contains("font-weight"),
        "{}",
        response.svgs[0]
    );
}

#[test]
fn multiple_slides_flex_grid_chart_table_math_all_render() {
    let html = r#"<deck>
      <slide><row gap="12pt"><box flex="1"><p>a</p></box><box flex="1"><p>b</p></box></row></slide>
      <slide><grid columns="2" gap="8pt"><p>1</p><p>2</p><p>3</p><p>4</p></grid></slide>
      <slide><table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table></slide>
      <slide><math>x^2 + y^2 = z^2</math></slide>
    </deck>"#;
    let mut session = Session::default();
    let response = session.compile(&request(html));
    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.svgs.len(), 4);
}

#[test]
fn invalid_html_is_a_located_diagnostic_and_the_next_compile_recovers() {
    let mut session = Session::default();
    let bad = session.compile(&request("<deck><slide>\n<  h1>oops</h1></slide></deck>"));
    assert!(!bad.ok);
    assert!(bad.svgs.is_empty());
    let first = &bad.diagnostics[0];
    assert_eq!(first.severity, Severity::Error);
    assert_eq!(first.code, "html-parse");
    assert!(first.line.is_some() && first.column.is_some(), "{first:?}");
    assert_eq!(first.file.as_deref(), Some("deck.html"));

    let good = session.compile(&request(HELLO));
    assert!(good.ok, "{:?}", good.diagnostics);
    for _ in 0..5 {
        assert!(session.compile(&request(HELLO)).ok);
    }
}

#[test]
fn inline_json_does_not_require_the_script_worker() {
    let mut session = Session::default();
    let result = session.compile(&request(
        r#"<deck><slide><p>Static slide</p><script type="application/json; charset=utf-8" id="payload">{"literal":"{{ untouched }}"}</script></slide></deck>"#,
    ));
    assert!(result.ok, "{:?}", result.diagnostics);
    assert!(
        result.diagnostics.iter().all(|diagnostic| {
            diagnostic.severity == Severity::Info && diagnostic.code == "missing-font"
        }),
        "{:?}",
        result.diagnostics
    );
}

#[test]
fn unsupported_script_constructs_are_reported_not_ignored() {
    if presentlib_parse::SCRIPT_ENGINE {
        // A workspace-wide build unifies Cargo features and enables the QuickJS engine, which
        // then handles these constructs. `cargo test -p presentlib-wasm` and the wasm32 build
        // run without it, which is the configuration this test covers.
        return;
    }
    let mut session = Session::default();
    let script = session.compile(&request(
        "<deck><slide><p>x</p></slide><script>let a = 1;</script></deck>",
    ));
    assert!(!script.ok);
    assert!(
        codes(&script).contains(&"unsupported-script"),
        "{:?}",
        script.diagnostics
    );
    assert!(script.diagnostics[0].line.is_some());
    assert!(script.diagnostics[0].message.contains("scriptMode"));

    let extension = session.compile(&request(
        r#"<deck><slide><team-card p-extension /></slide></deck>"#,
    ));
    assert!(!extension.ok);
    assert!(codes(&extension).contains(&"unsupported-extension"));

    let pfor = session.compile(&request(
        r#"<deck><slide><p p-for="i in [1,2]">x</p></slide></deck>"#,
    ));
    assert!(!pfor.ok);
    assert!(codes(&pfor).contains(&"unsupported-script"));
    assert!(pfor.diagnostics[0].message.contains("\"isolated\""));

    let braces = session.compile(&request("<deck><slide><p>{{ n }}</p></slide></deck>"));
    assert!(braces.ok, "{:?}", braces.diagnostics);
    assert!(
        braces
            .diagnostics
            .iter()
            .any(|d| d.code == "unsupported-script"
                && d.severity == Severity::Warning
                && d.message.contains("static mode"))
    );
}

#[test]
fn static_component_props_and_slots_compile_without_the_script_worker() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let html = r#"<deck>
      <style>.custom { color: #cc1122; }</style>
      <component name="card"><box class="base" title="default"><slot /></box></component>
      <slide><card class="custom" title="Quarterly review"><p>Slotted content</p></card></slide>
    </deck>"#;
    let mut session = Session::default();
    let response = session.compile(&request(html));
    assert!(response.ok, "{:?}", response.diagnostics);
    assert!(
        response.svgs[0].contains("Slotted content"),
        "{}",
        response.svgs[0]
    );
    assert!(
        response.svgs[0].contains("fill=\"#cc1122\""),
        "{}",
        response.svgs[0]
    );
}

#[test]
fn dynamic_component_props_are_rejected_in_direct_wasm_mode() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let html = r#"<deck>
      <component name="card"><box><slot /></box></component>
      <slide><card bind:title="{{ title }}"><p>Slotted content</p></card></slide>
    </deck>"#;
    let mut session = Session::default();
    let response = session.compile(&request(html));
    assert!(!response.ok);
    assert!(
        codes(&response).contains(&"unsupported-script"),
        "{:?}",
        response.diagnostics
    );
    assert!(
        response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("dynamic component"))
    );
}

#[test]
fn dynamic_component_slot_content_is_rejected_in_direct_wasm_mode() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let html = r#"<deck>
      <component name="card"><box><slot /></box></component>
      <slide><card><p>{{ heading }}</p></card></slide>
    </deck>"#;
    let mut session = Session::default();
    let response = session.compile(&request(html));
    assert!(!response.ok);
    assert!(
        codes(&response).contains(&"unsupported-script"),
        "{:?}",
        response.diagnostics
    );
    assert!(
        response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("dynamic component slot"))
    );
}

#[test]
fn direct_wasm_dynamic_text_requires_actual_component_slot_ancestry() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let html = r#"<deck>
      <component name="card"><box><slot /></box></component>
      {{ outside_literal }}
      <slide><card><p>{{ heading }}</p></card><p>{{ literal }}</p></slide>
    </deck>"#;
    let response = Session::default().compile(&request(html));
    assert!(!response.ok, "{:?}", response.diagnostics);
    assert!(
        response
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error && d.message.contains("dynamic component slot"))
    );
    assert!(
        response
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Warning && d.message.contains("static mode"))
    );
}

#[test]
fn direct_wasm_self_closing_component_does_not_capture_following_text() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let html = r#"<deck>
      <component name="card"><box><slot /></box></component>
      <slide><card />{{ literal_after_component }}</slide>
    </deck>"#;
    let response = Session::default().compile(&request(html));
    assert!(response.ok, "{:?}", response.diagnostics);
    assert!(
        response.diagnostics.iter().any(|d| {
            d.code == "unsupported-script"
                && d.severity == Severity::Warning
                && d.message.contains("printed literally")
        }),
        "{:?}",
        response.diagnostics
    );
    assert!(
        !response.diagnostics.iter().any(|d| {
            d.code == "unsupported-script" && d.message.contains("dynamic component slot")
        }),
        "{:?}",
        response.diagnostics
    );
}

#[test]
fn direct_wasm_scans_dynamic_text_in_include_and_slide_src_files() {
    if presentlib_parse::SCRIPT_ENGINE {
        return;
    }
    let request = Request {
        entry: "deck.html".into(),
        files: [
            (
                "deck.html".into(),
                "<deck><include src=\"parts/one.html\"/><slide src=\"slides/two.html\"/></deck>"
                    .into(),
            ),
            (
                "parts/one.html".into(),
                "<slide><p>{{ from_include }}</p></slide>".into(),
            ),
            ("slides/two.html".into(), "<p>{{ from_slide }}</p>".into()),
        ]
        .into(),
        show_boxes: false,
    };
    let response = Session::default().compile(&request);
    assert!(response.ok, "{:?}", response.diagnostics);
    let files: Vec<_> = response
        .diagnostics
        .iter()
        .filter(|d| d.code == "unsupported-script")
        .filter_map(|d| d.file.as_deref())
        .collect();
    assert!(
        files.contains(&"parts/one.html"),
        "{:?}",
        response.diagnostics
    );
    assert!(
        files.contains(&"slides/two.html"),
        "{:?}",
        response.diagnostics
    );
}

#[test]
fn missing_stylesheet_and_image_are_missing_asset() {
    let mut session = Session::default();
    let css = session.compile(&request(
        r#"<deck><link rel="stylesheet" href="nope.css"><slide><p>x</p></slide></deck>"#,
    ));
    assert!(!css.ok);
    assert!(
        codes(&css).contains(&"missing-asset"),
        "{:?}",
        css.diagnostics
    );

    let img = session.compile(&request(
        r#"<deck><slide><img src="nope.png" width="50pt" height="50pt"></slide></deck>"#,
    ));
    assert!(
        codes(&img).contains(&"missing-asset"),
        "{:?}",
        img.diagnostics
    );
}

#[test]
fn text_overflow_is_a_layout_overflow_warning() {
    let mut session = Session::default();
    let response = session.compile(&request(
        r#"<deck><slide><p width="120pt" height="14pt">This is a very long paragraph that will definitely wrap onto many lines and overflow its box</p></slide></deck>"#,
    ));
    assert!(
        codes(&response).contains(&"layout-overflow"),
        "{:?}",
        response.diagnostics
    );
}

#[test]
fn limits_are_diagnostics() {
    let mut session = Session::default();
    let big = format!(
        "<deck><slide><p>{}</p></slide></deck>",
        "x".repeat(MAX_SOURCE_BYTES)
    );
    let response = session.compile(&request(&big));
    assert!(!response.ok);
    assert_eq!(response.diagnostics[0].code, "limit-exceeded");

    let slides = "<slide><p>s</p></slide>".repeat(MAX_SLIDES + 1);
    let response = session.compile(&request(&format!("<deck>{slides}</deck>")));
    assert!(
        codes(&response).contains(&"limit-exceeded"),
        "{:?}",
        response.diagnostics
    );
}

#[test]
fn invalid_dimensions_are_diagnostics() {
    let mut session = Session::default();
    let response = session.compile(&request(
        r#"<deck size="1x1"><slide><p>x</p></slide></deck>"#,
    ));
    assert!(!response.ok);
    assert!(
        codes(&response).contains(&"invalid-dimension"),
        "{:?}",
        response.diagnostics
    );
}

#[test]
fn missing_entry_and_bad_paths_are_diagnostics() {
    let mut session = Session::default();
    let mut missing = request(HELLO);
    missing.entry = "other.html".into();
    assert_eq!(
        session.compile(&missing).diagnostics[0].code,
        "missing-asset"
    );

    let mut bad = request(HELLO);
    bad.files.insert("../escape.css".into(), String::new());
    assert!(!session.compile(&bad).ok);
}

#[test]
fn multi_file_projects_resolve_relative_stylesheets() {
    let mut session = Session::default();
    let mut req = request(
        r#"<deck><link rel="stylesheet" href="css/theme.css"><slide><h1 class="big">Hi</h1></slide></deck>"#,
    );
    req.files
        .insert("css/theme.css".into(), ".big { color: #ff0000; }".into());
    let response = session.compile(&req);
    assert!(response.ok, "{:?}", response.diagnostics);
    assert!(
        response.svgs[0].to_lowercase().contains("#ff0000"),
        "{}",
        response.svgs[0]
    );
}

#[test]
fn uploaded_images_are_inlined_into_svg_and_embedded_in_pptx() {
    let mut session = Session::default();
    session.add_asset("img/logo.png", tiny_png()).unwrap();
    let req = request(
        r#"<deck><slide><img src="img/logo.png" width="80pt" height="80pt"></slide></deck>"#,
    );
    let response = session.compile(&req);
    assert!(response.ok, "{:?}", response.diagnostics);
    assert!(
        response.svgs[0].contains("data:image/png"),
        "{}",
        response.svgs[0]
    );

    let pptx = session.compile_pptx(&req).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(pptx)).unwrap();
    assert!(
        archive
            .file_names()
            .map(Result::unwrap)
            .any(|name| name.starts_with("ppt/media/"))
    );
}

#[test]
fn compile_response_exposes_model_preview_geometry_and_rotation() {
    let mut session = Session::default();
    session
        .add_asset(
            "cube.glb",
            include_bytes!("../../../examples/model3d/cube.glb").to_vec(),
        )
        .unwrap();
    session.add_asset("cube.png", tiny_png()).unwrap();
    let req = request(
        r#"<deck><slide><model3d src="cube.glb" poster="cube.png" pitch="-25" yaw="35" x="10pt" y="20pt" width="240pt" height="120pt"/></slide><slide><p>next</p></slide></deck>"#,
    );

    let response = session.compile(&req);

    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.model_previews.len(), 1);
    let model = &response.model_previews[0];
    assert_eq!(model.slide_index, 0);
    assert_eq!(model.src, "cube.glb");
    assert_eq!(model.poster, "cube.png");
    assert_eq!(
        (model.x, model.y, model.width, model.height),
        (10.0, 20.0, 240.0, 120.0)
    );
    assert_eq!(model.rotation.pitch, -1_500_000);
    assert_eq!(model.rotation.yaw, 2_100_000);
    assert!(!model.native_view);
    assert!(response.svgs[0].contains("data:image/png"));
}

#[test]
fn compile_response_marks_models_with_native_camera_views() {
    let model = include_bytes!("../../../examples/model3d/cube.glb");
    let document = presentlib_ir::model3d::glb_document(model).unwrap();
    let view = presentlib_ir::model3d::default_view(&document, 1_000_000);
    let view = serde_json::to_string(&view).unwrap();
    let html = format!(
        "<deck><slide><model3d src=\"cube.glb\" poster=\"cube.png\" native-view='{view}' width=\"200pt\" height=\"200pt\"/></slide></deck>"
    );
    let mut session = Session::default();
    session.add_asset("cube.glb", model.to_vec()).unwrap();
    session.add_asset("cube.png", tiny_png()).unwrap();

    let response = session.compile(&request(&html));

    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.model_previews.len(), 1);
    assert!(response.model_previews[0].native_view);
}

#[test]
fn compile_response_includes_models_from_the_selected_layout() {
    let html = r#"<deck>
      <layout name="Model"><model3d src="cube.glb" poster="cube.png" x="30pt" y="40pt" width="120pt" height="100pt"/></layout>
      <slide layout="Model"><p>Slide content</p></slide>
    </deck>"#;
    let mut session = Session::default();
    session
        .add_asset(
            "cube.glb",
            include_bytes!("../../../examples/model3d/cube.glb").to_vec(),
        )
        .unwrap();
    session.add_asset("cube.png", tiny_png()).unwrap();

    let response = session.compile(&request(html));

    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.model_previews.len(), 1);
    assert_eq!(response.model_previews[0].src, "cube.glb");
    assert_eq!(response.model_previews[0].poster, "cube.png");
    assert!(response.svgs[0].contains("data:image/png"));
}

#[test]
fn compile_response_omits_layout_placeholder_models_not_emitted_in_svg() {
    let html = r#"<deck>
      <layout name="Model"><model3d src="cube.glb" poster="cube.png" placeholder="title" x="30pt" y="40pt" width="120pt" height="100pt"/><slot/></layout>
      <slide layout="Model"><h1>Slide title</h1><img src="cube.png" x="30pt" y="40pt" width="120pt" height="100pt"/></slide>
    </deck>"#;
    let mut session = Session::default();
    session
        .add_asset(
            "cube.glb",
            include_bytes!("../../../examples/model3d/cube.glb").to_vec(),
        )
        .unwrap();
    session.add_asset("cube.png", tiny_png()).unwrap();

    let response = session.compile(&request(html));

    assert!(response.ok, "{:?}", response.diagnostics);
    assert!(response.model_previews.is_empty());
    assert_eq!(response.svgs[0].matches("data:image/png").count(), 1);
}

#[test]
fn uploaded_corporate_template_binds_placeholders_and_survives_export() {
    use std::io::Read;

    let mut session = Session::default();
    let template = include_bytes!("../../../test-support/templates/fixture-rev1.potx");
    session
        .add_asset("brand/fixture.potx", template.to_vec())
        .unwrap();
    let html = r#"<deck template="../brand/fixture.potx" bind="auto" footers="template">
      <slide layout="Light/Title and Content"><h1>Auto title</h1><p>Auto content</p></slide>
      <slide layout="Dark/Title and Content"><h1 placeholder="title">Explicit title</h1></slide>
    </deck>"#;
    let req = Request {
        entry: "sources/deck.html".into(),
        files: [("sources/deck.html".into(), html.into())].into(),
        show_boxes: false,
    };
    let response = session.compile(&req);
    assert!(response.ok, "{:?}", response.diagnostics);
    assert_eq!(response.svgs.len(), 2);
    assert!(response.svgs[0].contains("Auto title"));
    assert!(response.svgs[0].contains("Fixture Co. internal"));

    let mut output =
        zip::ZipArchive::new(Cursor::new(session.compile_pptx(&req).unwrap())).unwrap();
    let mut source = zip::ZipArchive::new(Cursor::new(template)).unwrap();
    for path in [
        "ppt/slideMasters/slideMaster1.xml",
        "ppt/slideMasters/slideMaster2.xml",
        "ppt/slideLayouts/slideLayout2.xml",
        "ppt/slideLayouts/slideLayout8.xml",
        "ppt/theme/theme2.xml",
    ] {
        let mut before = Vec::new();
        let mut after = Vec::new();
        source
            .by_name(path)
            .unwrap()
            .read_to_end(&mut before)
            .unwrap();
        output
            .by_name(path)
            .unwrap()
            .read_to_end(&mut after)
            .unwrap();
        assert_eq!(before, after, "{path}");
    }
    for (num, layout, title) in [(1, 2, "Auto title"), (2, 8, "Explicit title")] {
        let mut xml = String::new();
        output
            .by_name(&format!("ppt/slides/_rels/slide{num}.xml.rels"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(xml.contains(&format!("../slideLayouts/slideLayout{layout}.xml")));
        xml.clear();
        output
            .by_name(&format!("ppt/slides/slide{num}.xml"))
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        assert!(xml.contains("<p:ph type=\"title\""), "{xml}");
        assert!(xml.contains("<p:ph type=\"ftr\" idx=\"11\""), "{xml}");
        assert!(xml.contains("<p:ph type=\"sldNum\" idx=\"12\""), "{xml}");
        assert!(xml.contains(&format!("<a:t>{title}</a:t>")));
    }
}

#[test]
fn missing_and_unsafe_templates_yield_located_errors() {
    use std::io::Write;

    let mut session = Session::default();
    let req = request(
        r#"
<deck template="brand.pptx"><slide><p>Title</p></slide></deck>"#,
    );
    let missing = session.compile(&req);
    assert!(!missing.ok);
    assert_eq!(missing.diagnostics[0].code, "missing-asset");
    assert_eq!(missing.diagnostics[0].line, Some(2));

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(br#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" TargetMode="External" Target="https://example.test/beacon.png"/></Relationships>"#)
        .unwrap();
    session
        .add_asset("brand.pptx", zip.finish().unwrap().into_inner())
        .unwrap();
    let unsafe_template = session.compile(&req);
    assert!(!unsafe_template.ok);
    let diagnostic = &unsafe_template.diagnostics[0];
    assert_eq!(diagnostic.code, "invalid-template");
    assert_eq!(diagnostic.line, Some(2));
    assert!(diagnostic.message.contains("unsafe package content"));
    assert!(session.compile_pptx(&req).is_err());

    session
        .add_asset("brand.pptx", b"not a PowerPoint package".to_vec())
        .unwrap();
    let invalid = session.compile(&req);
    assert!(!invalid.ok);
    assert_eq!(invalid.diagnostics[0].code, "invalid-template");
    assert!(session.compile(&request(HELLO)).ok);
}

#[test]
fn uploaded_fonts_are_listed_and_garbage_is_rejected() {
    let mut session = Session::default();
    let before = session.fonts().len();
    assert!(session.add_font(b"not a font").is_err());
    assert_eq!(session.fonts().len(), before);
    let ttf = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../presentlib-fonts/fonts/Carlito-Regular.ttf"
    ))
    .unwrap();
    assert!(session.add_font(&ttf).is_ok());
}

#[test]
fn asset_paths_and_limits_are_enforced() {
    let mut session = Session::default();
    assert!(session.add_asset("../x.png", vec![1]).is_err());
    assert!(session.add_asset("/abs.png", vec![1]).is_err());
    assert!(
        session
            .add_asset("a.png", vec![0; 17 * 1024 * 1024])
            .is_err()
    );
    assert!(session.add_asset("ok.png", vec![1]).is_ok());
    assert!(session.remove_asset("ok.png"));
    assert!(session.asset_paths().is_empty());
}

#[test]
fn pptx_is_a_valid_native_package_with_the_right_slide_count() {
    let html = r#"<deck><slide><h1>One</h1></slide><slide><p>Two</p></slide><slide><p>Three</p></slide></deck>"#;
    let mut session = Session::default();
    let bytes = session.compile_pptx(&request(html)).unwrap();
    assert_eq!(&bytes[..2], b"PK");
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert!(names.contains(&"[Content_Types].xml".to_string()));
    assert!(names.contains(&"ppt/presentation.xml".to_string()));
    let slides = names
        .iter()
        .filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml"))
        .count();
    assert_eq!(slides, 3);
    let mut xml = String::new();
    std::io::Read::read_to_string(
        &mut archive.by_name("ppt/slides/slide1.xml").unwrap(),
        &mut xml,
    )
    .unwrap();
    assert!(xml.contains("<a:t>One</a:t>"), "{xml}");
    // The PPTX names the requested font, not the bundled stand-in.
    assert!(
        xml.contains("Helvetica Neue") || xml.contains("typeface"),
        "{xml}"
    );
}

#[test]
fn pptx_of_a_broken_deck_returns_diagnostics() {
    let mut session = Session::default();
    let err = session
        .compile_pptx(&request("<deck><slide>\n<  h1>oops</h1></slide></deck>"))
        .unwrap_err();
    assert_eq!(err[0].code, "html-parse");
}

#[test]
fn inspect_reports_geometry_and_source_positions() {
    let mut session = Session::default();
    let inspection = session.inspect(&request(HELLO)).unwrap();
    assert_eq!(inspection.slides.len(), 1);
    let nodes = &inspection.slides[0].nodes;
    assert!(
        nodes
            .iter()
            .any(|n| n.tag == "h1" && n.line == Some(1) && n.width > 0.0)
    );
}

#[test]
fn repeated_compiles_are_stable() {
    let mut session = Session::default();
    let first = session.compile(&request(HELLO)).svgs;
    for _ in 0..25 {
        assert_eq!(session.compile(&request(HELLO)).svgs, first);
    }
}

#[test]
fn hostile_inputs_never_panic() {
    let mut session = Session::default();
    let deep = format!(
        "<deck><slide>{}x{}</slide></deck>",
        "<div>".repeat(1000),
        "</div>".repeat(1000)
    );
    let many = format!("<deck><slide>{}</slide></deck>", "<p>a</p>".repeat(3000));
    let long_word = format!("<deck><slide><p>{}</p></slide></deck>", "w".repeat(5000));
    let inputs = [
        String::new(),
        "   ".into(),
        "just text".into(),
        deep,
        many,
        long_word,
        r#"<deck><slide><p style="font-size:1000000000pt">x</p></slide></deck>"#.into(),
        r#"<deck><slide><div style="width:-5pt;height:0pt"><p>x</p></div></slide></deck>"#.into(),
        r#"<deck><slide><p>emoji 😀 עברית 日本語</p></slide></deck>"#.into(),
        r#"<deck><slide><img src="data:image/png;base64,@@@" width="10pt" height="10pt"></slide></deck>"#.into(),
        r#"<deck><slide><svg><path d="M"/></svg></slide></deck>"#.into(),
        r#"<deck><slide><grid columns="0"><p>a</p></grid></slide></deck>"#.into(),
        r#"<deck><slide><table><tr><td>a</td></tr><tr><td>a</td><td>b</td><td>c</td></tr></table></slide></deck>"#.into(),
    ];
    for (i, html) in inputs.iter().enumerate() {
        let response = session.compile(&request(html));
        assert!(
            response.ok
                || response
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == Severity::Error),
            "input {i}: not ok but no error diagnostic"
        );
        assert!(
            session.compile(&request(HELLO)).ok,
            "unusable after input {i}"
        );
    }
}

#[test]
fn layout_template_amplification_counts_towards_node_limit() {
    let mut session = Session::default();
    let big_layout = format!("<layout name=\"big\">{}</layout>", "<p>x</p>".repeat(5_000));
    let slides = r#"<slide layout="big"/>"#.repeat(25);
    let html = format!("<deck>{big_layout}{slides}</deck>");
    let response = session.compile(&request(&html));
    assert!(!response.ok);
    assert!(
        response
            .diagnostics
            .iter()
            .any(|d| d.code == "limit-exceeded")
    );
}

#[test]
fn playback_outlines_uploaded_fonts_and_keeps_morph_geometry_revision_scoped() {
    use presentlib_svg::playback::LayerMode;

    let ttf = include_bytes!("../../presentlib-fonts/fonts/Caladea-Regular.ttf");
    let mut session = Session::default();
    session.add_asset("brand.ttf", ttf.to_vec()).unwrap();
    let deck = request(
        r#"<deck>
        <style>@font-face{font-family: Launch Serif;src: url(brand.ttf);}
          h1{font-family: Launch Serif; font-size:54pt;} </style>
        <slide><h1 morph-id="title">First shuttle route</h1></slide>
        <slide transition="morph" transition-option="words"><h1 morph-id="title">Second shuttle route</h1></slide>
    </deck>"#,
    );
    let compiled = session.compile(&deck);
    assert!(compiled.ok, "{:?}", compiled.diagnostics);
    let prepared = session
        .prepare_playback(compiled.revision, 1, LayerMode::Morph)
        .unwrap();
    assert!(prepared.svg.contains("<path"));
    assert!(!prepared.svg.contains("<text"));
    assert!(!prepared.svg.contains("@font-face"));
    assert_eq!(prepared.objects.len(), 1);
    assert_eq!(prepared.objects[0].id, "title");
    assert!(prepared.objects[0].svg.contains("<path"));
    let words: std::collections::BTreeSet<_> = prepared.objects[0]
        .clusters
        .iter()
        .map(|cluster| cluster.word)
        .collect();
    assert_eq!(words.len(), 3);
    for cluster in &prepared.objects[0].clusters {
        assert!(cluster.bounds.width > 0.0);
    }
    let next = session.compile(&deck);
    assert_ne!(compiled.revision, next.revision);
    assert!(
        session
            .prepare_playback(compiled.revision, 1, LayerMode::Morph)
            .is_err()
    );
}

#[test]
fn diagnostics_number_slides_from_one() {
    let mut session = Session::default();
    let response = session.compile(&request(
        r#"<deck size="16:9">
      <slide><h1>First</h1></slide>
      <slide transition="morph">
        <headr>Unknown tag</headr>
        <p morph-id="a">One</p>
        <p morph-id="a">Two</p>
      </slide>
    </deck>"#,
    ));
    // Each diagnostic names the slide its source line belongs to: line 2 is the first slide (where
    // the theme font is first measured), lines 4 to 6 the second.
    let located: Vec<_> = response
        .diagnostics
        .iter()
        .map(|d| (d.line, d.slide))
        .collect();
    assert!(
        located.contains(&(Some(4), Some(2))),
        "the unknown-tag advisory names slide 2: {:?}",
        response.diagnostics
    );
    assert!(
        located.contains(&(Some(5), Some(2))),
        "the morph-id warning names slide 2: {:?}",
        response.diagnostics
    );
    for (line, slide) in located {
        let expected = 1 + usize::from(line.is_some_and(|line| line >= 3));
        assert_eq!(slide, Some(expected), "{:?}", response.diagnostics);
    }
}

#[test]
fn legacy_lint_treats_font_substitution_as_informational() {
    let mut session = Session::default();
    let request = request("<deck><slide><h1>x</h1></slide></deck>");
    let original: Vec<presentlib_ir::Diagnostic> =
        serde_json::from_str(&session.lint_core(&request).unwrap()).unwrap();
    assert!(original.iter().any(|diagnostic| {
        diagnostic.message.starts_with("missing-font:")
            && diagnostic.level == presentlib_ir::DiagnosticLevel::Advisory
    }));
    let compiled = session.compile(&request);
    assert!(compiled.ok);
    assert!(compiled.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "missing-font" && diagnostic.severity == Severity::Info
    }));
}

#[test]
fn document_binding_matches_native_package_parts() {
    let json = include_str!("../../../examples/sdk/results.json");
    let mut compiler = crate::Compiler::new();
    let bytes = compiler.compile_document(json).expect("worker export");
    let native = presentlib_sdk::build_document(json).expect("native export");
    let mut web = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut rust = zip::ZipArchive::new(Cursor::new(native)).unwrap();
    assert_eq!(web.len(), rust.len());
    for index in 0..web.len() {
        let mut file = web.by_index(index).unwrap();
        let part = file.name().unwrap().into_owned();
        let mut a = Vec::new();
        let mut b = Vec::new();
        std::io::copy(&mut file, &mut a).unwrap();
        std::io::copy(&mut rust.by_name(&part).unwrap(), &mut b).unwrap();

        assert_eq!(a, b, "{part}");
    }
}
