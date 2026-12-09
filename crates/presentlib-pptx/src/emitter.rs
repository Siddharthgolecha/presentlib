//! Per-slide emission state and `NodeKind` dispatch.

use std::path::Path;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Animation, Color, NodeKind, Theme};
use presentlib_layout::LayoutNode;
use presentlib_style::{Background, Display};

use crate::composites::{self, TableParams};
use crate::drawingml::group_open_xml;
use crate::parts::{PackageParts, SlideCtx, SlideRel};
use crate::shapes::BulletList;

/// Mutable state threaded through the emission of one slide (or slide layout).
pub(crate) struct SlideEmitter<'a> {
    pub(crate) sctx: SlideCtx,
    pub(crate) theme: &'a Theme,
    pub(crate) base_dir: Option<&'a Path>,
    pub(crate) parts: &'a mut PackageParts,
    pub(crate) rels: Vec<SlideRel>,
    pub(crate) next_id: u32,
    pub(crate) animated: Vec<(u32, Animation)>,
    pub(crate) out: String,
}

/// Result of emitting a slide's shape tree.
pub(crate) struct EmittedTree {
    pub sp_tree: String,
    pub rels: Vec<SlideRel>,
    pub animated: Vec<(u32, Animation)>,
}

/// Shape ids start at 2 because id 1 is the slide's root group.
const FIRST_SHAPE_ID: u32 = 2;

impl<'a> SlideEmitter<'a> {
    pub(crate) fn new(
        sctx: SlideCtx,
        theme: &'a Theme,
        base_dir: Option<&'a Path>,
        parts: &'a mut PackageParts,
        first_rel: SlideRel,
    ) -> Self {
        Self {
            sctx,
            theme,
            base_dir,
            parts,
            rels: vec![first_rel],
            next_id: FIRST_SHAPE_ID,
            animated: Vec::new(),
            out: String::new(),
        }
    }

    pub(crate) fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Emit every child and hand back the accumulated shape tree and relationships.
    pub(crate) fn emit_tree(mut self, children: &[LayoutNode]) -> EmittedTree {
        for child in children {
            self.emit_node(child);
        }
        EmittedTree {
            sp_tree: self.out,
            rels: self.rels,
            animated: self.animated,
        }
    }

    pub(crate) fn emit_node(&mut self, ln: &LayoutNode) {
        if ln.style.display == Display::None {
            return;
        }
        let first_id = self.next_id;

        match &ln.node.kind {
            NodeKind::Row { .. }
            | NodeKind::Column { .. }
            | NodeKind::Grid { .. }
            | NodeKind::Stack { .. }
            | NodeKind::Box { .. } => self.emit_container(ln),
            NodeKind::Text {
                paragraphs, wrap, ..
            } => {
                let id = self.alloc_id();
                self.emit_text_shape(id, ln, paragraphs, *wrap);
            }
            NodeKind::Bullets {
                items,
                marker,
                indent_pt,
                item_gap_pt,
            } => {
                let id = self.alloc_id();
                let list = BulletList {
                    items,
                    marker: *marker,
                    indent_pt: *indent_pt,
                    item_gap_pt: *item_gap_pt,
                };
                self.emit_bullets_shape(id, ln, &list);
            }
            NodeKind::Shape { shape, label } => {
                let id = self.alloc_id();
                self.emit_geom_shape(id, ln, *shape, label.as_deref());
            }
            NodeKind::Divider { .. } => self.emit_divider(ln),
            NodeKind::Image { src, .. } => self.emit_image(ln, src),
            NodeKind::Connector {
                routing,
                arrow,
                dashed,
                label,
                ..
            } => {
                let id = self.alloc_id();
                let spec = crate::shapes::ConnectorSpec {
                    routing: *routing,
                    arrow: *arrow,
                    dashed: *dashed,
                    label: label.as_deref(),
                };
                self.emit_connector_shape(id, ln, &spec);
            }
            NodeKind::Spacer => {}
            NodeKind::Math { latex } => {
                let id = self.alloc_id();
                self.emit_math_shape(id, ln, latex);
            }
            NodeKind::Chart(spec) => self.emit_chart(ln, spec),
            NodeKind::SmartArt(spec) => self.emit_smartart(ln, spec),
            NodeKind::Table {
                rows,
                col_widths,
                borders,
                header_fill,
                zebra,
            } => {
                let params = TableParams {
                    rows,
                    col_widths,
                    borders: *borders,
                    header_fill: header_fill.as_deref(),
                    zebra: *zebra,
                };
                composites::emit_table(self, ln, &params);
            }
        }

        if let Some(anim) = ln.node.animate
            && self.next_id > first_id
        {
            self.animated.push((first_id, anim));
        }
    }

    /// Layout containers become a `<p:grpSp>` (when `grouped`) wrapping an optional backing box.
    fn emit_container(&mut self, ln: &LayoutNode) {
        if ln.node.grouped {
            let gid = self.alloc_id();
            let name = ln.node.id.as_deref().unwrap_or(&ln.node.tag);
            self.out.push_str(&group_open_xml(
                gid,
                name,
                pt_to_emu(ln.rect.x),
                pt_to_emu(ln.rect.y),
                pt_to_emu(ln.rect.width.max(1.0)),
                pt_to_emu(ln.rect.height.max(1.0)),
            ));
        }
        if has_visible_box(ln) {
            let id = self.alloc_id();
            self.emit_box_shape(id, ln);
        }
        for child in &ln.children {
            self.emit_node(child);
        }
        if ln.node.grouped {
            self.out.push_str("      </p:grpSp>\n");
        }
    }

    /// A divider is a borderless box filled with the border colour.
    fn emit_divider(&mut self, ln: &LayoutNode) {
        let id = self.alloc_id();
        let color = ln.style.border_color.unwrap_or_else(|| {
            self.theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER)
        });
        let mut filled = ln.clone();
        filled.style.background = Some(Background::Solid(color));
        filled.style.border_width = 0.0;
        self.emit_box_shape(id, &filled);
    }
}

fn has_visible_box(ln: &LayoutNode) -> bool {
    ln.style.background.is_some()
        || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
}
