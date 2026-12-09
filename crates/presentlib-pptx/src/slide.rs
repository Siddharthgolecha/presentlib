//! Slide and slide-layout XML assembly.

use std::collections::HashMap;
use std::path::Path;

use presentlib_ir::Theme;
use presentlib_layout::{LayoutNode, LayoutSlide};

use presentlib_ir::Animation;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::background_xml;
use presentlib_pptx_core::parts::{
    PackageParts, SlideCtx, SlideRel, office_rel_type, relationships_xml,
};
use presentlib_pptx_shapes::emit_node;

use crate::animations;
use crate::ooxml;

/// A rendered part together with its relationships part.
pub(crate) struct RenderedPart {
    pub xml: String,
    pub rels_xml: String,
}

/// Result of emitting a slide's shape tree.
struct EmittedTree {
    sp_tree: String,
    rels: Vec<SlideRel>,
    animated: Vec<(u32, Animation)>,
}

/// Emit every child and hand back the accumulated shape tree and relationships.
fn emit_tree(mut em: SlideEmitter<'_>, children: &[LayoutNode]) -> EmittedTree {
    let mut ordered: Vec<&LayoutNode> = children.iter().collect();
    ordered.sort_by_key(|c| c.style.z_index);
    for child in ordered {
        emit_node(&mut em, child);
    }
    EmittedTree {
        sp_tree: em.out,
        rels: em.rels,
        animated: em.animated,
    }
}

fn first_rel(rel_name: &str, target: String) -> SlideRel {
    SlideRel {
        rid: "rId1".to_string(),
        rel_type: office_rel_type(rel_name),
        target,
        external: false,
    }
}

/// Render a custom slide layout (`slideLayout2..N`); layout 1 is the built-in blank layout.
pub(crate) fn render_layout(
    name: &str,
    root: &LayoutNode,
    slide_count: usize,
    theme: &Theme,
    base_dir: Option<&Path>,
    parts: &mut PackageParts,
    slide_targets: &HashMap<String, usize>,
) -> RenderedPart {
    let sctx = SlideCtx {
        slide_num: 1,
        slide_count: slide_count.max(1),
    };
    let master = first_rel(
        "slideMaster",
        "../slideMasters/slideMaster1.xml".to_string(),
    );
    let tree = emit_tree(
        SlideEmitter::new(sctx, theme, base_dir, parts, slide_targets, master),
        &root.children,
    );

    RenderedPart {
        xml: ooxml::custom_slide_layout_xml(name, &background_xml(&root.style), &tree.sp_tree),
        rels_xml: relationships_xml(&tree.rels),
    }
}

pub(crate) fn render_slide(
    slide: &LayoutSlide,
    slide_count: usize,
    layout_num: usize,
    theme: &Theme,
    base_dir: Option<&Path>,
    parts: &mut PackageParts,
    slide_targets: &HashMap<String, usize>,
) -> RenderedPart {
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count,
    };
    let layout_rel = first_rel(
        "slideLayout",
        format!("../slideLayouts/slideLayout{layout_num}.xml"),
    );
    let tree = emit_tree(
        SlideEmitter::new(sctx, theme, base_dir, parts, slide_targets, layout_rel),
        &slide.root.children,
    );

    let xml = ooxml::slide_document_xml(
        slide.name.as_deref(),
        &background_xml(&slide.root.style),
        &tree.sp_tree,
        &animations::transition_xml(slide.transition),
        &animations::timing_xml(&tree.animated),
    );

    RenderedPart {
        xml,
        rels_xml: relationships_xml(&tree.rels),
    }
}
