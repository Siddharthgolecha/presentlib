//! The compiler session behind the playground, free of any `wasm_bindgen` types so every path is
//! unit-testable natively. The WASM compiler is a thin shell over [`Session`].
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
    AssetLimits, AssetProvider, Deck, ExpandedNode, FontResolver, MemoryAssets, Node, NodeKind,
    RawNode, SlideSize, normalize_asset_path, unpack_expanded_markup,
};
use presentlib_layout::slide_links::{SlideLink, slide_links};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutOptions, resolve_deck_layout_observed};
use presentlib_parse::{parse_deck_with_assets, parse_expanded_project_markup};
use presentlib_pptx::{PptxOptions, render_pptx_bytes_with};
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
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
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
    pub model_previews: Vec<ModelPreview>,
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

/// Local model geometry and authored rotation for the browser-only 3D preview layer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPreview {
    /// Zero-based slide index, matching `svgs`.
    pub slide_index: usize,
    pub src: String,
    pub poster: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: presentlib_ir::model3d::ModelRotation,
    /// Native PowerPoint camera transforms are not yet mapped to the browser renderer.
    pub native_view: bool,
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

/// A laid out request, ready for rendering or inspection.
struct LaidOut {
    entry: String,
    deck: LayoutDeck,
    project: MemoryAssets,
    diagnostics: Vec<Diagnostic>,
    timings: Timings,
    started_at: Option<f64>,
    layout_finished_at: Option<f64>,
}

pub struct Session {
    #[cfg(test)]
    pub(crate) layouts_built: usize,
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
            #[cfg(test)]
            layouts_built: 0,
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

