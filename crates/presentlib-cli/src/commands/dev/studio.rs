//! Studio preview state: compiling the deck into the payload sent to the browser.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use cosmic_text::FontSystem;
use presentlib_ir::{CustomShow, Diagnostic, SlideSection};
use presentlib_layout::slide_links::{SlideLink, slide_links};
use presentlib_layout::{LayoutDeck, LayoutOptions};
use presentlib_svg::playback::{
    LayerMode, PlaybackArtwork, PlaybackSettings, prepare_playback_slide,
};
use presentlib_svg::{DEFAULT_PREVIEW_BYTE_LIMIT, SvgOptions, render_deck_svgs_with_fonts_bounded};
use serde::Serialize;

use super::AppState;
use crate::commands::dev_inspect::{self, InspectObject};
use crate::pipeline::{DeckSource, compile_layout_with, has_errors};

#[derive(Debug, Clone, Serialize)]
pub struct SlidePayload {
    pub index: usize,
    pub hidden: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub svg: String,
    pub svg_boxes: String,
    pub playback: PlaybackSettings,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    links: Vec<SlideLink>,
    objects: Vec<InspectObject>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioState {
    pub title: Option<String>,
    pub revision: u64,
    pub width_pt: f32,
    pub height_pt: f32,
    pub build_ms: f64,
    pub error: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub slides: Vec<SlidePayload>,
    pub sections: Vec<SlideSection>,
    #[serde(default)]
    pub custom_shows: Vec<CustomShow>,
}

impl StudioState {
    /// Slide count, build time and warning count, as printed after each compile.
    pub(super) fn summary(&self) -> String {
        format!(
            "{} slides in {:.1}ms, {} warnings",
            self.slides.len(),
            self.build_ms,
            self.diagnostics.len()
        )
    }
}

pub(super) struct StudioRevision {
    pub(super) preview: StudioState,
    pub(super) layout: Option<Arc<LayoutDeck>>,
}

impl Default for StudioRevision {
    fn default() -> Self {
        Self {
            preview: StudioState {
                title: None,
                revision: 0,
                width_pt: 960.0,
                height_pt: 540.0,
                build_ms: 0.0,
                error: None,
                diagnostics: Vec::new(),
                slides: Vec::new(),
                sections: Vec::new(),
                custom_shows: Vec::new(),
            },
            layout: None,
        }
    }
}

pub(super) async fn compile_once(state: &Arc<AppState>) -> StudioState {
    let t0 = Instant::now();
    let build_state = Arc::clone(state);
    let result = tokio::task::spawn_blocking(move || {
        build_state.compile.run(|| build_revision(&build_state))
    })
    .await
    .map_err(|err| err.to_string())
    .and_then(|result| result);
    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let mut latest = state.latest.write().await;
    match result {
        Ok(mut revision) => {
            revision.preview.revision = latest.preview.revision.wrapping_add(1);
            *latest = revision;
        }
        Err(err) => {
            latest.layout = None;
            latest.preview.revision = latest.preview.revision.wrapping_add(1);
            latest.preview.error = Some(err);
        }
    }
    latest.preview.build_ms = build_ms;
    latest.preview.clone()
}

fn build_revision(state: &AppState) -> Result<StudioRevision, String> {
    let mut fonts = state
        .font_system
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let base_dir = state.input.parent();
    let laid = compile_layout_with(
        DeckSource {
            input: &state.input,
            extra_css: &state.extra_css,
            template: state.template.as_deref(),
        },
        LayoutOptions {
            base_dir,
            font_system: Some(&mut fonts),
            ..Default::default()
        },
        Some(&state.diagram_host),
    )
    .map_err(|err| err.to_string())?;
    if has_errors(&laid.diagnostics) {
        return Err(error_messages(&laid.diagnostics));
    }
    let slides = slide_payloads(&laid, &mut fonts, base_dir)?;
    Ok(StudioRevision {
        preview: StudioState {
            title: laid.title.clone(),
            revision: 0,
            width_pt: laid.width_pt,
            height_pt: laid.height_pt,
            build_ms: 0.0,
            error: None,
            diagnostics: laid.diagnostics.clone(),
            sections: laid.sections.clone(),
            custom_shows: laid.custom_shows.clone(),
            slides,
        },
        layout: Some(Arc::new(laid)),
    })
}

/// One error per line, prefixed with its slide number when it has one.
fn error_messages(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .filter(|d| d.level == presentlib_ir::DiagnosticLevel::Error)
        .map(|d| {
            d.slide.map_or_else(
                || d.message.clone(),
                |n| format!("slide {n}: {}", d.message),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn slide_payloads(
    laid: &LayoutDeck,
    fonts: &mut FontSystem,
    base_dir: Option<&Path>,
) -> Result<Vec<SlidePayload>, &'static str> {
    let svgs = render_svgs(laid, fonts, base_dir, false, DEFAULT_PREVIEW_BYTE_LIMIT)?;
    let remaining_bytes = DEFAULT_PREVIEW_BYTE_LIMIT - svgs.iter().map(String::len).sum::<usize>();
    let svgs_boxes = render_svgs(laid, fonts, base_dir, true, remaining_bytes)?;
    Ok(laid
        .slides
        .iter()
        .zip(svgs.into_iter().zip(svgs_boxes))
        .zip(slide_links(&laid.slides))
        .map(|((s, (svg, svg_boxes)), links)| SlidePayload {
            index: s.index,
            hidden: s.hidden,
            name: s.name.clone(),
            notes: s.notes.clone(),
            svg,
            svg_boxes,
            playback: PlaybackSettings::for_slide(s),
            links,
            objects: dev_inspect::objects(&s.root, base_dir),
        })
        .collect())
}

fn render_svgs(
    laid: &LayoutDeck,
    fonts: &mut FontSystem,
    base_dir: Option<&Path>,
    show_boxes: bool,
    byte_limit: usize,
) -> Result<Vec<String>, &'static str> {
    render_deck_svgs_with_fonts_bounded(
        laid,
        fonts,
        SvgOptions {
            show_boxes,
            base_dir: base_dir.map(PathBuf::from),
            ..Default::default()
        },
        byte_limit,
    )
}

pub(super) async fn artwork(
    state: Arc<AppState>,
    revision: u64,
    index: usize,
    mode: LayerMode,
) -> Result<PlaybackArtwork, String> {
    let layout = {
        let latest = state.latest.read().await;
        if latest.preview.revision != revision {
            return Err("The preview has changed".into());
        }
        latest.layout.clone().ok_or("The preview is rebuilding")?
    };
    tokio::task::spawn_blocking(move || {
        state.compile.run(|| {
            let mut fonts = state
                .font_system
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            prepare_playback_slide(
                &layout,
                index,
                mode,
                &mut fonts,
                &SvgOptions {
                    base_dir: state.input.parent().map(PathBuf::from),
                    ..SvgOptions::default()
                },
            )
        })
    })
    .await
    .map_err(|error| error.to_string())?
}
