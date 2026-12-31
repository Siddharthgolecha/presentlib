use std::path::Path;
use std::sync::Arc;

use presentlib_ir::security;
use presentlib_ir::{Deck, Node, RawElement as DomElement, RawNode as DomNode, SlideSize};

use crate::template::{load_template, parse_project_template, parse_template_asset};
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
mod transition;
mod util;

use deck::{collect_deck_items, find_element_recursive};
pub(crate) use files::Files;
#[cfg(feature = "script")]
use includes::collect_linked_components;
use includes::resolve_includes;
use tokenizer::HtmlParser;
pub use tokenizer::MAX_ELEMENT_DEPTH;

pub(crate) fn parse_stylesheet_source(input: &str, path: &Path) -> Vec<presentlib_ir::Stylesheet> {
    deck::parse_stylesheet_source(input, path)
}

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
    pub file: Option<String>,
    /// Ancestor tags from the document root to the element's parent.
    pub ancestors: Vec<String>,
}

/// One run of ordinary text found by [`scan_markup`] (not raw bodies such as `<style>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedText {
    pub text: String,
    /// 1-based position of the first character.
    pub line: usize,
    pub col: usize,
    /// Project file containing the text, when markup came from a resolved include.
    pub file: Option<String>,
    /// Ancestor tags from the document root to the text's containing element.
    pub ancestors: Vec<String>,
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
    let mut nodes = parser.parse_nodes(None)?;
    tokenizer::restore_literal_braces(&mut nodes);
    let mut source_texts: Vec<ScannedText> = parser
        .take_text_log()
        .into_iter()
        .map(|(line, col, text)| ScannedText {
            text,
            line,
            col,
            file: None,
            ancestors: Vec::new(),
        })
        .collect();
    let mut text_positions: std::collections::VecDeque<(usize, usize)> =
        parser.take_text_positions().into();
    let mut scan = MarkupScan::default();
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
            file: None,
            ancestors: Vec::new(),
        });
        pending.extend(el.children.iter().rev());
    }
    fn collect_text_ancestry(
        nodes: &[DomNode],
        ancestors: &mut Vec<String>,
        texts: &mut [ScannedText],
        positions: &mut std::collections::VecDeque<(usize, usize)>,
    ) {
        for node in nodes {
            match node {
                DomNode::Text(_) => {
                    if let Some((line, col)) = positions.pop_front()
                        && let Some(text) = texts.iter_mut().find(|text| {
                            text.line == line && text.col == col && text.ancestors.is_empty()
                        })
                    {
                        text.ancestors.clone_from(ancestors);
                    }
                }
                DomNode::LocatedText { .. } => {}
                DomNode::Element(element) => {
                    ancestors.push(element.tag.clone());
                    collect_text_ancestry(&element.children, ancestors, texts, positions);
                    ancestors.pop();
                }
            }
        }
    }
    collect_text_ancestry(
        &nodes,
        &mut Vec::new(),
        &mut source_texts,
        &mut text_positions,
    );
    scan.texts = source_texts;
    Ok(scan)
}

pub(crate) fn parse_deck(
    source: &str,
    files: &Files<'_>,
    source_file: Option<&Path>,
    options: &CompilerOptions<'_>,
) -> Result<Deck, ParseError> {
    let roots = expand_source_roots(source, files, source_file, options)?;
    lower_deck(roots, files, options)
}

