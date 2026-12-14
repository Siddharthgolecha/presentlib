//! Thin wrapper emitting `<p:graphicFrame>` for embedded charts built by `presentlib-charts`.

use presentlib_layout::LayoutNode;
use presentlib_xml::El;

use presentlib_pptx_core::drawingml::{graphic_frame_with_placeholder, xfrm_xml};

const CHART_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Emit a `<p:graphicFrame>` referencing an embedded OOXML chart relationship `rid`.
pub fn chart_graphic_frame_xml(props: El, ln: &LayoutNode, rid: &str) -> String {
    let chart = El::new("c:chart")
        .attr("xmlns:c", NS_CHART)
        .attr("xmlns:r", NS_REL)
        .attr("r:id", rid);
    let graphic_data = El::new("a:graphicData").attr("uri", CHART_URI).child(chart);
    graphic_frame_with_placeholder(
        props,
        ln.rect,
        None,
        graphic_data,
        ln.placeholder_match.as_ref(),
    )
}

/// Emit a `<p:graphicFrame>` whose graphicData contains the ChartEx relationship element.
pub fn chartex_graphic_frame_xml(props: El, ln: &LayoutNode, rid: &str) -> String {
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
    let frame = graphic_frame_with_placeholder(
        props.clone(),
        ln.rect,
        None,
        graphic_data,
        ln.placeholder_match.as_ref(),
    );
    let fallback =
        El::new("p:sp")
            .child(
                El::new("p:nvSpPr")
                    .child(props)
                    .child(El::new("p:cNvSpPr").attr("txBox", "1"))
                    .child(El::new("p:nvPr")),
            )
            .child(
                El::new("p:spPr").raw(xfrm_xml(ln)).child(
                    El::new("a:prstGeom")
                        .attr("prst", "rect")
                        .child(El::new("a:avLst")),
                ),
            )
            .child(
                El::new("p:txBody")
                    .child(El::new("a:bodyPr"))
                    .child(El::new("a:lstStyle"))
                    .child(El::new("a:p").child(El::new("a:r").child(
                        El::new("a:t").text("This chart requires PowerPoint 2016 or later."),
                    ))),
            );
    El::new("mc:AlternateContent")
        .attr(
            "xmlns:mc",
            "http://schemas.openxmlformats.org/markup-compatibility/2006",
        )
        .child(
            El::new("mc:Choice")
                .attr(
                    "xmlns:cx1",
                    "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex",
                )
                .attr("Requires", "cx1")
                .raw(frame),
        )
        .child(El::new("mc:Fallback").child(fallback))
        .to_xml()
}
