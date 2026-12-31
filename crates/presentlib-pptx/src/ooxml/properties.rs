//! Document and presentation property parts: core/app props, presProps, viewProps, tableStyles.

use presentlib_ir::DeckMetadata;
use presentlib_xml::El;

use super::{NS_A, root_with_office_namespaces};

const NS_EXTENDED_PROPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
const NS_CORE_PROPS: &str =
    "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const NS_DC: &str = "http://purl.org/dc/elements/1.1/";
const NS_DCTERMS: &str = "http://purl.org/dc/terms/";
const NS_XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

pub fn core_props_xml(title: &str, metadata: &DeckMetadata) -> String {
    let creator = metadata.author.as_deref().unwrap_or("presentlib");
    let mut el = El::new("cp:coreProperties")
        .attr("xmlns:cp", NS_CORE_PROPS)
        .attr("xmlns:dc", NS_DC)
        .attr("xmlns:dcterms", NS_DCTERMS)
        .attr("xmlns:xsi", NS_XSI)
        .child(El::new("dc:title").text(title))
        .child(El::new("dc:creator").text(creator));
    if let Some(subj) = &metadata.subject {
        el = el.child(El::new("dc:subject").text(subj));
    }
    if let Some(desc) = &metadata.description {
        el = el.child(El::new("dc:description").text(desc));
    }
    if let Some(kw) = &metadata.keywords {
        el = el.child(El::new("cp:keywords").text(kw));
    }
    el.to_document()
}

pub fn app_props_xml(slide_count: usize, metadata: &DeckMetadata) -> String {
    let mut el = El::new("Properties")
        .attr("xmlns", NS_EXTENDED_PROPS)
        .child(El::new("Application").text("presentlib"))
        .child(El::new("Slides").text(slide_count.to_string()));
    if let Some(company) = &metadata.company {
        el = el.child(El::new("Company").text(company));
    }
    el.to_document()
}

pub fn pres_props_xml(kiosk_mode: bool, show_loop: bool) -> String {
    let mut show_pr = El::new("p:showPr");
    if show_loop {
        show_pr = show_pr.attr("loop", 1);
    }
    if kiosk_mode {
        show_pr = show_pr.child(El::new("p:kiosk"));
    }
    let mut root = root_with_office_namespaces("p:presentationPr");
    if kiosk_mode || show_loop {
        root = root.child(show_pr);
    }
    root.to_document()
}

pub fn view_props_xml() -> String {
    root_with_office_namespaces("p:viewPr").to_document()
}

pub fn table_styles_xml() -> String {
    El::new("a:tblStyleLst")
        .attr("xmlns:a", NS_A)
        .attr("def", "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}")
        .to_document()
}
