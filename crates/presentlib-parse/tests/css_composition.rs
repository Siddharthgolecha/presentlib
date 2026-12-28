use presentlib_ir::MemoryAssets;
use presentlib_parse::parse_deck_with_assets;

fn project_with_stylesheet(main_css: &str, additional: &[(&str, &str)]) -> (MemoryAssets, String) {
    let mut assets = MemoryAssets::default();
    assets
        .insert("styles/main.css", main_css.as_bytes().to_vec())
        .unwrap();
    for (path, content) in additional {
        assets.insert(path, content.as_bytes().to_vec()).unwrap();
    }
    let html = "<deck><link rel=\"stylesheet\" href=\"styles/main.css\"><slide><p class=\"title\">Title</p></slide></deck>";
    (assets, html.to_owned())
}

#[test]
fn loads_imports_relative_to_the_importing_stylesheet_before_its_rules() {
    let (assets, html) = project_with_stylesheet(
        "@import 'theme.css'; .title { color: #0000FF }",
        &[("styles/theme.css", ".title { color: #FF0000 }")],
    );
    let deck = parse_deck_with_assets(&html, &assets, "index.html").unwrap();

    assert_eq!(deck.stylesheets.len(), 2);
    assert!(
        deck.stylesheets[0]
            .origin
            .as_deref()
            .unwrap()
            .ends_with("theme.css")
    );
    assert!(
        deck.stylesheets[1]
            .origin
            .as_deref()
            .unwrap()
            .ends_with("main.css")
    );
    assert!(
        deck.stylesheets
            .iter()
            .all(|sheet| sheet.diagnostics.is_empty())
    );
}

#[test]
fn reports_missing_imports_cycles_and_project_escape_paths() {
    let (assets, html) = project_with_stylesheet(
        "@import 'missing.css'; @import '../../outside.css'; @import 'theme.css';",
        &[("styles/theme.css", "@import 'main.css';")],
    );
    let deck = parse_deck_with_assets(&html, &assets, "index.html").unwrap();
    let diagnostics = deck
        .stylesheets
        .iter()
        .flat_map(|sheet| &sheet.diagnostics)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>();

    assert!(
        diagnostics
            .iter()
            .any(|message| message.contains("missing.css"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|message| message.contains("outside.css"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|message| message.contains("cycle detected"))
    );
}
