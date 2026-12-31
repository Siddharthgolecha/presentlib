use presentlib_sdk::{
    CompileContext, CompileSettings, Element, Kind, Presentation, contract::compile_json,
};
use serde_json::{Value, json};

fn request(input: Value) -> Value {
    serde_json::from_str(&compile_json(&input.to_string())).unwrap()
}

#[test]
fn metadata_and_capability_negotiation() {
    let info: Value = serde_json::from_str(&presentlib_sdk::build_info()).unwrap();
    assert_eq!(info["engine"], env!("CARGO_PKG_VERSION"));
    assert_eq!(info["schemaVersion"], 1);
    assert_eq!(info["scripts"], false);
    let result = request(
        json!({"version":1,"input":{"type":"source","entry":"a.html","files":{"a.html":"<deck/>"}},"require":["remote-script"]}),
    );
    assert_eq!(result["diagnostics"][0]["code"], "unsupported-capability");
    assert!(result.get("pptxBase64").is_none());
}

#[test]
fn native_feature_unification_does_not_run_script() {
    let input = json!({"type":"source","entry":"a.html","files":{"a.html":"<deck><script>const test = 1;</script><slide><p>Text</p></slide></deck>"}});
    let report = request(json!({"version":1,"input":input,"outputs":["pptx","svg","layout"]}));
    assert_eq!(report["diagnostics"][0]["code"], "unsupported-script");
    for key in ["svgs", "layout", "pptxBase64"] {
        assert!(report.get(key).is_none());
    }
}

#[test]
fn static_request_checks_included_markup_before_export() {
    let input = json!({
        "type": "source",
        "entry": "deck.html",
        "files": {
            "deck.html": "<deck><include src='included.html'/><slide><p>Text</p></slide></deck>",
            "included.html": "<script>const hidden = 1;</script>"
        }
    });
    let report = request(json!({"version":1,"input":input,"outputs":["pptx","svg","layout"]}));
    assert_eq!(report["ok"], false);
    assert_eq!(report["diagnostics"][0]["code"], "unsupported-script");
    assert_eq!(report["diagnostics"][0]["file"], "included.html");
    for key in ["svgs", "layout", "pptxBase64"] {
        assert!(report.get(key).is_none());
    }
}

#[test]
fn owned_handles_and_native_editability() {
    let mut deck = Presentation::new("Example");
    let first = deck.add_slide("first");
    first.add(Element::new(Kind::H1, "headline").text("Editable title"));
    deck.add_slide("second")
        .add(Element::new(Kind::P, "body").text("Independent"));
    let snapshot = deck.snapshot().unwrap();
    deck.move_slide("first", 1).unwrap();
    assert_eq!(deck.slides[1].id, "first");
    assert!(deck.move_slide("unknown", 0).is_err());
    let mut context = CompileContext::default();
    let mut old = snapshot
        .compile(&mut context, CompileSettings::default())
        .unwrap();
    let layout = old.inspection();
    assert_eq!(layout.slides.len(), 2);
    assert!(
        layout.slides[0]
            .nodes
            .iter()
            .any(|n| n.id.as_deref() == Some("headline"))
    );
    assert_eq!(old.svgs().unwrap().len(), 2);
    assert!(old.pptx_bytes().unwrap().starts_with(b"PK"));
}

#[test]
fn version_and_static_source_are_strict() {
    let input = json!({"type":"source","entry":"deck.html","files":{"deck.html":"<deck><slide><h1>Safe</h1></slide></deck>"}});
    for bad in [
        json!({"version":2,"input":input}),
        json!({"version":1,"input":input,"policy":"trusted-local"}),
        json!({"version":1,"input":input,"assets":{"../secret":"YQ=="}}),
    ] {
        assert_eq!(request(bad)["ok"], false);
    }
    let lint = request(json!({"version":1,"input":input,"outputs":["lint"]}));
    assert_eq!(lint["ok"], true);
    assert!(lint.get("pptxBase64").is_none());
}

#[test]
fn direct_text_is_literal_and_ids_have_one_namespace() {
    let mut deck = Presentation::new("Literal input");
    deck.add_slide("intro")
        .add(Element::new(Kind::P, "body").text("<script></script> & editable"));
    let mut session = CompileContext::default();
    let mut handle = deck.compile(&mut session, false).unwrap();
    let svg = handle.svgs().unwrap().remove(0);
    assert!(!svg.contains("<script>"));
    assert!(svg.contains("editable"));
    deck.add_slide("body");
    assert!(deck.snapshot().is_err());
}

#[test]
fn malformed_tree_has_no_output() {
    let mut deck = Presentation::new("Authoring");
    deck.add_slide("intro")
        .add(Element::new(Kind::Chart, "sales").attr("categories", "Q1,Q2"));
    assert!(deck.snapshot().is_err());
}

#[cfg(feature = "native")]
#[test]
fn host_project_keeps_security_options_through_exports() {
    use presentlib_sdk::native::{FileProject, NativePresentation};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello.html");
    let opts = presentlib_ir::security::CompileOptions::default();
    let deck = NativePresentation::compile_file(
        FileProject {
            input: &path,
            extra_css: &[],
            template: None,
        },
        &opts,
        false,
    )
    .unwrap();
    assert!(deck.pptx_bytes().unwrap().starts_with(b"PK"));
    assert!(!deck.svgs().unwrap().is_empty());
}
