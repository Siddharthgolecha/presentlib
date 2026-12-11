use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use presentlib_ir::TemplatePackage;
use presentlib_ir::{Deck, Node, RawNode as DomNode, SlideSize};

use crate::ParseError;

mod chart;
mod deck;
mod includes;
mod inline;
mod lower;
mod smartart;
mod table;
mod tokenizer;
mod util;

use deck::{collect_deck_items, find_element_recursive, parse_transition_attr};
#[cfg(feature = "script")]
use includes::collect_linked_components;
use includes::resolve_includes;
use tokenizer::HtmlParser;

pub fn parse_deck(
    source: &str,
    base_dir: Option<&Path>,
    template_override: Option<&Path>,
) -> Result<Deck, ParseError> {
    let mut parser = HtmlParser::new(source);
    let parsed_roots = parser.parse_nodes(None)?;
    let raw_roots = resolve_includes(&parsed_roots, base_dir, 0)?;
    #[cfg(feature = "script")]
    let roots = {
        let mut preloaded = HtmlParser::new(presentlib_script::STDLIB_HTML).parse_nodes(None)?;
        collect_linked_components(&raw_roots, base_dir, &mut preloaded)?;
        presentlib_script::expand_dom_with_stdlib(&raw_roots, &preloaded, base_dir)?
    };
    #[cfg(not(feature = "script"))]
    let roots = raw_roots;

    let mut deck = Deck::default();

    // Find <deck> element (either at top level or inside <html>/<body>)
    let deck_el = find_element_recursive(&roots, "deck");
    if let Some(el) = deck_el {
        if let Some(title) = el.attrs.get("title") {
            deck.title = Some(title.clone());
        }
        if let Some(theme) = el.attrs.get("theme") {
            deck.theme = theme.clone();
            deck.theme_explicit = true;
        }
        if let Some(size) = el.attrs.get("size") {
            deck.size = SlideSize::parse(size);
            deck.size_explicit = true;
        }
        deck.metadata.author = el.attrs.get("author").cloned();
        deck.metadata.subject = el.attrs.get("subject").cloned();
        deck.metadata.company = el.attrs.get("company").cloned();
        deck.metadata.description = el.attrs.get("description").cloned();
        deck.metadata.keywords = el.attrs.get("keywords").cloned();
        deck.default_transition = parse_transition_attr(el);
    }
    apply_template(
        &mut deck,
        base_dir,
        template_override,
        deck_el.and_then(|el| el.attrs.get("template").map(String::as_str)),
    )?;
    let elements_to_scan: &[DomNode] = match deck_el {
        Some(el) => &el.children,
        None => &roots,
    };

    // Collect <style>, <link rel="stylesheet">, deck-level <header>/<footer>, and <slide>
    let mut deck_header: Vec<Node> = Vec::new();
    let mut deck_footer: Vec<Node> = Vec::new();
    collect_deck_items(
        elements_to_scan,
        base_dir,
        &mut deck,
        &mut deck_header,
        &mut deck_footer,
    )?;

    Ok(deck)
}

fn apply_template(
    deck: &mut Deck,
    base_dir: Option<&Path>,
    template_override: Option<&Path>,
    template_attr: Option<&str>,
) -> Result<(), ParseError> {
    let template_attr = template_attr.map(str::trim).filter(|s| !s.is_empty());
    deck.template = template_override
        .map(|path| path.display().to_string())
        .or_else(|| template_attr.map(str::to_owned));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = template_override.map(Path::to_path_buf).or_else(|| {
            template_attr.map(|src| base_dir.unwrap_or_else(|| Path::new("")).join(src))
        });
        if let Some(path) = path {
            let pkg = TemplatePackage::load(&path)?;
            if !deck.size_explicit {
                deck.size = SlideSize {
                    width_pt: pkg.width_pt,
                    height_pt: pkg.height_pt,
                };
            }
            deck.template_pkg = Some(Arc::new(pkg));
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = base_dir;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::parse_deck_str as parse_deck;
    use presentlib_ir::{NodeKind, TextField};

    #[test]
    fn parses_deck_with_style_and_slide() {
        let html = r#"
        <!doctype html>
        <deck title="Demo" theme="plex" size="16:9">
          <style>
            :root { --accent: #0F62FE; }
            .title { font-size: 36pt; color: var(--accent); }
          </style>
          <slide name="Intro">
            <row gap="16pt">
              <h1 class="title">Hello <b>World</b></h1>
              <spacer />
              <p>Right side</p>
            </row>
            <notes>Speaker notes here</notes>
          </slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        assert_eq!(deck.title.as_deref(), Some("Demo"));
        assert_eq!(deck.theme, "plex");
        assert_eq!(deck.stylesheets.len(), 1);
        assert_eq!(deck.slides.len(), 1);
        assert_eq!(deck.slides[0].notes.as_deref(), Some("Speaker notes here"));
        let row = &deck.slides[0].root.children()[0];
        assert_eq!(row.tag, "row");
        assert_eq!(row.children().len(), 3);
    }

    #[test]
    fn parses_raw_math_and_deck_footer_opt_out() {
        let html = r#"
        <deck title="Math & Footer">
          <footer><p>Slide <slide-number /> / <slide-count /></p></footer>
          <slide name="Cover" no-footer>
            <h1>Cover</h1>
          </slide>
          <slide name="Eq">
            <math>x < y \le z</math>
            <p>Inline <m>\alpha < 1</m> test</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        assert_eq!(deck.slides.len(), 2);
        // Cover opted out of footer: only <h1>
        assert_eq!(deck.slides[0].root.children().len(), 1);
        // Eq has <math>, <p>, and injected <footer>
        let eq_children = deck.slides[1].root.children();
        assert_eq!(eq_children.len(), 3);
        match &eq_children[0].kind {
            NodeKind::Math { latex } => assert_eq!(latex, r"x < y \le z"),
            other => panic!("expected Math, got {other:?}"),
        }
        match &eq_children[1].kind {
            NodeKind::Text { paragraphs, .. } => {
                assert!(
                    paragraphs[0]
                        .iter()
                        .any(|s| s.math.as_deref() == Some(r"\alpha < 1"))
                );
            }
            other => panic!("expected Text, got {other:?}"),
        }
        assert_eq!(eq_children[2].tag, "p");
        match &eq_children[2].kind {
            NodeKind::Text { paragraphs, .. } => {
                assert!(
                    paragraphs[0]
                        .iter()
                        .any(|s| s.field == Some(TextField::SlideNumber))
                );
                assert!(
                    paragraphs[0]
                        .iter()
                        .any(|s| s.field == Some(TextField::SlideCount))
                );
            }
            other => panic!("expected footer Text, got {other:?}"),
        }
    }
}
