//! Thin wrapper emitting `<p:graphicFrame>` for native OOXML SmartArt built by `presentlib-smartart`.

use presentlib_layout::Rect;
use presentlib_xml::El;

use presentlib_pptx_core::drawingml::graphic_frame_xml;

const DIAGRAM_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Relationship ids of the four SmartArt parts a graphic frame references.
pub struct DiagramRelIds<'a> {
    /// `dm` = data
    pub data: &'a str,
    /// `lo` = layout
    pub layout: &'a str,
    /// `qs` = quickStyle
    pub quick_style: &'a str,
    /// `cs` = colors
    pub colors: &'a str,
}

/// Emit a `<p:graphicFrame>` referencing the SmartArt diagram parts.
pub fn smartart_graphic_frame_xml(
    id: u32,
    name: &str,
    rect: Rect,
    rids: &DiagramRelIds<'_>,
) -> String {
    let rel_ids = El::new("dgm:relIds")
        .attr("xmlns:dgm", DIAGRAM_URI)
        .attr("xmlns:r", NS_REL)
        .attr("r:dm", rids.data)
        .attr("r:lo", rids.layout)
        .attr("r:qs", rids.quick_style)
        .attr("r:cs", rids.colors);
    let graphic_data = El::new("a:graphicData")
        .attr("uri", DIAGRAM_URI)
        .child(rel_ids);
    graphic_frame_xml(id, name, rect, None, graphic_data)
}
