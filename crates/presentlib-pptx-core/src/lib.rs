//! Building blocks shared by the `presentlib-pptx` emitter crates.
//!
//! * [`drawingml`] — small DrawingML fragment builders (fills, lines, transforms, frames).
//! * [`parts`] — package parts and slide relationships accumulated during emission.
//! * [`SlideEmitter`] — the mutable per-slide state every shape emitter writes into.

pub mod drawingml;
pub mod parts;

use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::{Animation, Theme};

use crate::parts::{PackageParts, SlideCtx, SlideRel};

/// Shape ids start at 2 because id 1 is the slide's root group.
const FIRST_SHAPE_ID: u32 = 2;

#[derive(Debug, Clone, Copy)]
pub struct MediaTiming {
    pub spid: u32,
    pub is_video: bool,
    pub autoplay: bool,
    pub loop_playback: bool,
    pub muted: bool,
}

/// Mutable state threaded through the emission of one slide (or slide layout).
pub struct SlideEmitter<'a> {
    pub sctx: SlideCtx,
    pub theme: &'a Theme,
    pub base_dir: Option<&'a Path>,
    pub parts: &'a mut PackageParts,
    pub slide_targets: &'a HashMap<String, usize>,
    /// Stable slide-local DrawingML IDs for authored node IDs, reserved before emission.
    pub shape_ids: HashMap<String, u32>,
    pub rels: Vec<SlideRel>,
    pub next_id: u32,
    pub animated: Vec<(u32, Animation)>,
    pub media_timing: Vec<MediaTiming>,
    pub out: String,
}

impl<'a> SlideEmitter<'a> {
    pub fn new(
        sctx: SlideCtx,
        theme: &'a Theme,
        base_dir: Option<&'a Path>,
        parts: &'a mut PackageParts,
        slide_targets: &'a HashMap<String, usize>,
        first_rel: SlideRel,
    ) -> Self {
        Self {
            sctx,
            theme,
            base_dir,
            parts,
            slide_targets,
            shape_ids: HashMap::new(),
            rels: vec![first_rel],
            next_id: FIRST_SHAPE_ID,
            animated: Vec::new(),
            media_timing: Vec::new(),
            out: String::new(),
        }
    }

    /// Reserve the next free shape id.
    pub fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn node_id(&self, id: Option<&str>) -> Option<u32> {
        id.and_then(|id| self.shape_ids.get(id).copied())
    }
}
