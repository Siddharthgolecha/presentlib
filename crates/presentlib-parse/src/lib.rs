//! HTML slide document and CSS stylesheet parser for presentlib.
//!
//! Also loads corporate `.pptx` / `.potx` templates (see [`template`]).

pub mod css;
mod html;
pub mod template;
mod template_guidance;
mod template_style;

use std::path::Path;

use presentlib_ir::{AssetProvider, Deck};
use thiserror::Error;

pub use html::{MAX_ELEMENT_DEPTH, MarkupScan, ScannedElement, ScannedText, scan_markup};
pub use template::{TemplateError, load_template, parse_template, sha256_hex};

#[cfg(feature = "script")]
pub use presentlib_script::{ExtensionContext, ExtensionRegistry, register_review_extensions};

/// Additive options for native compiler hosts.
#[derive(Default)]
pub struct CompilerOptions<'a> {
    pub template: Option<&'a Path>,
    #[cfg(feature = "script")]
    pub extensions: Option<&'a ExtensionRegistry>,
}

/// Options used by the stock native hosts.
#[cfg(feature = "script")]
pub fn native_host_options(template: Option<&Path>) -> CompilerOptions<'_> {
    static REGISTRY: std::sync::OnceLock<ExtensionRegistry> = std::sync::OnceLock::new();
    let extensions = REGISTRY.get_or_init(|| {
        let mut extensions = ExtensionRegistry::default();
        register_review_extensions(&mut extensions)
            .expect("valid built-in extension registrations");
        extensions
    });
    CompilerOptions {
        template,
        extensions: Some(extensions),
    }
}

