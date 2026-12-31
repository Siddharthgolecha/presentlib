use presentlib_ir::MemoryAssets;
use presentlib_parse::{parse_deck_with_assets, parse_stylesheet_with_imports};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

struct TemporaryDirectory(std::path::PathBuf);

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
fn layer_statements_and_imports_register_layers_in_source_order() {
    let (assets, html) = project_with_stylesheet(
        "@layer reset, theme; @import 'theme.css'; @import 'tokens.css'; @layer local; @layer final;",
        &[
            ("styles/theme.css", "@layer theme, reset, imported;"),
            ("styles/tokens.css", "@layer tokens;"),
        ],
    );
    let deck = parse_deck_with_assets(&html, &assets, "index.html").unwrap();
    let mut layers = Vec::new();
    for sheet in &deck.stylesheets {
        assert!(sheet.diagnostics.is_empty(), "{:?}", sheet.diagnostics);
        for layer in &sheet.layer_order {
            if !layers.contains(&layer.as_str()) {
                layers.push(layer.as_str());
            }
        }
    }
    assert_eq!(
        layers,
        ["reset", "theme", "imported", "tokens", "local", "final"]
    );
}

#[test]
fn named_import_layers_wrap_nested_sheets_and_reverse_important_order() {
    let (assets, html) = project_with_stylesheet(
        "@layer reset; @import 'theme/theme.css' layer(theme); @import 'base.css' layer(base); .title { color: #0000FF !important }",
        &[
            (
                "styles/theme/theme.css",
                "@layer tokens; @import 'tokens.css' layer(tokens); .title { margin-top: 8pt; color: #00AA00 !important }",
            ),
            (
                "styles/theme/tokens.css",
                ".title { margin-top: 10pt; color: #FF00FF !important }",
            ),
            (
                "styles/base.css",
                ".title { margin-top: 16pt; color: #FF0000 !important }",
            ),
        ],
    );
    let deck = parse_deck_with_assets(&html, &assets, "index.html").unwrap();
    let declared_layers = deck
        .stylesheets
        .iter()
        .flat_map(|sheet| sheet.layer_order.iter().map(String::as_str))
        .collect::<Vec<_>>();
    assert_eq!(declared_layers, ["reset", "theme", "theme.tokens", "base"]);
    assert!(
        deck.stylesheets
            .iter()
            .all(|sheet| sheet.diagnostics.is_empty())
    );
    let assigned_layers = deck
        .stylesheets
        .iter()
        .flat_map(|sheet| sheet.rules.iter().filter_map(|rule| rule.layer.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(assigned_layers, ["theme.tokens", "theme", "base"]);

    let styled = presentlib_style::style_deck(&deck);
    let title = &styled.slides[0].root.children[0].style;
    assert_eq!(title.color, presentlib_ir::Color::rgb(255, 0, 255));
    assert_eq!(title.margin.top, 16.0);
}

#[test]
fn supports_conditions_gate_rules_using_presentlib_declaration_support() {
    let (assets, html) = project_with_stylesheet(
        "@supports (display: grid) and not (display: masonry) { .title { color: #00AA00 } } @supports (display: masonry) or (unknown-property: value) { .title { color: #FF0000 } }",
        &[],
    );
    let deck = parse_deck_with_assets(&html, &assets, "index.html").unwrap();
    let styled = presentlib_style::style_deck(&deck);
    assert_eq!(
        styled.slides[0].root.children[0].style.color,
        presentlib_ir::Color::rgb(0, 170, 0)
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

#[test]
fn parses_cli_css_sources_with_nested_relative_imports() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        TemporaryDirectory(std::env::temp_dir().join(format!("presentlib-css-import-{unique}")));
    let nested = directory.0.join("nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(directory.0.join("main.css"), "@import 'nested/tokens.css';").unwrap();
    fs::write(nested.join("tokens.css"), "@import 'colors.css';").unwrap();
    fs::write(nested.join("colors.css"), ".title { color: red }").unwrap();

    let main_path = directory.0.join("main.css");
    let stylesheets =
        parse_stylesheet_with_imports(&fs::read_to_string(&main_path).unwrap(), &main_path);

    assert_eq!(stylesheets.len(), 3);
    assert!(
        stylesheets[0]
            .origin
            .as_deref()
            .unwrap()
            .ends_with("colors.css")
    );
    assert!(
        stylesheets[1]
            .origin
            .as_deref()
            .unwrap()
            .ends_with("tokens.css")
    );
    assert!(
        stylesheets[2]
            .origin
            .as_deref()
            .unwrap()
            .ends_with("main.css")
    );
    assert!(stylesheets.iter().all(|sheet| sheet.diagnostics.is_empty()));
}
