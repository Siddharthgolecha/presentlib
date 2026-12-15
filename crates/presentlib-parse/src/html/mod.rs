use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use presentlib_ir::security;
use presentlib_ir::{Deck, Node, RawElement as DomElement, RawNode as DomNode, SlideSize};

#[cfg(not(target_arch = "wasm32"))]
use crate::template::{load_template, parse_template};
use crate::{CompilerOptions, ParseError};

mod advisories;
mod chart;
mod components;
mod deck;
mod files;
mod includes;
mod inline;
mod lower;
mod smartart;
mod table;
mod tokenizer;
mod util;

use deck::{collect_deck_items, find_element_recursive, parse_transition_attr};
pub(crate) use files::Files;
#[cfg(feature = "script")]
use includes::collect_linked_components;
use includes::resolve_includes;
use tokenizer::HtmlParser;
pub use tokenizer::MAX_ELEMENT_DEPTH;

/// One element found by [`scan_markup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedElement {
    /// Lower-case tag name.
    pub tag: String,
    /// Attributes (names lower-case), sorted by name.
    pub attrs: Vec<(String, String)>,
    /// 1-based position of the `<`.
    pub line: usize,
    pub col: usize,
}

/// One run of ordinary text found by [`scan_markup`] (not raw bodies such as `<style>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedText {
    pub text: String,
    /// 1-based position of the first character.
    pub line: usize,
    pub col: usize,
}

/// What [`scan_markup`] found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkupScan {
    /// Every element in document order.
    pub elements: Vec<ScannedElement>,
    /// Every ordinary text run in document order.
    pub texts: Vec<ScannedText>,
}

/// Tokenize `source` as the real parser does and list its elements and text runs with positions.
/// Comments and raw bodies (`<style>`, `<script>`, `<codeblock>`, `<math>`, `<svg>`, `<pre>`) are
/// not searched. No file is read and nothing is expanded, so hosts can look for constructs the
/// parser would otherwise ignore, such as `<script>` or `{{ }}` when the script engine is absent.
///
/// # Errors
///
/// The tokenizer's [`ParseError::Html`] for malformed markup.
pub fn scan_markup(source: &str) -> Result<MarkupScan, ParseError> {
    let mut parser = HtmlParser::new(source)
        .with_max_depth(MAX_ELEMENT_DEPTH)
        .with_text_log();
    let nodes = parser.parse_nodes(None)?;
    let mut scan = MarkupScan {
        texts: parser
            .take_text_log()
            .into_iter()
            .map(|(line, col, text)| ScannedText { text, line, col })
            .collect(),
        ..MarkupScan::default()
    };
    let mut pending: Vec<&DomNode> = nodes.iter().rev().collect();
    while let Some(node) = pending.pop() {
        let DomNode::Element(el) = node else {
            continue;
        };
        let mut attrs: Vec<(String, String)> = el
            .attrs
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        attrs.sort();
        scan.elements.push(ScannedElement {
            tag: el.tag.clone(),
            attrs,
            line: el.span.line,
            col: el.span.col,
        });
        pending.extend(el.children.iter().rev());
    }
    Ok(scan)
}

pub fn parse_deck(
    source: &str,
    files: &Files<'_>,
    source_file: Option<&Path>,
    options: &CompilerOptions<'_>,
) -> Result<Deck, ParseError> {
    let roots = expand_source_roots(source, files, source_file, options)?;
    let mut deck = Deck::default();

    let deck_el = find_element_recursive(&roots, "deck");
    populate_deck_metadata(&mut deck, deck_el, &roots);
    apply_template(&mut deck, files, options.template, deck_el)?;

    let elements_to_scan: &[DomNode] = match deck_el {
        Some(el) => &el.children,
        None => &roots,
    };

    let mut deck_header: Vec<Node> = Vec::new();
    let mut deck_footer: Vec<Node> = Vec::new();
    collect_deck_items(
        elements_to_scan,
        files,
        &mut deck,
        &mut deck_header,
        &mut deck_footer,
    )?;

    for (index, slide) in deck.slides.iter().enumerate() {
        advisories::collect_native_advisories(&slide.root, index, &mut deck.diagnostics);
    }
    Ok(deck)
}

