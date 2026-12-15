//! Static OOXML package parts for a valid, minimal PowerPoint (.pptx) archive.
//!
//! Module map:
//! - [`content_types`]: the `Content_Types` part
//! - [`relationships`]: root `.rels`, `presentation.xml` and its relationships; owns the shared
//!   relationship builders
//! - [`properties`]: core/app document properties, presProps, viewProps, tableStyles
//! - [`theme`]: the `theme1` part
//! - [`layouts`]: slide master and slide layout parts
//! - [`slide`]: slide and notes-slide documents
//!
//! This file keeps the namespace constants and shape-tree helpers shared by several submodules;
//! every part builder used outside `ooxml` is re-exported here.

use presentlib_xml::El;

mod content_types;
mod layouts;
mod properties;
mod relationships;
mod slide;
mod theme;

pub use content_types::{ContentTypesParams, content_types_xml};
pub use layouts::{
    custom_slide_layout_xml, slide_layout_rels_xml, slide_layout_xml,
    slide_master_rels_xml_with_layouts, slide_master_xml_with_layouts,
};
pub use properties::{
    app_props_xml, core_props_xml, pres_props_xml, table_styles_xml, view_props_xml,
};
pub use relationships::{PresentationParams, presentation_bundle_xml, root_rels_xml};
pub use slide::{notes_slide_xml, slide_document_xml};
pub use theme::theme_xml;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";

/// Layout ids share the slide-master id space and start above `2^31`.
const FIRST_LAYOUT_ID: u64 = 2_147_483_648;

fn root_with_office_namespaces(tag: &'static str) -> El {
    El::new(tag)
        .attr("xmlns:a", NS_A)
        .attr("xmlns:r", NS_R)
        .attr("xmlns:p", NS_P)
}

/// `<p:spTree>` holding only the root group properties; callers append the shapes.
fn shape_tree_root() -> El {
    let zero =
        |tag: &'static str, a: &'static str, b: &'static str| El::new(tag).attr(a, 0).attr(b, 0);
    let xfrm = El::new("a:xfrm")
        .child(zero("a:off", "x", "y"))
        .child(zero("a:ext", "cx", "cy"))
        .child(zero("a:chOff", "x", "y"))
        .child(zero("a:chExt", "cx", "cy"));
    El::new("p:spTree")
        .child(
            El::new("p:nvGrpSpPr")
                .child(El::new("p:cNvPr").attr("id", 1).attr("name", ""))
                .child(El::new("p:cNvGrpSpPr"))
                .child(El::new("p:nvPr")),
        )
        .child(El::new("p:grpSpPr").child(xfrm))
}

/// `<p:spTree>` with only the root group properties, followed by `shapes_xml`.
fn shape_tree(shapes_xml: &str) -> El {
    shape_tree_root().raw(shapes_xml)
}

/// `<p:clrMapOvr>` telling the part to inherit the master's colour mapping.
fn master_color_mapping_override() -> El {
    El::new("p:clrMapOvr").child(El::new("a:masterClrMapping"))
}
