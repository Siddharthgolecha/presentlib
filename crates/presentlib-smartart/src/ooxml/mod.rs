//! Native 5-part (+ optional `drawingN.xml.rels`) OOXML DrawingML Diagram (`dgm:*` / `dsp:*`) emitter.

mod data;
mod definitions;
mod drawing;
mod native_layout;

use std::collections::HashMap;

use presentlib_ir::{Color, SmartArtKind, SmartArtSpec, Theme};
use presentlib_xml::El;

use self::native_layout::NativeLayout;
use crate::layout::{DiagramGeom, SmartArtLayoutResult};
use crate::{SmartArtPackage, resolve_palette_colors};

const NS_DGM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

/// `<a:solidFill><a:srgbClr val="…"/></a:solidFill>`
fn solid_fill(color: Color) -> El {
    El::new("a:solidFill").child(srgb(color))
}

/// `<a:srgbClr val="…"/>`
fn srgb(color: Color) -> El {
    El::new("a:srgbClr").attr("val", color.to_ooxml_hex())
}

/// `<a:schemeClr val="…"/>`
fn scheme_clr(val: &'static str) -> El {
    El::new("a:schemeClr").attr("val", val)
}

/// Points of the largest leading text in the drawing: an item's title, or its body when it has none.
fn layout_text_size(layout: &SmartArtLayoutResult) -> f32 {
    const FALLBACK_TEXT_SIZE_PT: f32 = 18.0;
    let size = layout
        .shapes
        .iter()
        .map(|shape| {
            if shape.title.is_empty() {
                shape.font_size_pt
            } else {
                shape.title_size_pt
            }
        })
        .fold(0.0, f32::max);
    if size > 0.0 {
        size
    } else {
        FALLBACK_TEXT_SIZE_PT
    }
}

fn node_geometry(layout: &SmartArtLayoutResult) -> definitions::NodeGeometry {
    let tip_adj = layout
        .shapes
        .iter()
        .find(|shape| matches!(shape.geom, DiagramGeom::Chevron | DiagramGeom::HomePlate))
        .map(|shape| drawing::arrow_tip_adj(shape.w, shape.h));
    definitions::NodeGeometry {
        text_size_pt: layout_text_size(layout),
        tip_adj,
    }
}

/// Build all 5 native OOXML SmartArt XML parts (plus optional `drawingN.xml.rels` for images/links).
pub fn build_ooxml_smartart(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
) -> SmartArtPackage {
    build_package(spec, layout, drawing_rel_id, media_targets, theme, None)
}

/// Build a diagram whose native layout uses the same coordinate space as its slide frame.
pub fn build_ooxml_smartart_at_size(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
    size: (f32, f32),
) -> SmartArtPackage {
    build_package(
        spec,
        layout,
        drawing_rel_id,
        media_targets,
        theme,
        Some(size),
    )
}

fn build_package(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
    size: Option<(f32, f32)>,
) -> SmartArtPackage {
    let palette = resolve_palette_colors(theme, &spec.colors);
    let (drawing_xml, drawing_rels_xml) = drawing::build_drawing_xml(layout, media_targets, theme);
    let mut native = size
        .filter(|_| spec.kind != SmartArtKind::Chevron)
        .map(|size| NativeLayout::new(layout, size, media_targets, spec.kind));

    SmartArtPackage {
        data_xml: data::build_data_xml(spec, layout, drawing_rel_id, theme, native.as_mut()),
        layout_xml: definitions::build_layout_xml(
            spec.kind,
            &node_geometry(layout),
            native.as_ref(),
        ),
        colors_xml: definitions::build_colors_xml(spec.color_scheme, &palette, native.as_ref()),
        quick_style_xml: definitions::build_quick_style_xml(spec.quick_style, native.as_ref()),
        drawing_xml,
        drawing_rels_xml,
        data_rels_xml: native.and_then(|layout| layout.rels_xml),
    }
}
