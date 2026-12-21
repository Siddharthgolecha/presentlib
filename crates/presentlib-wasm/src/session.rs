//! The compiler session behind the playground, free of any `wasm_bindgen` types so every path is
//! unit-testable natively. [`crate::Compiler`] is a thin shell over [`Session`].
//!
//! A session owns the expensive, reusable state: the bundled-font [`FontSystem`], the
//! [`FontCatalog`] derived from it, and the in-memory binary assets. Text files travel in each
//! request, so the session never holds stale source.

use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use cosmic_text::FontSystem;
use presentlib_fonts::{FontCatalog, FontFace, add_user_font, bundled_font_system, list_faces};
use presentlib_ir::{
    AssetLimits, AssetProvider, Deck, FontResolver, MemoryAssets, Node, NodeKind, SlideSize,
    normalize_asset_path,
};
use presentlib_layout::slide_links::{SlideLink, slide_links};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutOptions, layout_deck_with};
use presentlib_parse::{parse_deck_with_assets, scan_markup};
use presentlib_pptx::{PptxOptions, render_pptx_bytes_with};
use presentlib_style::style_deck;
use presentlib_svg::playback::{
    LayerMode, PlaybackArtwork, PlaybackSettings, prepare_playback_slide,
};
use presentlib_svg::{
    DEFAULT_PREVIEW_BYTE_LIMIT, SharedAssets, SvgOptions, render_deck_svgs_with_fonts_bounded,
};
use serde::{Deserialize, Serialize};

use crate::diag::{self, Diagnostic, Severity};

/// Largest total size of the text files in one request.
pub const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
/// Most slides one deck may contain.
pub const MAX_SLIDES: usize = 200;
/// Most layout nodes one deck may contain (a guard against pathological markup).
pub const MAX_NODES: usize = 100_000;
/// Most files in one request.
pub const MAX_FILES: usize = 64;
/// Smallest and largest accepted slide edge, in points.
const MIN_SLIDE_PT: f32 = 10.0;
const MAX_SLIDE_PT: f32 = 5000.0;

const DEFAULT_ENTRY: &str = "deck.html";

/// A compile or export request (`CompileRequest` in `playground/src/sdk/types.ts`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Request {
    pub entry: String,
    pub files: BTreeMap<String, String>,
    pub show_boxes: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub parse_ms: Option<f64>,
    pub style_ms: Option<f64>,
    pub layout_ms: Option<f64>,
    pub svg_ms: Option<f64>,
    pub total_ms: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Substitution {
    pub requested: String,
    pub actual: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FontUse {
    pub used: Vec<String>,
    pub substituted: Vec<Substitution>,
}

/// The JSON returned by `Compiler.compile` (`CompileResponse` in the SDK types).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub ok: bool,
    pub svgs: Vec<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub slide_count: usize,
    pub playback: Vec<PlaybackSettings>,
    pub slide_links: Vec<Vec<SlideLink>>,
    pub revision: u32,
    pub width: f32,
    pub height: f32,
    pub title: Option<String>,
    pub timings: Timings,
    pub fonts: FontUse,
}

