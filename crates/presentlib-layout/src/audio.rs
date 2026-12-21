//! Validate presentation audio paths once per deck and locate authoring errors.

use std::collections::HashMap;

use presentlib_ir::audio::AudioUse;
use presentlib_ir::{AssetSource, Diagnostic, DiagnosticLevel, Node};
use presentlib_style::AudioSource;

use crate::LayoutNode;

pub(crate) struct Validation<'a> {
    assets: AssetSource<'a>,
    sources: HashMap<(AudioUse, String), Result<(), String>>,
}

impl<'a> Validation<'a> {
    pub fn new(assets: AssetSource<'a>) -> Self {
        Self {
            assets,
            sources: HashMap::new(),
        }
    }

    pub fn check(
        &mut self,
        source: &mut Option<String>,
        use_as: AudioUse,
        node: &Node,
        location: Option<&AudioSource>,
        slide: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(path) = source.as_ref() else { return };
        let result = self
            .sources
            .entry((use_as, path.clone()))
            .or_insert_with(|| use_as.read(self.assets, path).map(|_| ()));
        if let Err(message) = result {
            warn(node, location, slide, diagnostics, message.clone());
            *source = None;
        }
    }

    pub fn slide(
        &mut self,
        root: &mut LayoutNode,
        slide: usize,
        remaining: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let audio = &mut root.style.slide_audio;
        let sources = root.style.audio_sources.as_deref();
        if root.node.attrs.contains_key("pptx")
            && (audio.transition.is_some() || audio.background.is_some())
        {
            warn(
                &root.node,
                sources.and_then(|sources| {
                    sources.background.as_ref().or(sources.transition.as_ref())
                }),
                slide,
                diagnostics,
                "Slide audio declarations require an HTML-authored slide".into(),
            );
            *audio = Default::default();
            return;
        }
        self.check(
            &mut audio.transition,
            AudioUse::Cue,
            &root.node,
            sources.and_then(|sources| sources.transition.as_ref()),
            slide,
            diagnostics,
        );
        if audio.background.is_some() && audio.range.count(remaining).is_none() {
            warn(
                &root.node,
                sources.and_then(|sources| sources.range.as_ref()),
                slide,
                diagnostics,
                format!("background-audio-slides exceeds the {remaining} slides remaining"),
            );
            audio.background = None;
        }
        self.check(
            &mut audio.background,
            AudioUse::Music,
            &root.node,
            sources.and_then(|sources| sources.background.as_ref()),
            slide,
            diagnostics,
        );
    }
}

fn warn(
    node: &Node,
    source: Option<&AudioSource>,
    slide: usize,
    diagnostics: &mut Vec<Diagnostic>,
    message: String,
) {
    let message = match source.and_then(|location| location.origin.as_deref()) {
        Some(file) => format!("{file}: {message}"),
        None => message,
    };
    diagnostics.push(Diagnostic {
        level: DiagnosticLevel::Warning,
        slide: Some(slide),
        node_id: node.id.clone(),
        span: source.map(|location| location.span).or(node.span),
        message,
    });
}
