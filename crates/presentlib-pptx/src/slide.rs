//! Slide and slide-layout XML assembly.

use std::path::Path;

use presentlib_ir::Theme;
use presentlib_ir::text::xml_escape;
use presentlib_layout::{LayoutNode, LayoutSlide};

use crate::animations;
use crate::drawingml::background_xml;
use crate::emitter::SlideEmitter;
use crate::ooxml;
use crate::parts::{PackageParts, SlideCtx, SlideRel, office_rel_type, relationships_xml};

/// A rendered part together with its relationships part.
pub(crate) struct RenderedPart {
    pub xml: String,
    pub rels_xml: String,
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
) -> RenderedPart {
    let sctx = SlideCtx {
        slide_num: 1,
        slide_count: slide_count.max(1),
    };
    let master = first_rel(
        "slideMaster",
        "../slideMasters/slideMaster1.xml".to_string(),
    );
    let tree = SlideEmitter::new(sctx, theme, base_dir, parts, master).emit_tree(&root.children);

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
) -> RenderedPart {
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count,
    };
    let layout_rel = first_rel(
        "slideLayout",
        format!("../slideLayouts/slideLayout{layout_num}.xml"),
    );
    let tree =
        SlideEmitter::new(sctx, theme, base_dir, parts, layout_rel).emit_tree(&slide.root.children);

    let slide_name = slide
        .name
        .as_deref()
        .map(|n| format!(" name=\"{}\"", xml_escape(n)))
        .unwrap_or_default();

    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
  <p:cSld{name}>
{bg}    <p:spTree>
      <p:nvGrpSpPr>
        <p:cNvPr id="1" name=""/>
        <p:cNvGrpSpPr/>
        <p:nvPr/>
      </p:nvGrpSpPr>
      <p:grpSpPr>
        <a:xfrm>
          <a:off x="0" y="0"/>
          <a:ext cx="0" cy="0"/>
          <a:chOff x="0" y="0"/>
          <a:chExt cx="0" cy="0"/>
        </a:xfrm>
      </p:grpSpPr>
{shapes}    </p:spTree>
  </p:cSld>
  <p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
{transition}{timing}</p:sld>
"#,
        name = slide_name,
        bg = background_xml(&slide.root.style),
        shapes = tree.sp_tree,
        transition = animations::transition_xml(slide.transition),
        timing = animations::timing_xml(&tree.animated)
    );

    RenderedPart {
        xml,
        rels_xml: relationships_xml(&tree.rels),
    }
}