/// One node of [`Inspection`], in slide points.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectNode {
    pub id: Option<String>,
    pub tag: String,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectSlide {
    pub index: usize,
    pub width: f32,
    pub height: f32,
    pub nodes: Vec<InspectNode>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Inspection {
    pub slides: Vec<InspectSlide>,
}

/// Wall-clock source supplied by the host (`performance.now()` in a browser worker); `None` on
/// native tests. Keeps `std::time::Instant`, which traps on `wasm32-unknown-unknown`, out of here.
pub type Clock = Option<fn() -> f64>;

/// Everything one pipeline run produces.
struct Built {
    deck: LayoutDeck,
    project: MemoryAssets,
    diagnostics: Vec<Diagnostic>,
    timings: Timings,
}

pub struct Session {
    fonts: FontSystem,
    catalog: FontCatalog,
    assets: MemoryAssets,
    clock: Clock,
    playback_revision: u32,
    playback_source: Option<(LayoutDeck, MemoryAssets)>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Session {
    pub fn new(clock: Clock) -> Self {
        let fonts = bundled_font_system();
        let catalog = FontCatalog::from_font_system(&fonts);
        Self {
            fonts,
            catalog,
            assets: MemoryAssets::with_limits(AssetLimits::default()),
            clock,
            playback_revision: 0,
            playback_source: None,
        }
    }

    // ---- assets and fonts -------------------------------------------------------------------

    /// Register a binary asset; returns the normalised project path.
    pub fn add_asset(&mut self, path: &str, bytes: Vec<u8>) -> Result<String, String> {
        self.assets.insert(path, bytes).map_err(|e| e.to_string())
    }

    pub fn remove_asset(&mut self, path: &str) -> bool {
        self.assets.remove(path)
    }

    pub fn clear_assets(&mut self) {
        self.assets.clear();
    }

    pub fn asset_paths(&self) -> Vec<String> {
        self.assets.paths().map(str::to_string).collect()
    }

    pub fn add_font(&mut self, bytes: &[u8]) -> Result<Vec<FontFace>, String> {
        let faces = add_user_font(&mut self.fonts, bytes).map_err(|e| e.to_string())?;
        self.catalog = FontCatalog::from_font_system(&self.fonts);
        Ok(faces)
    }

    pub fn fonts(&self) -> Vec<FontFace> {
        list_faces(&self.fonts)
    }

    // ---- pipeline ---------------------------------------------------------------------------

    fn now(&self) -> Option<f64> {
        self.clock.map(|f| f())
    }

    fn lap(&self, since: &mut Option<f64>) -> Option<f64> {
        let now = self.now()?;
        let elapsed = since.map(|start| now - start);
        *since = Some(now);
        elapsed
    }

    /// The request's files layered over the registered assets (request text wins).
    fn project(&self, request: &Request) -> Result<MemoryAssets, Vec<Diagnostic>> {
        let mut project = self.assets.clone();
        for (path, text) in &request.files {
            if let Err(err) = project.insert(path, text.clone().into_bytes()) {
                return Err(vec![Diagnostic::error(
                    "limit-exceeded",
                    format!("could not stage '{path}': {err}"),
                )]);
            }
        }
        Ok(project)
    }

    /// Request-level limits and path checks, without looking at the entry file.
    pub fn check_files(request: &Request) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let total: usize = request.files.values().map(String::len).sum();
        if total > MAX_SOURCE_BYTES {
            out.push(Diagnostic::error(
                "limit-exceeded",
                format!(
                    "source is {total} bytes; the playground accepts at most {MAX_SOURCE_BYTES}"
                ),
            ));
        }
        if request.files.len() > MAX_FILES {
            out.push(Diagnostic::error(
                "limit-exceeded",
                format!(
                    "project has {} files; the limit is {MAX_FILES}",
                    request.files.len()
                ),
            ));
        }
        for path in request.files.keys() {
            if normalize_asset_path(path).is_none() {
                out.push(Diagnostic::error(
                    "missing-asset",
                    format!("'{path}' is not a valid project-relative path"),
                ));
            }
        }
        out
    }

    /// Check request-level limits and return the normalised entry path.
    fn validate(request: &Request) -> Result<String, Vec<Diagnostic>> {
        let entry = if request.entry.is_empty() {
            DEFAULT_ENTRY
        } else {
            request.entry.as_str()
        };
        let mut out = Self::check_files(request);
        let normalised = normalize_asset_path(entry);
        let present = request.files.contains_key(entry)
            || normalised
                .as_ref()
                .is_some_and(|n| request.files.contains_key(n));
        match normalised {
            Some(n) if present && out.is_empty() => Ok(n),
            Some(_) if present => Err(out),
            _ => {
                out.push(Diagnostic::error(
                    "missing-asset",
                    format!("entry file '{entry}' is not in the project"),
                ));
                Err(out)
            }
        }
    }

    /// Constructs the browser build cannot honour and the parser would otherwise ignore silently.
    ///
    /// Empty when the parser was built with the script engine (a native workspace build, where
    /// Cargo feature unification can enable it); the real browser build never has it.
    fn unsupported(source: &str, entry: &str) -> Vec<Diagnostic> {
        if presentlib_parse::SCRIPT_ENGINE {
            return Vec::new();
        }
        let Ok(scan) = scan_markup(source) else {
            // Malformed markup is reported by the real parser with its own position.
            return Vec::new();
        };
        let mut out = Vec::new();
        for element in &scan.elements {
            if element.tag == "review-kpi"
                || element.attrs.iter().any(|(name, _)| name == "p-extension")
            {
                out.push(
                    Diagnostic::error(
                        "unsupported-extension",
                        format!("<{}> requires a native extension host", element.tag),
                    )
                    .at(entry, element.line, element.col),
                );
            } else if element.tag == "script" || element.tag == "component" {
                out.push(
                    Diagnostic::error(
                        "unsupported-script",
                        format!(
                            "<{}> needs the script engine, which is not available in the browser build; use the native CLI for scripted decks (see docs/playground.md)",
                            element.tag
                        ),
                    )
                    .at(entry, element.line, element.col),
                );
            } else if let Some((name, _)) = element
                .attrs
                .iter()
                .find(|(name, _)| name.starts_with("p-"))
            {
                out.push(
                    Diagnostic::error(
                        "unsupported-script",
                        format!(
                            "'{name}' needs the script engine, which is not available in the browser build; write the markup out literally or use the native CLI"
                        ),
                    )
                    .at(entry, element.line, element.col),
                );
            }
        }
        for text in &scan.texts {
            if text.text.contains("{{") {
                out.push(
                    Diagnostic::warning(
                        "unsupported-script",
                        "'{{ }}' expressions are not evaluated in the browser build and are printed literally",
                    )
                    .at(entry, text.line, text.col),
                );
            }
        }
        out
    }

    fn build(
        &mut self,
        request: &Request,
        want_svg: bool,
    ) -> Result<(Built, Vec<String>), Vec<Diagnostic>> {
        untrusted_options().run(|| self.build_inner(request, want_svg))
    }

    fn build_inner(
        &mut self,
        request: &Request,
        want_svg: bool,
    ) -> Result<(Built, Vec<String>), Vec<Diagnostic>> {
        let entry = Self::validate(request)?;
        let source = entry_source(request, &entry);

        let mut diagnostics = Self::unsupported(&source, &entry);
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Err(diagnostics);
        }

        let project = self.project(request)?;
        let mut mark = self.now();
        let total_start = mark;

        let deck = parse_deck_with_assets(&source, &project, &entry)
            .map_err(|e| vec![diag::from_parse_error(&e, &entry)])?;
        let mut timings = Timings {
            parse_ms: self.lap(&mut mark),
            ..Timings::default()
        };

        diagnostics.extend(check_deck_limits(&deck));
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Err(diagnostics);
        }

        let styled = style_deck(&deck);
        timings.style_ms = self.lap(&mut mark);

        let resolver: &dyn FontResolver = &self.catalog;
        let laid = layout_deck_with(
            &styled,
            LayoutOptions {
                font_system: Some(&mut self.fonts),
                assets: Some(&project),
                font_resolver: Some(resolver),
                ..LayoutOptions::default()
            },
        );
        timings.layout_ms = self.lap(&mut mark);
        diagnostics.extend(laid.diagnostics.iter().map(|d| diag::from_core(d, &entry)));

        let svgs = if want_svg && !diagnostics.iter().any(|d| d.severity == Severity::Error) {
            match self.render_svgs(&laid, request.show_boxes, project.clone()) {
                Ok(svgs) => svgs,
                Err(message) => {
                    diagnostics.push(Diagnostic::error("limit-exceeded", message).in_file(&entry));
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        timings.svg_ms = self.lap(&mut mark);
        timings.total_ms = self.now().zip(total_start).map(|(end, start)| end - start);

        Ok((
            Built {
                deck: laid,
                project,
                diagnostics,
                timings,
            },
            svgs,
        ))
    }

    fn render_svgs(
        &mut self,
        laid: &LayoutDeck,
        show_boxes: bool,
        project: MemoryAssets,
    ) -> Result<Vec<String>, &'static str> {
        render_deck_svgs_with_fonts_bounded(
            laid,
            &mut self.fonts,
            SvgOptions {
                show_boxes,
                font_resolver: Some(Arc::new(self.catalog.clone())),
                assets: Some(SharedAssets::new(project)),
                ..SvgOptions::default()
            },
            DEFAULT_PREVIEW_BYTE_LIMIT,
        )
    }

    /// Compile to SVG. Every foreseeable failure is a diagnostic, never an error value.
    pub fn compile(&mut self, request: &Request) -> Response {
        self.playback_source = None;
        self.playback_revision = self.playback_revision.wrapping_add(1);
        match self.build(request, true) {
            Err(mut diagnostics) => {
                diag::sort(&mut diagnostics);
                Response {
                    ok: false,
                    diagnostics,
                    ..Response::default()
                }
            }
            Ok((built, svgs)) => {
                let mut diagnostics = built.diagnostics;
                diag::sort(&mut diagnostics);
                let ok = !diagnostics.iter().any(|d| d.severity == Severity::Error);
                let response = Response {
                    ok,
                    svgs: if ok { svgs } else { Vec::new() },
                    slide_count: built.deck.slides.len(),
                    playback: built
                        .deck
                        .slides
                        .iter()
                        .map(PlaybackSettings::for_slide)
                        .collect(),
                    slide_links: slide_links(&built.deck.slides).collect(),
                    revision: self.playback_revision,
                    width: built.deck.width_pt,
                    height: built.deck.height_pt,
                    title: built.deck.title.clone(),
                    timings: built.timings,
                    fonts: self.font_use(&built.deck),
                    diagnostics,
                };
                if ok
                    && response.playback.iter().any(|slide| {
                        slide.effect.is_some() || slide.has_animations || slide.has_audio
                    })
                {
                    self.playback_source = Some((built.deck, built.project));
                }
                response
            }
        }
    }

    pub fn prepare_playback(
        &mut self,
        revision: u32,
        index: usize,
        mode: LayerMode,
    ) -> Result<PlaybackArtwork, String> {
        if revision != self.playback_revision {
            return Err("The preview has changed".into());
        }
        let (deck, project) = self
            .playback_source
            .as_ref()
            .ok_or("No presentation artwork is available")?;
        untrusted_options().run(|| {
            prepare_playback_slide(
                deck,
                index,
                mode,
                &mut self.fonts,
                &SvgOptions {
                    font_resolver: Some(Arc::new(self.catalog.clone())),
                    assets: Some(SharedAssets::new(project.clone())),
                    ..SvgOptions::default()
                },
            )
        })
    }

    /// Compile to a native editable `.pptx`.
    ///
    /// # Errors
    ///
    /// The diagnostics that stopped the build.
    pub fn compile_pptx(&mut self, request: &Request) -> Result<Vec<u8>, Vec<Diagnostic>> {
        untrusted_options().run(|| self.compile_pptx_inner(request))
    }

    fn compile_pptx_inner(&mut self, request: &Request) -> Result<Vec<u8>, Vec<Diagnostic>> {
        let (built, _) = self.build_inner(request, false)?;
        let mut diagnostics = built.diagnostics;
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            diag::sort(&mut diagnostics);
            return Err(diagnostics);
        }
        let project = self.project(request)?;
        let zoom_svg = SvgOptions {
            font_resolver: Some(Arc::new(self.catalog.clone())),
            assets: Some(SharedAssets::new(project.clone())),
            ..SvgOptions::default()
        };
        render_pptx_bytes_with(
            &built.deck,
            PptxOptions {
                assets: Some(&project as &dyn AssetProvider),
                font_system: Some(&mut self.fonts),
                zoom_svg,
                ..PptxOptions::default()
            },
        )
        .map_err(|e| {
            vec![Diagnostic::error(
                "unsupported-feature",
                format!("could not write .pptx: {e}"),
            )]
        })
    }

    /// The layout engine's own diagnostics as JSON (`level`, `slide`, `node_id`, `span`,
    /// `message`), for the original `lint_html` export.
    ///
    /// # Errors
    ///
    /// The diagnostics that stopped the build.
    pub fn lint_core(&mut self, request: &Request) -> Result<String, Vec<Diagnostic>> {
        let (built, _) = self.build(request, false)?;
        let diagnostics: Vec<_> = built
            .deck
            .diagnostics
            .iter()
            .map(|diagnostic| presentlib_ir::Diagnostic {
                level: diag::core_level(diagnostic),
                ..diagnostic.clone()
            })
            .collect();
        serde_json::to_string(&diagnostics).map_err(|e| {
            vec![Diagnostic::error(
                "internal-panic",
                format!("could not serialise diagnostics: {e}"),
            )]
        })
    }

    /// Slide geometry with source positions, for editor integrations.
    ///
    /// # Errors
    ///
    /// The diagnostics that stopped the build.
    pub fn inspect(&mut self, request: &Request) -> Result<Inspection, Vec<Diagnostic>> {
        let (built, _) = self.build(request, false)?;
        let slides = built
            .deck
            .slides
            .iter()
            .enumerate()
            .map(|(i, slide)| {
                let mut nodes = Vec::new();
                collect(&slide.root, &mut nodes);
                InspectSlide {
                    index: i + 1,
                    width: slide.width_pt,
                    height: slide.height_pt,
                    nodes,
                }
            })
            .collect();
        Ok(Inspection { slides })
    }

    fn font_use(&self, deck: &LayoutDeck) -> FontUse {
        let mut requested = BTreeSet::new();
        for slide in &deck.slides {
            gather_families(&slide.root, &mut requested);
        }
        let mut used = BTreeSet::new();
        let mut substituted = Vec::new();
        for family in requested {
            let resolution = self.catalog.resolve(&family);
            used.insert(resolution.actual.clone());
            if resolution.substituted {
                substituted.push(Substitution {
                    requested: resolution.requested,
                    actual: resolution.actual,
                });
            }
        }
        FontUse {
            used: used.into_iter().collect(),
            substituted,
        }
    }
}