/// Whether the QuickJS script engine (`<script>`, `p-for`, `p-if`, `{{ }}`, components) is built
/// into this parser. It cannot be built for `wasm32-unknown-unknown`.
pub const SCRIPT_ENGINE: bool = cfg!(feature = "script");

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("I/O error reading '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("HTML parse error at {line}:{col}: {message}")]
    Html {
        line: usize,
        col: usize,
        message: String,
    },
    #[error("CSS parse error: {0}")]
    Css(String),
    /// An error inside a file of an in-memory project ([`parse_deck_with_assets`]).
    #[error("{path}: {source}")]
    InFile {
        path: String,
        #[source]
        source: Box<ParseError>,
    },
    #[error("Compiler extension error: {0}")]
    Extension(String),
    #[error("Template error: {0}")]
    Template(#[from] TemplateError),
    #[error("Template error at {line}:{col} for '{path}': {source}")]
    ProjectTemplate {
        path: String,
        line: usize,
        col: usize,
        #[source]
        source: TemplateError,
    },
    #[cfg(feature = "script")]
    #[error("Script error: {0}")]
    Script(#[from] presentlib_script::ScriptError),
}

/// Parse a slide deck from an HTML string with an optional base directory for `<link>` stylesheets.
pub fn parse_deck_str(source: &str, base_dir: Option<&Path>) -> Result<Deck, ParseError> {
    parse_deck_str_with_options(source, base_dir, &CompilerOptions::default())
}

/// Parse source with options supplied by the compiler host.
pub fn parse_deck_str_with_options(
    source: &str,
    base_dir: Option<&Path>,
    options: &CompilerOptions<'_>,
) -> Result<Deck, ParseError> {
    html::parse_deck(source, &html::Files::fs(base_dir), None, options)
}

/// Parse a slide deck whose files all live in a host-provided project (no filesystem).
///
/// `<link rel="stylesheet" href>`, `<include src>`, `<slide src>` and `<link rel="component">`
/// are read from `assets` by project-relative path, resolved against the directory of `entry` (the project
/// directory that contains the entry file, `""` for the root) and then against the directory of
/// the including file. Paths that leave the project, and files that are missing or not UTF-8, give
/// [`ParseError::Io`]. A corporate template named by `<deck template="…">` is read as bytes
/// relative to the entry file and validated using the native template importer.
pub fn parse_deck_with_assets(
    source: &str,
    assets: &dyn AssetProvider,
    entry: &str,
) -> Result<Deck, ParseError> {
    html::parse_deck(
        source,
        &html::Files::project(assets, entry),
        None,
        &CompilerOptions::default(),
    )
}

/// Parse a CSS source with its project-local `@import` dependencies.
///
/// Imported paths resolve relative to the file that contains each import. Unreadable imports,
/// cycles, and paths that escape the source directory are retained as stylesheet diagnostics.
pub fn parse_stylesheet_with_imports(input: &str, file: &Path) -> Vec<presentlib_ir::Stylesheet> {
    html::parse_stylesheet_source(input, file)
}

/// Expand an in-memory project using the same template runtime as a native deck.
#[cfg(feature = "script")]
pub fn expand_project_markup(
    source: &str,
    assets: &dyn AssetProvider,
    entry: &str,
) -> Result<Vec<presentlib_ir::RawNode>, ParseError> {
    html::expand_source_roots(
        source,
        &html::Files::project(assets, entry),
        Some(Path::new(entry)),
        &CompilerOptions::default(),
    )
}

/// Lower markup already expanded by the isolated script worker.
pub fn parse_expanded_project_markup(
    roots: Vec<presentlib_ir::RawNode>,
    assets: &dyn AssetProvider,
    entry: &str,
) -> Result<Deck, ParseError> {
    html::lower_deck(
        roots,
        &html::Files::project(assets, entry),
        &CompilerOptions::default(),
    )
}

/// Scan project markup after resolving `<include>` and `<slide src>` sources.
pub fn scan_project_markup(
    source: &str,
    assets: &dyn AssetProvider,
    entry: &str,
) -> Result<MarkupScan, ParseError> {
    html::scan_project_markup(source, assets, entry)
}

/// Load and parse a slide deck from an `.html` file on disk.
pub fn parse_deck_file(path: &Path) -> Result<Deck, ParseError> {
    parse_deck_file_with_template(path, None)
}

/// Load a deck, using the supplied template path in place of the deck's template attribute.
pub fn parse_deck_file_with_template(
    path: &Path,
    template: Option<&Path>,
) -> Result<Deck, ParseError> {
    parse_deck_file_with_options(
        path,
        &CompilerOptions {
            template,
            ..Default::default()
        },
    )
}

/// Parse a file with options supplied by the compiler host.
pub fn parse_deck_file_with_options(
    path: &Path,
    options: &CompilerOptions<'_>,
) -> Result<Deck, ParseError> {
    let content = presentlib_ir::security::read_input(path)
        .and_then(|bytes| presentlib_ir::security::asset_text(path, bytes))
        .map_err(|source| ParseError::Io {
            path: path.display().to_string(),
            source,
        })?;
    html::parse_deck(
        &content,
        &html::Files::fs(path.parent()),
        Some(path),
        options,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::NodeKind;

    #[test]
    fn display_math_margin_attributes_are_recognized() {
        let deck = parse_deck_str(
            r#"<deck><slide><p placeholder="idx:1">
                <p>Before</p><math margin-top="8pt" margin-bottom="8pt">x</math><p>After</p>
            </p></slide></deck>"#,
            None,
        )
        .unwrap();
        assert!(
            deck.diagnostics
                .iter()
                .all(|d| !d.message.contains("margin-")),
            "{:?}",
            deck.diagnostics
        );
    }

    #[test]
    fn parses_codeblock_pre_code_and_inline_rich_tags() {
        let html = r##"
        <deck title="Code & Inline">
          <slide name="Agenda">
            <p>Use <code>cargo test</code>, <s>old</s> <del>way</del>, <mark>new</mark>, <a href="#slide-2">next</a></p>
            <codeblock lang="rust" title="main.rs" line-numbers highlight="1,2-3">
              fn main() {
                  let v: Vec<u32> = vec![1];
                  println!("{:?}", v);
              }
            </codeblock>
            <pre><code class="language-python">
              def hi(x: int):
                  return x < 10
            </code></pre>
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let children = deck.slides[0].root.children();
        assert_eq!(children.len(), 3);

        if let NodeKind::Text { paragraphs, .. } = &children[0].kind {
            assert!(
                paragraphs[0]
                    .iter()
                    .any(|s| s.code && s.text == "cargo test")
            );
            assert!(paragraphs[0].iter().any(|s| s.strikethrough == Some(true)));
            assert!(
                paragraphs[0]
                    .iter()
                    .any(|s| s.highlight.as_deref() == Some("mark"))
            );
            assert!(
                paragraphs[0]
                    .iter()
                    .any(|s| s.href.as_deref() == Some("#slide-2"))
            );
        } else {
            panic!("expected text node");
        }

        if let NodeKind::CodeBlock {
            code,
            lang,
            line_numbers,
            highlight_lines,
            title,
            ..
        } = &children[1].kind
        {
            assert_eq!(lang.as_deref(), Some("rust"));
            assert!(*line_numbers);
            assert_eq!(highlight_lines, &[1, 2, 3]);
            assert_eq!(title.as_deref(), Some("main.rs"));
            assert!(code.contains("Vec<u32>"));
            assert!(code.starts_with("fn main()"));
        } else {
            panic!("expected codeblock node");
        }

        if let NodeKind::CodeBlock { code, lang, .. } = &children[2].kind {
            assert_eq!(lang.as_deref(), Some("python"));
            assert!(code.contains("return x < 10"));
        } else {
            panic!("expected pre/code codeblock node");
        }
    }

    #[test]
    fn parses_combo_chart_secondary_axis_and_trendline() {
        let html = r#"
        <deck>
          <slide>
            <chart kind="combo" categories="Q1, Q2, Q3">
              <series name="Rev" kind="column" values="10, 20, 30">
                <trendline type="polynomial" order="2" display-r2 />
              </series>
              <series name="Margin" kind="line" axis="right" values="12, 15, 19" />
              <axis pos="right" title="%" gridlines="false" />
            </chart>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        if let NodeKind::Chart(spec) = &deck.slides[0].root.children()[0].kind {
            assert_eq!(spec.kind, presentlib_ir::ChartKind::Combo);
            assert_eq!(spec.series.len(), 2);
            assert_eq!(spec.series[0].kind, Some(presentlib_ir::SeriesKind::Column));
            assert!(!spec.series[0].secondary_axis);
            assert_eq!(spec.series[0].trendlines.len(), 1);
            assert_eq!(
                spec.series[0].trendlines[0].kind,
                presentlib_ir::TrendlineKind::Polynomial(2)
            );
            assert!(spec.series[0].trendlines[0].display_r2);
            assert_eq!(spec.series[1].kind, Some(presentlib_ir::SeriesKind::Line));
            assert!(spec.series[1].secondary_axis);
        } else {
            panic!("expected chart node");
        }
    }

    #[test]
    fn parses_custom_error_bars_and_data_table() {
        let html = r#"<deck><slide><chart kind="column"><series name="A" values="3,4">
          <error-bars type="custom" plus="0.4,0.5" minus="0.2,0.3" />
        </series><data-table /></chart></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let NodeKind::Chart(spec) = &deck.slides[0].root.children()[0].kind else {
            panic!("expected chart node");
        };
        assert!(spec.data_table);
        let bars = spec.series[0].error_bars.as_ref().unwrap();
        assert!(matches!(
            bars.kind,
            presentlib_ir::ErrorBarKind::Custom { .. }
        ));
    }

    #[test]
    fn nested_sunburst_parses_two_levels_and_reports_invalid_hierarchies() {
        let mut deep = String::new();
        for _ in 0..=presentlib_ir::MAX_TREEMAP_DEPTH {
            deep.push_str(r#"<item label="Level">"#);
        }
        deep.push_str(r#"<item label="Leaf" value="1"/>"#);
        for _ in 0..=presentlib_ir::MAX_TREEMAP_DEPTH {
            deep.push_str("</item>");
        }

        let mut many = String::new();
        for value in 0..4096 {
            many.push_str(&format!(r#"<item label="Leaf{value}" value="1"/>"#));
        }
        let deep_path = std::iter::repeat_n("Level", presentlib_ir::MAX_TREEMAP_DEPTH + 1)
            .collect::<Vec<_>>()
            .join("/");
        let html = format!(
            r#"<deck><slide>
              <chart kind="sunburst" id="nested"><item label="Region"><item label="City" value="2"/></item></chart>
              <chart kind="sunburst" id="paths"><item path="Region/City" value="3"/></chart>
              <chart kind="sunburst" id="mixed"><item label="Group"><item label="Leaf" value="4"/></item><item path="Other/Leaf" value="5"/></chart>
              <chart kind="sunburst" id="interior"><item label="Group" value="9"><item label="Leaf" value="4"/></item></chart>
              <chart kind="sunburst" id="deep">{deep}</chart>
              <chart kind="sunburst" id="overdeep-paths"><item path="{deep_path}" value="9"/><item path="North/City" value="2"/></chart>
              <chart kind="sunburst" id="many"><item label="Group">{many}</item></chart>
            </slide></deck>"#
        );
        let deck = parse_deck_str(&html, None).unwrap();
        let charts: Vec<_> = deck.slides[0]
            .root
            .children()
            .iter()
            .filter_map(|node| match &node.kind {
                NodeKind::Chart(spec) => Some((node.id.as_deref().unwrap_or(""), spec)),
                _ => None,
            })
            .collect();

        let nested = charts.iter().find(|(id, _)| *id == "nested").unwrap().1;
        let entries = &nested.chart_ex.as_ref().unwrap().entries;
        assert_eq!(
            entries,
            &[presentlib_ir::ChartExEntry {
                label: "City".into(),
                value: 2.0,
                total: false,
                path: vec!["Region".into(), "City".into()],
            }]
        );

        let paths = charts.iter().find(|(id, _)| *id == "paths").unwrap().1;
        assert_eq!(
            paths.chart_ex.as_ref().unwrap().entries,
            [presentlib_ir::ChartExEntry {
                label: String::new(),
                value: 3.0,
                total: false,
                path: vec!["Region".into(), "City".into()],
            }]
        );

        let mixed = charts.iter().find(|(id, _)| *id == "mixed").unwrap().1;
        assert_eq!(
            mixed.chart_ex.as_ref().unwrap().entries,
            [presentlib_ir::ChartExEntry {
                label: "Leaf".into(),
                value: 4.0,
                total: false,
                path: vec!["Group".into(), "Leaf".into()],
            }]
        );
        assert!(mixed.validate_native_features().is_ok());
        assert!(deck.diagnostics.iter().any(|diagnostic| {
            diagnostic.node_id.as_deref() == Some("mixed")
                && diagnostic.message.contains("path= entries were ignored")
        }));
        assert!(deck.diagnostics.iter().any(|diagnostic| {
            diagnostic.node_id.as_deref() == Some("interior")
                && diagnostic.message.contains("interior items")
        }));
        assert!(deck.diagnostics.iter().any(|diagnostic| {
            diagnostic.node_id.as_deref() == Some("deep")
                && diagnostic.message.contains("depth exceeds")
        }));

        let overdeep_paths = charts
            .iter()
            .find(|(id, _)| *id == "overdeep-paths")
            .unwrap()
            .1;
        assert_eq!(
            overdeep_paths.chart_ex.as_ref().unwrap().entries,
            [presentlib_ir::ChartExEntry {
                label: String::new(),
                value: 2.0,
                total: false,
                path: vec!["North".into(), "City".into()],
            }]
        );
        assert!(overdeep_paths.validate_native_features().is_ok());
        assert!(deck.diagnostics.iter().any(|diagnostic| {
            diagnostic.node_id.as_deref() == Some("overdeep-paths")
                && diagnostic.message.contains("depth exceeds")
        }));

        let many_chart = charts.iter().find(|(id, _)| *id == "many").unwrap().1;
        assert!(many_chart.chart_ex.as_ref().unwrap().entries.len() < 4096);
        assert!(deck.diagnostics.iter().any(|diagnostic| {
            diagnostic.node_id.as_deref() == Some("many")
                && diagnostic.message.contains("item limit")
        }));
    }

    #[test]
    fn parses_richer_transitions_and_animations() {
        use presentlib_ir::{
            AnimationKind, AnimationTrigger, Direction, TransitionKind, TransitionOption,
        };
        let html = r#"
        <deck>
          <slide transition="morph" transition-duration="700ms" transition-option="words">
            <h1 animate="fly-in" animate-dir="left" animate-trigger="with-previous" animate-delay="150ms">Hi</h1>
            <p animate="grow" animate-trigger="after-previous" animate-order="2">Scale</p>
            <p animate="fade-out">Bye</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let tr = deck.slides[0].transition.unwrap();
        assert_eq!(tr.kind, TransitionKind::Morph);
        assert_eq!(tr.duration_ms, 700);
        assert_eq!(tr.option, Some(TransitionOption::Words));

        let children = deck.slides[0].root.children();
        let a0 = children[0].animate.unwrap();
        assert_eq!(a0.kind, AnimationKind::FlyIn);
        assert_eq!(a0.direction, Some(Direction::Left));
        assert_eq!(a0.trigger, AnimationTrigger::WithPrevious);
        assert_eq!(a0.delay_ms, 150);

        let a1 = children[1].animate.unwrap();
        assert_eq!(a1.kind, AnimationKind::Grow);
        assert_eq!(a1.trigger, AnimationTrigger::AfterPrevious);

        let a2 = children[2].animate.unwrap();
        assert_eq!(a2.kind, AnimationKind::FadeOut);
    }
}
