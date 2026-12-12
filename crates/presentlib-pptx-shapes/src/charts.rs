//! Thin wrapper emitting `<p:graphicFrame>` for embedded charts built by `presentlib-charts`.

use presentlib_layout::Rect;
use presentlib_xml::El;

use presentlib_pptx_core::drawingml::graphic_frame_with_properties;

const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Emit a `<p:graphicFrame>` referencing an embedded OOXML chart relationship `rid`.
pub fn chart_graphic_frame_xml(props: El, rect: Rect, rid: &str) -> String {
    let chart = El::new("c:chart")
        .attr("xmlns:c", NS_CHART)
        .attr("xmlns:r", NS_REL)
        .attr("r:id", rid);
    let graphic_data = El::new("a:graphicData").attr("uri", CHART_URI).child(chart);
    graphic_frame_with_properties(props, rect, None, graphic_data)
}

/// Emit a `<p:graphicFrame>` whose graphicData contains the ChartEx relationship element.
pub fn chartex_graphic_frame_xml(props: El, rect: Rect, rid: &str) -> String {
    let chart = El::new("cx:chart")
        .attr(
            "xmlns:cx",
            "http://schemas.microsoft.com/office/drawing/2014/chartex",
        )
        .attr("xmlns:r", NS_REL)
        .attr("r:id", rid);
    let graphic_data = El::new("a:graphicData")
        .attr(
            "uri",
            "http://schemas.microsoft.com/office/drawing/2014/chartex",
        )
        .child(chart);
    graphic_frame_with_properties(props, rect, None, graphic_data)
}
