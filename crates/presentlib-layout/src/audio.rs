//! Validate presentation audio paths once per deck and locate authoring errors.

use std::collections::HashMap;

use presentlib_ir::audio::AudioUse;
use presentlib_ir::{AssetSource, Diagnostic, DiagnosticLevel, Node};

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
        slide: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(path) = source.as_ref() else { return };
        let result = self
            .sources
            .entry((use_as, path.clone()))
            .or_insert_with(|| use_as.read(self.assets, path).map(|_| ()));
        if let Err(message) = result {
            warn(node, slide, diagnostics, message.clone());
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
        if root.node.attrs.contains_key("pptx")
            && (audio.transition.is_some() || audio.background.is_some())
        {
            warn(
                &root.node,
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
            slide,
            diagnostics,
        );
        if audio.background.is_some() && audio.range.count(remaining).is_none() {
            warn(
                &root.node,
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
            slide,
            diagnostics,
        );
    }
}

fn warn(node: &Node, slide: usize, diagnostics: &mut Vec<Diagnostic>, message: String) {
    diagnostics.push(Diagnostic {
        level: DiagnosticLevel::Warning,
        slide: Some(slide),
        node_id: node.id.clone(),
        span: node.span,
        message,
    });
}