fn expand_source_roots(
    source: &str,
    files: &Files<'_>,
    source_file: Option<&Path>,
    _options: &CompilerOptions<'_>,
) -> Result<Vec<DomNode>, ParseError> {
    if source.len() as u64 > security::limits().input_bytes {
        return Err(ParseError::Html {
            line: 1,
            col: 1,
            message: "HTML input exceeds the configured byte limit".into(),
        });
    }
    let mut parser = source_file
        .map_or_else(
            || HtmlParser::new(source),
            |path| HtmlParser::from_file(source, path),
        )
        .with_max_depth(files.max_depth());
    let parsed_roots = parser.parse_nodes(None)?;
    let raw_roots = resolve_includes(&parsed_roots, files)?;
    #[cfg(feature = "script")]
    let roots = if security::allows_scripts() {
        let empty = presentlib_script::ExtensionRegistry::default();
        let extensions = _options.extensions.unwrap_or(&empty);
        let mut preloaded = HtmlParser::new(presentlib_script::STDLIB_HTML).parse_nodes(None)?;
        collect_linked_components(&raw_roots, files, &mut preloaded)?;
        let mut roots = presentlib_script::expand_dom_with_extensions(
            &raw_roots,
            &preloaded,
            files.base_dir(),
            extensions,
        )?;
        extensions
            .expand_elements(&mut roots)
            .map_err(ParseError::Extension)?;
        roots
    } else {
        components::expand_static_components(&raw_roots)?
    };
    #[cfg(not(feature = "script"))]
    let roots = components::expand_static_components(&raw_roots)?;
    Ok(roots)
}

fn populate_deck_metadata(deck: &mut Deck, deck_el: Option<&DomElement>, roots: &[DomNode]) {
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
        deck.lang = el.attrs.get("lang").cloned();
        deck.dir = el
            .attrs
            .get("dir")
            .and_then(|d| presentlib_ir::TextDir::parse(d));
    }
    if (deck.lang.is_none() || deck.dir.is_none())
        && let Some(html_el) = find_element_recursive(roots, "html")
    {
        if deck.lang.is_none() {
            deck.lang = html_el.attrs.get("lang").cloned();
        }
        if deck.dir.is_none() {
            deck.dir = html_el
                .attrs
                .get("dir")
                .and_then(|d| presentlib_ir::TextDir::parse(d));
        }
    }
}

