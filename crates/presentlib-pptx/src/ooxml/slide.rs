//! Slide and notes-slide documents.

use presentlib_xml::El;

use super::{
    master_color_mapping_override, root_with_office_namespaces, shape_tree, shape_tree_root,
};

/// Slide thumbnail placeholder on a notes page.
fn notes_slide_image_placeholder() -> El {
    El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", 2)
                        .attr("name", "Slide Image Placeholder 1"),
                )
                .child(
                    El::new("p:cNvSpPr").child(
                        El::new("a:spLocks")
                            .attr("noGrp", 1)
                            .attr("noRot", 1)
                            .attr("noChangeAspect", 1),
                    ),
                )
                .child(El::new("p:nvPr").child(El::new("p:ph").attr("type", "sldImg"))),
        )
        .child(El::new("p:spPr"))
}

/// Speaker-notes text placeholder on a notes page, filled with `tx_body_xml`.
fn notes_body_placeholder(tx_body_xml: &str) -> El {
    El::new("p:sp")
        .child(
            El::new("p:nvSpPr")
                .child(
                    El::new("p:cNvPr")
                        .attr("id", 3)
                        .attr("name", "Notes Placeholder 2"),
                )
                .child(El::new("p:cNvSpPr").child(El::new("a:spLocks").attr("noGrp", 1)))
                .child(
                    El::new("p:nvPr").child(El::new("p:ph").attr("type", "body").attr("idx", 1)),
                ),
        )
        .child(El::new("p:spPr"))
        .raw(tx_body_xml)
}

/// Complete `<p:notes>` document for one slide's speaker notes.
pub fn notes_slide_xml(tx_body_xml: &str) -> String {
    root_with_office_namespaces("p:notes")
        .child(
            El::new("p:cSld").child(
                shape_tree_root()
                    .child(notes_slide_image_placeholder())
                    .child(notes_body_placeholder(tx_body_xml)),
            ),
        )
        .child(master_color_mapping_override())
        .to_document()
}

/// Complete `<p:sld>` document for one slide.
pub fn slide_document_xml(
    name: Option<&str>,
    hidden: bool,
    bg_xml: &str,
    shapes_xml: &str,
    transition_xml: &str,
    timing_xml: &str,
    show_master: Option<bool>,
) -> String {
    root_with_office_namespaces("p:sld")
        .attr_opt("show", hidden.then_some(0))
        .attr_opt("showMasterSp", show_master.map(u8::from))
        .child(
            El::new("p:cSld")
                .attr_opt("name", name)
                .raw(bg_xml)
                .child(shape_tree(shapes_xml)),
        )
        .child(master_color_mapping_override())
        .raw(transition_xml)
        .raw(timing_xml)
        .to_document()
}
