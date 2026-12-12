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
use presentlib_layout::LayoutNode;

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

#[derive(Debug, Clone, Copy)]
pub struct Connection {
    pub id: u32,
    pub site: u8,
}

/// Mutable state threaded through the emission of one slide (or slide layout).
pub struct SlideEmitter<'a> {
    pub sctx: SlideCtx,
    pub theme: &'a Theme,
    pub base_dir: Option<&'a Path>,
    pub parts: &'a mut PackageParts,
    pub slide_targets: &'a HashMap<String, usize>,
    shape_ids: HashMap<*const LayoutNode, u32>,
    connector_sites: HashMap<*const LayoutNode, [Option<Connection>; 2]>,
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
            connector_sites: HashMap::new(),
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

    /// Reserve a native ID for a specific node in the borrowed layout tree.
    pub fn reserve_shape(&mut self, node: &LayoutNode) -> u32 {
        if let Some(id) = self.reserved_shape_id(node) {
            return id;
        }
        let id = self.alloc_id();
        self.shape_ids.insert(node, id);
        id
    }

    pub fn reserved_shape_id(&self, node: &LayoutNode) -> Option<u32> {
        self.shape_ids.get(&(node as *const LayoutNode)).copied()
    }

    pub fn set_connections(&mut self, node: &LayoutNode, sites: [Option<Connection>; 2]) {
        self.connector_sites.insert(node, sites);
    }

    pub fn connections(&self, node: &LayoutNode) -> [Option<Connection>; 2] {
        self.connector_sites
            .get(&(node as *const LayoutNode))
            .copied()
            .unwrap_or_default()
    }
}