/// The entry file's text: the normalised entry, then the requested entry, then the default.
fn entry_source(request: &Request, entry: &str) -> String {
    request
        .files
        .get(entry)
        .or_else(|| request.files.get(&request.entry))
        .or_else(|| request.files.get(DEFAULT_ENTRY))
        .cloned()
        .unwrap_or_default()
}

/// Slide size, slide count and node count limits of a parsed deck.
fn check_deck_limits(deck: &Deck) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = check_size(deck.size).into_iter().collect();
    if deck.slides.len() > MAX_SLIDES {
        out.push(Diagnostic::error(
            "limit-exceeded",
            format!(
                "deck has {} slides; the playground accepts at most {MAX_SLIDES}",
                deck.slides.len()
            ),
        ));
    }
    let nodes = deck_node_count(deck);
    if nodes > MAX_NODES {
        out.push(Diagnostic::error(
            "limit-exceeded",
            format!("deck has {nodes} elements; the playground accepts at most {MAX_NODES}"),
        ));
    }
    out
}

/// Nodes in all layouts plus each slide and the layout it uses.
fn deck_node_count(deck: &Deck) -> usize {
    let layout_nodes: usize = deck
        .layouts
        .iter()
        .fold(0usize, |acc, l| acc.saturating_add(count_nodes(&l.root)));
    let slide_nodes: usize = deck.slides.iter().fold(0usize, |acc, s| {
        let layout_extra = s
            .layout
            .as_deref()
            .and_then(|name| {
                deck.layouts
                    .iter()
                    .find(|l| l.name.eq_ignore_ascii_case(name))
            })
            .map_or(0, |l| count_nodes(&l.root));
        acc.saturating_add(count_nodes(&s.root))
            .saturating_add(layout_extra)
    });
    layout_nodes.saturating_add(slide_nodes)
}

