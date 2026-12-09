//! Native 5-part (+ optional `drawingN.xml.rels`) OOXML DrawingML Diagram (`dgm:*` / `dsp:*`) emitter.

mod data;
mod definitions;
mod drawing;

use std::collections::HashMap;

use presentlib_ir::{Color, SmartArtSpec, Theme};
use presentlib_xml::El;

use crate::layout::SmartArtLayoutResult;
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

/// Build all 5 native OOXML SmartArt XML parts (plus optional `drawingN.xml.rels` for images/links).
pub fn build_ooxml_smartart(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    drawing_rel_id: &str,
    media_targets: &HashMap<String, String>,
    theme: &Theme,
) -> SmartArtPackage {
    let palette = resolve_palette_colors(theme, &spec.colors);
    let (drawing_xml, drawing_rels_xml) = drawing::build_drawing_xml(layout, media_targets, theme);

    SmartArtPackage {
        data_xml: data::build_data_xml(spec, layout, drawing_rel_id, theme),
        layout_xml: definitions::build_layout_xml(spec.kind),
        colors_xml: definitions::build_colors_xml(spec.color_scheme, &palette),
        quick_style_xml: definitions::build_quick_style_xml(spec.quick_style),
        drawing_xml,
        drawing_rels_xml,
    }
}