pub(crate) fn lower_deck(
    mut roots: Vec<DomNode>,
    files: &Files<'_>,
    options: &CompilerOptions<'_>,
) -> Result<Deck, ParseError> {
    let mut deck = Deck::default();

    let deck_el = find_element_recursive(&roots, "deck");
    populate_deck_metadata(&mut deck, deck_el, &roots);
    apply_template(&mut deck, files, options.template, deck_el)?;
    lower::select_picture_sources(&mut roots, deck.size, &mut deck.diagnostics);
    lower::select_media_sources(&mut roots, files, &mut deck.diagnostics);

    let elements_to_scan: &[DomNode] = match find_element_recursive(&roots, "deck") {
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

    for (index, slide) in deck.slides.iter_mut().enumerate() {
        transition::validate_morph_ids(&mut slide.root, index + 1, &mut deck.diagnostics);
        advisories::collect_native_advisories(&slide.root, index + 1, &mut deck.diagnostics);
    }
    Ok(deck)
}

pub(crate) fn expand_source_roots(
    source: &str,
    files: &Files<'_>,
    source_file: Option<&Path>,
    _options: &CompilerOptions<'_>,
) -> Result<Vec<DomNode>, ParseError> {
    files.charge_source_bytes(source.len())?;
    let mut parser = source_file
        .map_or_else(
            || HtmlParser::new(source),
            |path| HtmlParser::from_file(source, path),
        )
        .with_max_depth(files.max_depth());
    let parsed_roots = parser.parse_nodes(None)?;
    let raw_roots = resolve_includes(&parsed_roots, files, None)?;
    #[cfg(feature = "script")]
    let mut roots = if security::allows_scripts() {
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
    let mut roots = components::expand_static_components(&raw_roots)?;
    // Braces written as character references were kept out of template expansion; restore them.
    tokenizer::restore_literal_braces(&mut roots);
    Ok(roots)
}

/// Scan project markup after resolving `<include>` and `<slide src>` sources.
pub fn scan_project_markup(
    source: &str,
    assets: &dyn presentlib_ir::AssetProvider,
    entry: &str,
) -> Result<MarkupScan, ParseError> {
    scan_project_markup_inner(source, assets, entry)
}

fn scan_project_markup_inner(
    source: &str,
    assets: &dyn presentlib_ir::AssetProvider,
    entry: &str,
) -> Result<MarkupScan, ParseError> {
    let files = Files::project(assets, entry);
    files.charge_source_bytes(source.len())?;
    let mut parser = HtmlParser::from_file(source, Path::new(entry))
        .with_max_depth(files.max_depth())
        .with_source_text_log();
    let mut roots = parser.parse_nodes(None)?;
    tokenizer::restore_literal_braces(&mut roots);
    let mut source_texts: Vec<ScannedText> = parser
        .take_source_text_log()
        .into_iter()
        .map(|(line, col, text, file)| ScannedText {
            text,
            line,
            col,
            file: Some(file),
            ancestors: Vec::new(),
        })
        .collect();
    let mut included_texts = Vec::new();
    let mut source_positions: std::collections::VecDeque<(usize, usize)> =
        parser.take_source_text_positions().into();
    let mut scan = MarkupScan::default();
    fn visit(
        nodes: &[DomNode],
        scan: &mut MarkupScan,
        ancestors: &mut Vec<String>,
        source_texts: &mut [ScannedText],
    ) {
        for node in nodes {
            let DomNode::Element(el) = node else {
                if let DomNode::LocatedText {
                    line, col, file, ..
                } = node
                    && let Some(file) = file.as_ref()
                    && let Some(text) = source_texts.iter_mut().find(|text| {
                        text.line == *line
                            && text.col == *col
                            && text.file.as_deref() == Some(file.to_string_lossy().as_ref())
                    })
                {
                    text.ancestors.clone_from(ancestors);
                }
                continue;
            };
            let mut attrs: Vec<_> = el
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
                file: el
                    .source_file
                    .as_ref()
                    .map(|path| path.display().to_string()),
                ancestors: ancestors.clone(),
            });
            ancestors.push(el.tag.clone());
            visit(&el.children, scan, ancestors, source_texts);
            ancestors.pop();
        }
    }
    fn set_included_ancestry(
        nodes: &[DomNode],
        ancestors: &mut Vec<String>,
        texts: &mut [ScannedText],
        positions: &mut std::collections::VecDeque<(String, usize, usize)>,
    ) {
        for node in nodes {
            match node {
                DomNode::Text(_) => {
                    if let Some((file, line, col)) = positions.pop_front()
                        && let Some(text) = texts.iter_mut().find(|text| {
                            text.file.as_deref() == Some(file.as_str())
                                && text.line == line
                                && text.col == col
                        })
                    {
                        text.ancestors.clone_from(ancestors);
                    }
                }
                DomNode::LocatedText { .. } => {}
                DomNode::Element(element) => {
                    ancestors.push(element.tag.clone());
                    set_included_ancestry(&element.children, ancestors, texts, positions);
                    ancestors.pop();
                }
            }
        }
    }
    let mut roots = roots;
    fn anchor_entry_text(
        nodes: &mut [DomNode],
        entry: &str,
        positions: &mut std::collections::VecDeque<(usize, usize)>,
    ) {
        for node in nodes {
            match node {
                DomNode::Element(element) => {
                    anchor_entry_text(&mut element.children, entry, positions);
                }
                DomNode::Text(_) => {
                    let Some((line, col)) = positions.pop_front() else {
                        continue;
                    };
                    let old = std::mem::replace(node, DomNode::Text(String::new()));
                    let DomNode::Text(text) = old else {
                        unreachable!()
                    };
                    *node = DomNode::LocatedText {
                        text,
                        line,
                        col,
                        file: Some(std::path::PathBuf::from(entry)),
                    };
                }
                DomNode::LocatedText { .. } => {}
            }
        }
    }
    anchor_entry_text(&mut roots, entry, &mut source_positions);
    let roots = resolve_includes(&roots, &files, Some(&mut included_texts))?;
    visit(&roots, &mut scan, &mut Vec::new(), &mut source_texts);
    let mut included_positions: std::collections::VecDeque<(String, usize, usize)> = included_texts
        .iter()
        .map(|text| (text.file.clone().unwrap_or_default(), text.line, text.col))
        .collect();
    set_included_ancestry(
        &roots,
        &mut Vec::new(),
        &mut included_texts,
        &mut included_positions,
    );
    scan.texts.extend(source_texts);
    scan.texts.extend(included_texts);
    scan.texts
        .sort_by_key(|text| (text.file.clone(), text.line, text.col));
    Ok(scan)
}