fn check_size(size: SlideSize) -> Option<Diagnostic> {
    let ok = |v: f32| v.is_finite() && (MIN_SLIDE_PT..=MAX_SLIDE_PT).contains(&v);
    if ok(size.width_pt) && ok(size.height_pt) {
        return None;
    }
    Some(Diagnostic::error(
        "invalid-dimension",
        format!(
            "slide size {}x{}pt is outside the supported range {MIN_SLIDE_PT}-{MAX_SLIDE_PT}pt",
            size.width_pt, size.height_pt
        ),
    ))
}

fn count_nodes(node: &Node) -> usize {
    1 + node.children().iter().map(count_nodes).sum::<usize>()
}

fn has_text(node: &Node) -> bool {
    matches!(
        node.kind,
        NodeKind::Text { .. } | NodeKind::Bullets { .. } | NodeKind::CodeBlock { .. }
    )
}

fn gather_families(node: &LayoutNode, out: &mut BTreeSet<String>) {
    let family = node.style.font_family.trim();
    if !family.is_empty() && has_text(&node.node) {
        let first = family.split(',').next().unwrap_or(family);
        out.insert(first.trim().trim_matches(['"', '\'']).to_string());
    }
    for child in &node.children {
        gather_families(child, out);
    }
}

fn collect(node: &LayoutNode, out: &mut Vec<InspectNode>) {
    out.push(InspectNode {
        id: node.node.id.clone(),
        tag: node.node.tag.clone(),
        line: node.node.span.map(|s| s.line),
        column: node.node.span.map(|s| s.col),
        x: node.rect.x,
        y: node.rect.y,
        width: node.rect.width,
        height: node.rect.height,
        kind: kind_name(&node.node),
    });
    for child in &node.children {
        collect(child, out);
    }
}

fn kind_name(node: &Node) -> &'static str {
    match &node.kind {
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Box { .. } => "container",
        NodeKind::Grid { .. } => "grid",
        NodeKind::Image { .. } => "image",
        NodeKind::Chart(_) => "chart",
        NodeKind::Table { .. } => "table",
        _ if has_text(node) => "text",
        _ => "other",
    }
}

fn untrusted_options() -> CompileOptions {
    CompileOptions {
        security: SecurityPolicy::untrusted(),
        limits: ResourceLimits::untrusted(),
        ..CompileOptions::default()
    }
}