    pub fn replace_assets(&mut self, assets: MemoryAssets) {
        self.assets = assets;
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

    /// Static projects have the same restrictions even when another crate enables scripting.
    #[allow(clippy::too_many_lines)]
    fn unsupported(project: &MemoryAssets, source: &str, entry: &str) -> Vec<Diagnostic> {
        let Ok(scan) = scan_project_markup(project, source, entry) else {
            // Malformed markup is reported by the real parser with its own position.
            return Vec::new();
        };
        let mut out = Vec::new();
        let component_names: BTreeSet<_> = scan
            .elements
            .iter()
            .filter_map(|element| {
                if !matches!(element.tag.as_str(), "component" | "template") {
                    return None;
                }
                element
                    .attrs
                    .iter()
                    .find(|(name, _)| name == "name" || (element.tag == "template" && name == "id"))
                    .map(|(_, value)| value.to_ascii_lowercase())
            })
            .collect();
        for element in &scan.elements {
            if element.tag == "review-kpi"
                || element.attrs.iter().any(|(name, _)| name == "p-extension")
            {
                out.push(
                    Diagnostic::error(
                        "unsupported-extension",
                        format!("<{}> requires a native extension host", element.tag),
                    )
                    .at(
                        element.file.as_deref().unwrap_or(entry),
                        element.line,
                        element.col,
                    ),
                );
            } else if matches!(element.tag.as_str(), "component" | "template") {
                if let Some((name, _)) = element.attrs.iter().find(|(name, value)| {
                    name.starts_with("bind:") || name.starts_with("p-") || value.contains("{{")
                }) {
                    out.push(
                        Diagnostic::error(
                            "unsupported-script",
                            format!("dynamic component definition attribute '{name}' requires script expansion"),
                        )
                        .at(element.file.as_deref().unwrap_or(entry), element.line, element.col),
                    );
                }
            } else if component_names.contains(&element.tag) {
                if let Some((name, _)) = element.attrs.iter().find(|(name, value)| {
                    name.starts_with("bind:") || name.starts_with("p-") || value.contains("{{")
                }) {
                    out.push(
                        Diagnostic::error(
                            "unsupported-script",
                            format!("dynamic component prop or slot attribute '{name}' requires script expansion"),
                        )
                        .at(element.file.as_deref().unwrap_or(entry), element.line, element.col),
                    );
                }
            } else if element.tag == "script" {
                if element.attrs.iter().any(|(name, value)| {
                    name == "type" && presentlib_ir::dom::is_json_script_type(value)
                }) {
                    continue;
                }
                out.push(
                    Diagnostic::error(
                        "unsupported-script",
                        format!(
                            "<{}> requires script expansion, which this static compiler does not perform. Use the Playground's script worker or set scriptMode to \"isolated\" in the browser SDK.",
                            element.tag
                        ),
                    )
                    .at(element.file.as_deref().unwrap_or(entry), element.line, element.col),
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
                            "'{name}' requires script expansion, which this static compiler does not perform. Use the Playground's script worker or set scriptMode to \"isolated\" in the browser SDK."
                        ),
                    )
                    .at(element.file.as_deref().unwrap_or(entry), element.line, element.col),
                );
            } else if let Some((name, _)) = element
                .attrs
                .iter()
                .find(|(name, _)| name.starts_with("bind:"))
            {
                out.push(
                    Diagnostic::error(
                        "unsupported-script",
                        format!("dynamic attribute '{name}' requires script expansion"),
                    )
                    .at(
                        element.file.as_deref().unwrap_or(entry),
                        element.line,
                        element.col,
                    ),
                );
            } else if let Some((name, _)) =
                element.attrs.iter().find(|(_, value)| value.contains("{{"))
            {
                out.push(
                    Diagnostic::error(
                        "unsupported-script",
                        format!("dynamic attribute '{name}' requires script expansion"),
                    )
                    .at(
                        element.file.as_deref().unwrap_or(entry),
                        element.line,
                        element.col,
                    ),
                );
            }
        }
        for text in scan.texts.iter().filter(|text| text.text.contains("{{")) {
            if text.text.contains("{{") {
                let uses: Vec<_> = scan
                    .elements
                    .iter()
                    .filter(|element| {
                        component_names.contains(&element.tag)
                            && text
                                .ancestors
                                .iter()
                                .any(|ancestor| ancestor == &element.tag)
                    })
                    .collect();
                let inside_component_use = !uses.is_empty();
                let diagnostic = if inside_component_use {
                    Diagnostic::error(
                        "unsupported-script",
                        "dynamic component slot content requires script expansion",
                    )
                } else {
                    Diagnostic::warning(
                        "unsupported-script",
                        "'{{ }}' expressions are printed literally in static mode. To evaluate them, use the Playground's script worker or set scriptMode to \"isolated\" in the browser SDK.",
                    )
                };
                out.push(diagnostic.at(text.file.as_deref().unwrap_or(entry), text.line, text.col));
            }
        }
        out
    }

    fn build_layout(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Result<LaidOut, Vec<Diagnostic>> {
        #[cfg(test)]
        {
            self.layouts_built += 1;
        }
        let entry = Self::validate(request)?;
        let source = entry_source(request, &entry);

        let limits = ResourceLimits::untrusted();
        let expanded = expanded_markup
            .map(|markup| unpack_expanded_markup(markup, limits.template_nodes, limits.html_depth))
            .transpose()
            .map_err(|message| {
                vec![Diagnostic::error("limit-exceeded", message).in_file(&entry)]
            })?;
        let project = self.project(request)?;
        let mut diagnostics = if let Some(roots) = &expanded {
            check_expanded_markup(roots, &entry)
        } else {
            Self::unsupported(&project, &source, &entry)
        };
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Err(diagnostics);
        }

        let mut mark = self.now();
        let started_at = mark;

        let deck = match expanded {
            Some(roots) => parse_expanded_project_markup(roots, &project, &entry),
            None => parse_deck_with_assets(&source, &project, &entry),
        }
        .map_err(|e| vec![diag::from_parse_error(&e, &entry)])?;
        let mut timings = Timings {
            parse_ms: self.lap(&mut mark),
            ..Timings::default()
        };

        diagnostics.extend(check_deck_limits(&deck));
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Err(diagnostics);
        }

        let resolver: &dyn FontResolver = &self.catalog;
        let clock = self.clock;
        let laid = resolve_deck_layout_observed(
            &deck,
            LayoutOptions {
                font_system: Some(&mut self.fonts),
                assets: Some(&project),
                font_resolver: Some(resolver),
                ..LayoutOptions::default()
            },
            None,
            |styling| {
                if let Some(now) = clock.map(|clock| clock()) {
                    let timing = if styling {
                        &mut timings.style_ms
                    } else {
                        &mut timings.layout_ms
                    };
                    if let Some(start) = mark.replace(now) {
                        *timing = Some(timing.unwrap_or_default() + now - start);
                    }
                }
            },
        );
        diagnostics.extend(laid.diagnostics.iter().map(|d| diag::from_core(d, &entry)));

        Ok(LaidOut {
            entry,
            deck: laid,
            project,
            diagnostics,
            timings,
            started_at,
            layout_finished_at: mark,
        })
    }

    fn build_preview(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Result<(LaidOut, Vec<String>), Vec<Diagnostic>> {
        let mut layout = self.build_layout(request, expanded_markup)?;
        let mut svgs = Vec::new();
        if !layout
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
        {
            let opts = SvgOptions {
                show_boxes: request.show_boxes,
                ..Self::svg_options(&self.catalog, layout.project.clone())
            };
            match render_deck_svgs_with_fonts_bounded(
                &layout.deck,
                &mut self.fonts,
                opts,
                DEFAULT_PREVIEW_BYTE_LIMIT,
            ) {
                Ok(rendered) => svgs = rendered,
                Err(message) => layout
                    .diagnostics
                    .push(Diagnostic::error("limit-exceeded", message).in_file(&layout.entry)),
            }
        }
        layout.timings.svg_ms = self.lap(&mut layout.layout_finished_at);
        layout.timings.total_ms = self
            .now()
            .zip(layout.started_at)
            .map(|(end, start)| end - start);
        Ok((layout, svgs))
    }

    fn svg_options(catalog: &FontCatalog, project: MemoryAssets) -> SvgOptions {
        SvgOptions {
            font_resolver: Some(Arc::new(catalog.clone())),
            assets: Some(SharedAssets::new(project)),
            ..SvgOptions::default()
        }
    }

    /// Compile to SVG. Every foreseeable failure is a diagnostic, never an error value.
    pub fn compile(&mut self, request: &Request) -> Response {
        self.compile_with_markup(request, None)
    }

    pub fn compile_with_markup(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Response {
        self.playback_source = None;
        self.playback_revision = self.playback_revision.wrapping_add(1);
        match untrusted_options().run(|| self.build_preview(request, expanded_markup)) {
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
                    model_previews: if ok {
                        built
                            .deck
                            .slides
                            .iter()
                            .enumerate()
                            .flat_map(|(slide_index, slide)| {
                                let mut models = Vec::new();
                                if let Some(layout) = slide.layout.as_ref().and_then(|name| {
                                    built
                                        .deck
                                        .layouts
                                        .iter()
                                        .find(|layout| &layout.name == name)
                                }) {
                                    collect_layout_model_previews(
                                        &layout.root,
                                        slide_index,
                                        &mut models,
                                    );
                                }
                                collect_model_previews(&slide.root, slide_index, &mut models);
                                models
                            })
                            .collect()
                    } else {
                        Vec::new()
                    },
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
            let opts = Self::svg_options(&self.catalog, project.clone());
            prepare_playback_slide(deck, index, mode, &mut self.fonts, &opts)
        })
    }

    /// Compile to a native editable `.pptx`.
    ///
    /// # Errors
    ///
    /// The diagnostics that stopped the build.
    pub fn compile_pptx(&mut self, request: &Request) -> Result<Vec<u8>, Vec<Diagnostic>> {
        self.compile_pptx_with_markup(request, None)
    }

    pub fn compile_pptx_with_markup(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Result<Vec<u8>, Vec<Diagnostic>> {
        untrusted_options().run(|| self.compile_pptx_inner(request, expanded_markup))
    }

    pub fn prepare(
        &mut self,
        request: &Request,
        strict: bool,
    ) -> Result<CompiledPresentation<'_>, Vec<Diagnostic>> {
        self.prepare_input(request, None, strict)
    }

    pub(crate) fn prepare_input(
        &mut self,
        request: &Request,
        markup: Option<Vec<ExpandedNode>>,
        strict: bool,
    ) -> Result<CompiledPresentation<'_>, Vec<Diagnostic>> {
        let layout = untrusted_options().run(|| self.build_layout(request, markup))?;
        if layout
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error || (strict && d.severity == Severity::Warning))
        {
            return Err(layout.diagnostics);
        }
        Ok(CompiledPresentation {
            session: self,
            layout,
            show_boxes: request.show_boxes,
        })
    }

    fn compile_pptx_inner(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Result<Vec<u8>, Vec<Diagnostic>> {
        let built = self.build_layout(request, expanded_markup)?;
        self.export_layout(&built)
    }

    fn export_layout(&mut self, built: &LaidOut) -> Result<Vec<u8>, Vec<Diagnostic>> {
        let mut diagnostics = built.diagnostics.clone();
        if diagnostics.iter().any(|d| d.severity == Severity::Error) {
            diag::sort(&mut diagnostics);
            return Err(diagnostics);
        }
        let project = built.project.clone();
        let zoom_svg = Self::svg_options(&self.catalog, project.clone());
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
        let built = untrusted_options().run(|| self.build_layout(request, None))?;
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
        self.inspect_with_markup(request, None)
    }

    pub fn inspect_with_markup(
        &mut self,
        request: &Request,
        expanded_markup: Option<Vec<ExpandedNode>>,
    ) -> Result<Inspection, Vec<Diagnostic>> {
        let built = untrusted_options().run(|| self.build_layout(request, expanded_markup))?;
        Ok(inspection(&built))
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

fn scan_project_markup(
    project: &MemoryAssets,
    source: &str,
    entry: &str,
) -> Result<presentlib_parse::MarkupScan, presentlib_parse::ParseError> {
    presentlib_parse::scan_project_markup(source, project, entry)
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

fn collect_model_previews(node: &LayoutNode, slide_index: usize, out: &mut Vec<ModelPreview>) {
    collect_model_previews_inner(node, slide_index, out, false);
}

fn collect_layout_model_previews(
    node: &LayoutNode,
    slide_index: usize,
    out: &mut Vec<ModelPreview>,
) {
    collect_model_previews_inner(node, slide_index, out, true);
}

fn collect_model_previews_inner(
    node: &LayoutNode,
    slide_index: usize,
    out: &mut Vec<ModelPreview>,
    omit_placeholders: bool,
) {
    if omit_placeholders && node.placeholder_match.is_some() {
        return;
    }
    if let NodeKind::Model3d {
        src,
        poster,
        rotation,
        view,
        ..
    } = &node.node.kind
    {
        out.push(ModelPreview {
            slide_index,
            src: src.clone(),
            poster: poster.clone(),
            x: node.rect.x,
            y: node.rect.y,
            width: node.rect.width,
            height: node.rect.height,
            rotation: *rotation,
            native_view: view.is_some(),
        });
    }
    for child in &node.children {
        collect_model_previews_inner(child, slide_index, out, omit_placeholders);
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

fn check_expanded_markup(roots: &[RawNode], entry: &str) -> Vec<Diagnostic> {
    let mut pending = vec![roots];
    while let Some(nodes) = pending.pop() {
        for node in nodes {
            if let RawNode::Element(element) = node {
                if element.tag == "review-kpi" || element.attrs.contains_key("p-extension") {
                    let file = element
                        .source_file
                        .as_deref()
                        .and_then(std::path::Path::to_str)
                        .unwrap_or(entry);
                    return vec![
                        Diagnostic::error(
                            "unsupported-extension",
                            format!("<{}> requires a native extension host", element.tag),
                        )
                        .at(file, element.span.line, element.span.col),
                    ];
                }
                if !element.children.is_empty() {
                    pending.push(&element.children);
                }
            }
        }
    }
    Vec::new()
}

fn untrusted_options() -> CompileOptions {
    CompileOptions {
        security: SecurityPolicy::untrusted(),
        limits: ResourceLimits::untrusted(),
        ..CompileOptions::default()
    }
}

/// Reuse one validated layout for multiple native exports.
pub struct CompiledPresentation<'a> {
    session: &'a mut Session,
    layout: LaidOut,
    show_boxes: bool,
}

impl CompiledPresentation<'_> {
    pub fn slide_count(&self) -> usize {
        self.layout.deck.slides.len()
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.layout.diagnostics
    }

    pub fn pptx_bytes(&mut self) -> Result<Vec<u8>, Vec<Diagnostic>> {
        untrusted_options().run(|| self.session.export_layout(&self.layout))
    }

    pub fn svgs(&mut self) -> Result<Vec<String>, Vec<Diagnostic>> {
        let options = SvgOptions {
            show_boxes: self.show_boxes,
            ..Session::svg_options(&self.session.catalog, self.layout.project.clone())
        };
        untrusted_options()
            .run(|| {
                render_deck_svgs_with_fonts_bounded(
                    &self.layout.deck,
                    &mut self.session.fonts,
                    options,
                    DEFAULT_PREVIEW_BYTE_LIMIT,
                )
            })
            .map_err(|e| vec![Diagnostic::error("svg-export", format!("{e:?}"))])
    }
}

fn inspection(built: &LaidOut) -> Inspection {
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
    Inspection { slides }
}

impl CompiledPresentation<'_> {
    pub fn inspection(&self) -> Inspection {
        inspection(&self.layout)
    }
}