fn apply_template(
    deck: &mut Deck,
    files: &Files<'_>,
    template_override: Option<&Path>,
    deck_el: Option<&DomElement>,
) -> Result<(), ParseError> {
    let template_attr = deck_el
        .and_then(|el| el.attrs.get("template").map(String::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if (template_override.is_some() || template_attr.is_some())
        && !files.is_project()
        && !security::allows_filesystem_assets()
    {
        return Err(ParseError::Html {
            line: 1,
            col: 1,
            message: "native PowerPoint templates are disabled by the compiler security policy"
                .into(),
        });
    }
    deck.template = template_override
        .map(|path| path.display().to_string())
        .or_else(|| template_attr.map(str::to_owned));
    if files.is_project() {
        // A project held in memory has no corporate template loader; say so instead of ignoring it.
        if let Some(name) = &deck.template {
            let (line, col) = deck_el
                .map(|el| (el.span.line, el.span.col))
                .unwrap_or((0, 0));
            return Err(ParseError::Html {
                line,
                col,
                message: format!(
                    "template '{name}' cannot be loaded: corporate .pptx templates are not supported for in-memory projects"
                ),
            });
        }
        return Ok(());
    }
    let base_dir = files.base_dir();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let pkg = if let Some(path) = template_override {
            Some(load_template(path)?)
        } else if let Some(src) = template_attr {
            let (_, bytes) = security::read_asset(base_dir, Path::new(src)).map_err(|source| {
                crate::TemplateError::Io {
                    path: src.to_owned(),
                    source,
                }
            })?;
            Some(parse_template(&bytes)?)
        } else {
            None
        };
        if let Some(pkg) = pkg {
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
    fn table_auto_widths_merge_and_cell_styles_are_preserved() {
        let deck = parse_deck(r#"<deck><slide><table col-widths="auto"><tr>
          <th colspan="2" valign="top" padding="4pt 8pt" border-left-color="red"><p>Long header</p><p>Second</p></th>
        </tr><tr><td>A</td><td>B</td></tr></table></slide></deck>"#, None).unwrap();
        let NodeKind::Table {
            rows, col_widths, ..
        } = &deck.slides[0].root.children()[0].kind
        else {
            panic!("table expected")
        };
        assert_eq!(rows[0][0].colspan, 2);
        assert!(rows[0][1].merged_h);
        assert_eq!(rows[0][0].paragraphs.len(), 2);
        assert!(col_widths[0] > 1.0 && col_widths[1] > 1.0);
        assert_eq!(rows[0][0].padding, Some([4.0, 8.0, 4.0, 8.0]));
        assert_eq!(rows[0][0].valign, Some(presentlib_ir::VAlign::Top));
        assert_eq!(rows[0][0].border_left.as_deref(), Some("red"));
    }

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

    #[test]
    fn layout_slot_survives_script_expansion() {
        let html = r#"
        <deck>
          <script>export const n = 1;</script>
          <layout name="band"><slot /></layout>
          <slide layout="band"><p>{{ n }}</p></slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        let root = &deck.layouts[0].root;
        assert_eq!(root.children().len(), 1);
        assert_eq!(root.children()[0].tag, "slot");
    }

    #[test]
    fn layout_keeps_slot_as_flex_box_and_roots_as_layout() {
        let html = r#"
        <deck>
          <layout name="band">
            <box height="40pt"><p>Band</p></box>
            <slot />
          </layout>
          <layout name="sized">
            <slot width="300pt" />
          </layout>
          <layout name="flexed">
            <slot flex="3" id="body" class="main" />
          </layout>
          <layout name="styled">
            <slot style="height: 100pt" />
          </layout>
          <layout name="plain"><box><p>No slot</p></box></layout>
          <slide layout="band"><h1>Hi</h1></slide>
        </deck>
        "#;
        let deck = parse_deck(html, None).unwrap();
        assert_eq!(deck.layouts.len(), 5);
        assert!(deck.layouts.iter().all(|l| l.root.tag == "layout"));

        let band = &deck.layouts[0].root;
        assert_eq!(band.children().len(), 2);
        let slot = &band.children()[1];
        assert_eq!(slot.tag, "slot");
        assert!(matches!(slot.kind, NodeKind::Box { .. }));
        assert_eq!(slot.attrs.get("flex").map(String::as_str), Some("1"));

        let sized = &deck.layouts[1].root.children()[0];
        assert_eq!(sized.tag, "slot");
        assert_eq!(sized.attrs.get("width").map(String::as_str), Some("300pt"));
        assert!(!sized.attrs.contains_key("flex"));

        let flexed = &deck.layouts[2].root.children()[0];
        assert_eq!(flexed.attrs.get("flex").map(String::as_str), Some("3"));
        assert_eq!(flexed.id.as_deref(), Some("body"));
        assert_eq!(flexed.classes, ["main"]);

        let styled = &deck.layouts[3].root.children()[0];
        assert!(!styled.attrs.contains_key("flex"));

        assert!(
            deck.layouts[4]
                .root
                .children()
                .iter()
                .all(|n| n.tag != "slot")
        );
    }
}
