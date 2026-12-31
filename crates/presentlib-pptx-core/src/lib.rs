//! Building blocks shared by the `presentlib-pptx` emitter crates.
//!
//! * [`drawingml`] — small DrawingML fragment builders (fills, lines, transforms, frames).
//! * [`parts`] — package parts and slide relationships accumulated during emission.
//! * [`SlideEmitter`] — the mutable per-slide state every shape emitter writes into.

pub mod drawingml;
pub mod parts;

use presentlib_ir::{
    Animation, AssetSource, Theme,
    links::{format_custom_show_action, resolve_custom_show_target},
};
use presentlib_layout::LayoutNode;
use presentlib_xml::El;
use std::collections::HashMap;

use crate::parts::{
    PackageParts, SlideCtx, SlideRel, add_rel, office_rel_type, resolve_slide_target,
};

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

/// Read-only inputs shared by every shape of one slide (or slide layout).
pub struct EmitterInputs<'a> {
    pub sctx: SlideCtx,
    pub theme: &'a Theme,
    pub assets: AssetSource<'a>,
    pub slide_targets: &'a HashMap<String, usize>,
    pub custom_show_targets: &'a HashMap<String, usize>,
}

/// Mutable state threaded through the emission of one slide (or slide layout).
pub struct AnimatedShape {
    pub id: u32,
    pub animation: Animation,
    pub click_group: Option<String>,
    pub paragraphs: Option<usize>,
}

pub struct SlideEmitter<'a> {
    pub sctx: SlideCtx,
    pub theme: &'a Theme,
    pub assets: AssetSource<'a>,
    pub parts: &'a mut PackageParts,
    pub slide_targets: &'a HashMap<String, usize>,
    pub custom_show_targets: &'a HashMap<String, usize>,
    shape_ids: HashMap<*const LayoutNode, u32>,
    /// IDs emitted for animation and interactive click targets.
    pub object_ids: HashMap<*const LayoutNode, u32>,
    /// Extra shapes that belong to an animation target and play its effects with it, such as a
    /// table's cell overlays (sparklines, data bars, cell shapes) and its caption.
    pub companion_ids: HashMap<u32, Vec<u32>>,
    connector_sites: HashMap<*const LayoutNode, [Option<Connection>; 2]>,
    pub rels: Vec<SlideRel>,
    pub next_id: u32,
    pub animated: Vec<AnimatedShape>,
    pub media_timing: Vec<MediaTiming>,
    /// Active block-level `<a href title>` propagated to descendant shapes and pictures.
    pub active_link: Option<(String, Option<String>)>,
    pub out: String,
}

impl<'a> SlideEmitter<'a> {
    pub fn new(
        inputs: EmitterInputs<'a>,
        parts: &'a mut PackageParts,
        first_rel: SlideRel,
    ) -> Self {
        Self {
            sctx: inputs.sctx,
            theme: inputs.theme,
            assets: inputs.assets,
            parts,
            slide_targets: inputs.slide_targets,
            custom_show_targets: inputs.custom_show_targets,
            shape_ids: HashMap::new(),
            object_ids: HashMap::new(),
            companion_ids: HashMap::new(),
            connector_sites: HashMap::new(),
            rels: vec![first_rel],
            next_id: FIRST_SHAPE_ID,
            animated: Vec::new(),
            media_timing: Vec::new(),
            active_link: None,
            out: String::new(),
        }
    }

    /// Register an external URL or internal `#slide-*` jump relationship on this slide.
    pub fn register_hyperlink(&mut self, href: &str) -> Option<(String, Option<String>)> {
        if !presentlib_ir::security::safe_hyperlink(href) {
            return None;
        }
        if let Some((show_id, show_and_return)) =
            resolve_custom_show_target(href, self.custom_show_targets)
        {
            return Some((
                String::new(),
                Some(format_custom_show_action(show_id, show_and_return)),
            ));
        }
        if href.trim_start().starts_with('#') {
            let slide_num = resolve_slide_target(href, self.slide_targets)?;
            let rid = add_rel(
                &mut self.rels,
                office_rel_type("slide"),
                format!("slide{slide_num}.xml"),
                false,
            );
            return Some((rid, Some("ppaction://hlinksldjump".into())));
        }
        let rid = add_rel(
            &mut self.rels,
            office_rel_type("hyperlink"),
            href.to_string(),
            true,
        );
        Some((rid, None))
    }

    /// Build `<p:cNvPr>` for `ln`, attaching `<a:hlinkClick>` when `ln` or an ancestor `<a>` has an `href`.
    pub fn shape_props(&mut self, id: u32, name: &str, ln: &LayoutNode) -> El {
        let link = ln
            .node
            .href
            .as_ref()
            .map(|h| (h.clone(), ln.node.tooltip.clone()))
            .or_else(|| self.active_link.clone());
        let link = link.and_then(|(href, tooltip)| {
            let (rid, action) = self.register_hyperlink(&href)?;
            Some(
                El::new("a:hlinkClick")
                    .attr("r:id", rid)
                    .attr_opt("action", action.as_deref())
                    .attr_opt("tooltip", tooltip.as_deref()),
            )
        });
        drawingml::object_properties_with_layout(
            id,
            name,
            &ln.node,
            link,
            ln.style.position == presentlib_style::Position::Absolute,
        )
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
