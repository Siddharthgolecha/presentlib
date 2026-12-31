//! Static source with named files, shared layout, inspection, diagnostics and bytes.
use presentlib_sdk::{CompileContext, CompileSettings, SourceProject, compile_source};
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let input = SourceProject {
        entry: "deck.html".into(),
        files: BTreeMap::from([
            ("deck.html".into(),r#"<deck><link rel="stylesheet" href="style.css"/><slide><h1>Editable title</h1><p>Body copy</p></slide></deck>"#.into()),
            ("style.css".into(),"h1 { color: #177369; }".into()),
        ]),
        ..Default::default()
    };
    let mut session = CompileContext::default();
    let mut layout = compile_source(&mut session, &input, CompileSettings::default())
        .map_err(|e| format!("{e:?}"))?;
    for diagnostic in layout.diagnostics() {
        eprintln!("{} {}", diagnostic.code, diagnostic.message);
    }
    let geometry = layout.inspection();
    let previews = layout.svgs().map_err(|e| format!("{e:?}"))?;
    let bytes = layout.pptx_bytes().map_err(|e| format!("{e:?}"))?;
    assert_eq!(geometry.slides.len(), previews.len());
    println!("{} slides, {} editable bytes", previews.len(), bytes.len());
    Ok(())
}