fn populate_deck_metadata(deck: &mut Deck, deck_el: Option<&DomElement>, roots: &[DomNode]) {
    if let Some(el) = deck_el {
        advisories::check_deck_attributes(el, &mut deck.diagnostics);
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
        deck.template_footers = el
            .attrs
            .get("footers")
            .and_then(|v| advisories::parse_template_footers(v))
            .unwrap_or(false);
        deck.bind_auto = el
            .attrs
            .get("bind")
            .and_then(|v| advisories::parse_bind(v))
            .unwrap_or(false);
        deck.no_template_fidelity = el
            .attrs
            .get("template-fidelity")
            .and_then(|v| advisories::parse_switch(v))
            .is_some_and(|on| !on);
        deck.metadata.author = el.attrs.get("author").cloned();
        deck.metadata.start_slide_number = el
            .attrs
            .get("start-slide-number")
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|&number| number != 1 && number <= 32_767);
        deck.metadata.subject = el.attrs.get("subject").cloned();
        deck.metadata.company = el.attrs.get("company").cloned();
        deck.metadata.description = el.attrs.get("description").cloned();
        deck.metadata.keywords = el.attrs.get("keywords").cloned();
        (deck.default_transition, deck.default_advance) =
            transition::settings(el, (None, Default::default()), None, &mut deck.diagnostics);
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
    let pkg = if files.is_project() {
        let Some(name) = &deck.template else {
            return Ok(());
        };
        let (line, col) = deck_el
            .map(|el| (el.span.line, el.span.col))
            .unwrap_or((1, 1));
        let pkg = files
            .read_project_template(name)
            .and_then(|bytes| parse_project_template(&bytes))
            .map_err(|source| ParseError::ProjectTemplate {
                path: name.clone(),
                line,
                col,
                source,
            })?;
        Some(pkg)
    } else if let Some(path) = template_override {
        Some(load_template(path)?)
    } else if let Some(src) = template_attr {
        let (_, bytes) =
            security::read_asset(files.base_dir(), Path::new(src)).map_err(|source| {
                crate::TemplateError::Io {
                    path: src.to_owned(),
                    source,
                }
            })?;
        Some(parse_template_asset(&bytes)?)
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
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::parse_deck_str as parse_deck;
    use presentlib_ir::{NodeKind, TextField};

    #[test]
    fn ordinary_include_resolution_does_not_log_text_for_scanning() {
        let markup = r#"<deck><include src="part.html" /></deck>"#;
        let mut assets = presentlib_ir::MemoryAssets::new();
        assets
            .insert("part.html", b"<slide>{{ included }}</slide>".to_vec())
            .unwrap();
        let files = super::Files::project(&assets, "deck.html");
        let mut parser = super::HtmlParser::from_file(markup, Path::new("deck.html"))
            .with_max_depth(files.max_depth());
        let parsed = parser.parse_nodes(None).unwrap();
        let resolved = super::resolve_includes(&parsed, &files, None).unwrap();
        assert!(
            matches!(&resolved[0], presentlib_ir::RawNode::Element(element)
            if element.tag == "deck" && !element.children.is_empty())
        );
    }

    #[test]
    fn project_scan_keeps_included_text_source_and_actual_component_ancestry() {
        let mut assets = presentlib_ir::MemoryAssets::new();
        assets
            .insert("part.html", b"<card>{{ included }}</card>".to_vec())
            .unwrap();
        let scan = crate::scan_project_markup(
            "<deck><component name=\"card\"><slot /></component><slide><include src=\"part.html\" /></slide></deck>",
            &assets,
            "deck.html",
        )
        .unwrap();
        let text = scan
            .texts
            .iter()
            .find(|text| text.text.contains("included"))
            .unwrap();
        assert_eq!(text.file.as_deref(), Some("part.html"));
        assert_eq!(text.ancestors, ["deck", "slide", "card"]);
    }

    #[test]
    fn project_scan_anchors_entry_text_before_resolving_prior_include() {
        let mut assets = presentlib_ir::MemoryAssets::new();
        assets
            .insert("parts/before.html", b"<p>before</p>".to_vec())
            .unwrap();
        let scan = crate::scan_project_markup(
            "<include src=\"parts/before.html\"/><card>{{ heading }}</card>",
            &assets,
            "deck.html",
        )
        .unwrap();
        let heading = scan
            .texts
            .iter()
            .find(|text| text.text.contains("heading"))
            .unwrap();
        assert_eq!(heading.file.as_deref(), Some("deck.html"));
        assert_eq!(heading.ancestors, ["card"]);
    }

    #[test]
    fn custom_show_members_keep_order_and_invalid_references_fail() {
        let deck = parse_deck(r#"<deck><slide name="intro"/><slide name="kpis"/><slide name="decision"/><custom-show name="Executive" slides="decision,intro,kpis" /></deck>"#, None).unwrap();
        assert_eq!(deck.custom_shows[0].slides, [2, 0, 1]);
        assert!(parse_deck(r##"<deck><slide name="intro"><a href="#show:Executive">Run</a></slide><custom-show name="Executive" slides="intro"/></deck>"##, None).is_err());
        for source in [
            r#"<deck><slide name="intro"/><custom-show name="Executive" slides="intro,missing"/></deck>"#,
            r#"<deck><slide name="intro"/><custom-show name="Executive" slides="intro"/><custom-show name="executive" slides="intro"/></deck>"#,
        ] {
            assert!(parse_deck(source, None).is_err());
        }
    }

    #[test]
    fn selects_local_media_sources_in_order_without_losing_captions() {
        let markup = r#"<deck><slide>
          <video poster="poster.png">
            <source src="missing.mp4" type="video/mp4">
            <source src="first.mp4" type="audio/mpeg">
            <source src="https://example.invalid/remote.mp4">
            <source src="second.webm" type="video/webm; codecs=vp9">
            <source src="first.mp4">
            <track src="captions.vtt" label="English" kind="captions">
          </video>
          <audio src="explicit.mp3"><source src="alternative.m4a"></audio>
          <audio><source src="alternative.m4a" type="audio/mp4"></audio>
          <video><source src="missing.mp4"><source src="first.mp4" type="audio/mpeg"></video>
        </slide></deck>"#;
        let mut assets = presentlib_ir::MemoryAssets::new();
        for asset in ["first.mp4", "second.webm", "alternative.m4a"] {
            assets.insert(asset, vec![1]).unwrap();
        }
        let deck = crate::parse_deck_with_assets(markup, &assets, "deck.html").unwrap();
        let children = deck.slides[0].root.children();
        assert!(
            matches!(&children[0].kind, NodeKind::Media { src, poster, tracks, .. }
            if src == "second.webm" && poster.as_deref() == Some("poster.png") && tracks.len() == 1)
        );
        assert!(matches!(&children[1].kind, NodeKind::Media { src, .. } if src == "explicit.mp3"));
        assert!(
            matches!(&children[2].kind, NodeKind::Media { src, .. } if src == "alternative.m4a")
        );
        assert!(
            deck.diagnostics
                .iter()
                .any(|item| item.message.contains("1 unavailable, 1 unsupported"))
        );
    }

    #[test]
    fn resolves_media_sources_from_included_markup() {
        let markup = r#"<deck><slide src="slides/clip.html"></slide></deck>"#;
        let mut assets = presentlib_ir::MemoryAssets::new();
        assets
            .insert(
                "slides/clip.html",
                b"<video><source src='clip.mp4'></video>".to_vec(),
            )
            .unwrap();
        assets.insert("slides/clip.mp4", vec![1]).unwrap();
        let deck = crate::parse_deck_with_assets(markup, &assets, "deck.html").unwrap();
        assert!(
            matches!(&deck.slides[0].root.children()[0].kind, NodeKind::Media { src, .. }
            if src == "slides/clip.mp4")
        );
    }

    #[test]
    fn picture_sources_follow_the_authored_slide_size() {
        let markup = r#"<deck size="SIZE"><slide><box>
            <picture><source media="(resolution: 2dppx)" src="invalid.png" />
                <source media="(orientation: portrait) and (max-width: 600pt)"
                    srcset="portrait.png 1x, portrait-2x.png 2x" />
                <source media="(min-width: 900pt)" src="landscape.png" />
                <img src="fallback.png" alt="Image description" />
            </picture></box></slide></deck>"#;
        for (size, expected_src) in [
            ("16:9", "landscape.png"),
            ("540x960", "fallback.png"),
            ("700x700", "fallback.png"),
        ] {
            let deck = parse_deck(&markup.replace("SIZE", size), None).unwrap();
            let picture = &deck.slides[0].root.children()[0].children()[0];
            assert!(matches!(&picture.kind, NodeKind::Image { src, .. } if src == expected_src));
            if size == "540x960" {
                assert_eq!(
                    picture.attrs.get("srcset").map(String::as_str),
                    Some("portrait.png 1x, portrait-2x.png 2x")
                );
            }
            assert_eq!(picture.alt_text(), Some("Image description"));
            let diagnostic = deck
                .diagnostics
                .iter()
                .find(|item| item.message.starts_with("unsupported <source> media query"))
                .unwrap();
            assert_eq!(diagnostic.span.unwrap().line, 2);
        }
    }

    #[test]
    fn non_breaking_spaces_survive_decoding_and_collapsing() {
        assert_eq!(
            super::tokenizer::decode_entities("2.4&nbsp;m"),
            "2.4\u{a0}m"
        );
        assert_eq!(
            super::tokenizer::decode_entities("&amp;lt; &amp;nbsp;"),
            "&lt; &nbsp;"
        );
        assert_eq!(
            super::inline::collapse_whitespace("a \u{a0}\u{a0} b\n\t c"),
            "a \u{a0}\u{a0} b c"
        );
    }

    #[test]
    fn decodes_numeric_references_in_text_and_attributes_once() {
        let html = r##"<deck><slide>&#160;Loose&#xA0;<p title="&#169; &#XA9;">
            &nbsp;&#0169;&#160;&#x1F680;&amp;#169;&#38;#169;&#xA0;
        </p></slide></deck>"##;
        let deck = parse_deck(html, None).unwrap();
        let children = deck.slides[0].root.children();
        let text = |kind: &NodeKind| {
            let NodeKind::Text { paragraphs, .. } = kind else {
                panic!("text expected");
            };
            paragraphs[0][0].text.clone()
        };
        assert_eq!(text(&children[0].kind), "\u{a0}Loose\u{a0}");
        assert_eq!(children[1].tooltip.as_deref(), Some("© ©"));
        assert_eq!(text(&children[1].kind), "\u{a0}©\u{a0}🚀&#169;&#169;\u{a0}");
        assert_eq!(
            super::tokenizer::decode_entities("&#128; &#0; &#xD800; &#x110000; &#xZZ; &#;"),
            "€ � � � &#xZZ; &#;"
        );
    }

    #[test]
    fn braces_written_as_character_references_stay_out_of_templates() {
        use presentlib_ir::security::{CompileOptions, SecurityPolicy};

        let text = |kind: &NodeKind| {
            let NodeKind::Text { paragraphs, .. } = kind else {
                panic!("text expected");
            };
            paragraphs[0]
                .iter()
                .map(|run| run.text.as_str())
                .collect::<String>()
        };
        let html = r#"<deck><script>const n = 1;</script><slide notes="&#123;{ n }}">
            <p title="&lbrace;{ n }}">&#123;&#123; r.name }} &#x7B;{ n }} {{ n + 1 }}</p>
        </slide></deck>"#;
        let deck = parse_deck(html, None).unwrap();
        let slide = &deck.slides[0];
        assert_eq!(slide.notes.as_deref(), Some("{{ n }}"));
        let p = &slide.root.children()[0];
        assert_eq!(p.tooltip.as_deref(), Some("{{ n }}"));
        assert_eq!(text(&p.kind), "{{ r.name }} {{ n }} 2");

        // Without the script engine the escaped braces come back the same way.
        let deck = CompileOptions {
            security: SecurityPolicy::untrusted(),
            ..Default::default()
        }
        .run(|| parse_deck(r#"<deck><slide><p>&#123;{ n }}</p></slide></deck>"#, None))
        .unwrap();
        assert_eq!(text(&deck.slides[0].root.children()[0].kind), "{{ n }}");
    }

    #[cfg(feature = "script")]
    #[test]
    fn code_blocks_keep_template_syntax_literal_while_expanding_attributes() {
        let html = r#"<deck><script>const n = 42;</script><slide>
            <codeblock p-for="i in 1" title="{{ n }}">raw {{ n }} &#123;{ n }} &amp;lt;</codeblock>
            <pre>plain {{ n }}</pre>
            <pre><code class="language-{{ 'rust' }}">wrapped {{ n }}</code></pre>
            <p>{{ n }}</p>
        </slide></deck>"#;
        let deck = parse_deck(html, None).unwrap();
        let nodes = deck.slides[0].root.children();
        assert_eq!(nodes.len(), 4);
        for (node, expected) in nodes.iter().zip([
            "raw {{ n }} {{ n }} &lt;",
            "plain {{ n }}",
            "wrapped {{ n }}",
        ]) {
            assert!(matches!(&node.kind, NodeKind::CodeBlock { code, .. } if code == expected));
        }
        assert!(matches!(&nodes[0].kind, NodeKind::CodeBlock { title, .. }
            if title.as_deref() == Some("42")));
        assert!(matches!(&nodes[2].kind, NodeKind::CodeBlock { lang, .. }
            if lang.as_deref() == Some("rust")));
        assert!(matches!(&nodes[3].kind, NodeKind::Text { paragraphs, .. }
            if paragraphs[0][0].text == "42"));
    }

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
