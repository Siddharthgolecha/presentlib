//! Slide master and slide layout parts (and their relationships).

use presentlib_xml::El;

use super::relationships::{REL_BASE, relationship, relationships_document};
use super::{FIRST_LAYOUT_ID, root_with_office_namespaces, shape_tree};

pub fn slide_master_xml_with_layouts(layout_count: usize) -> String {
    let layout_ids = (1..=layout_count.max(1)).map(|i| {
        El::new("p:sldLayoutId")
            .attr("id", FIRST_LAYOUT_ID + i as u64)
            .attr("r:id", format!("rId{i}"))
    });
    let clr_map = El::new("p:clrMap")
        .attr("bg1", "lt1")
        .attr("tx1", "dk1")
        .attr("bg2", "lt2")
        .attr("tx2", "dk2")
        .attr("accent1", "accent1")
        .attr("accent2", "accent2")
        .attr("accent3", "accent3")
        .attr("accent4", "accent4")
        .attr("accent5", "accent5")
        .attr("accent6", "accent6")
        .attr("hlink", "hlink")
        .attr("folHlink", "folHlink");
    root_with_office_namespaces("p:sldMaster")
        .child(El::new("p:cSld").child(shape_tree("")))
        .child(clr_map)
        .child(El::new("p:sldLayoutIdLst").children(layout_ids))
        .to_document()
}

pub fn slide_master_rels_xml_with_layouts(layout_count: usize) -> String {
    let count = layout_count.max(1);
    let mut rels: Vec<El> = (1..=count)
        .map(|i| {
            relationship(
                format!("rId{i}"),
                format!("{REL_BASE}/slideLayout"),
                format!("../slideLayouts/slideLayout{i}.xml"),
            )
        })
        .collect();
    rels.push(relationship(
        format!("rId{}", count + 1),
        format!("{REL_BASE}/theme"),
        "../theme/theme1.xml".into(),
    ));
    relationships_document(rels)
}

fn slide_layout_document(layout_type: &str, name: &str, bg_xml: &str, shapes_xml: &str) -> String {
    root_with_office_namespaces("p:sldLayout")
        .attr("type", layout_type)
        .attr("preserve", 1)
        .child(
            El::new("p:cSld")
                .attr("name", name)
                .raw(bg_xml)
                .child(shape_tree(shapes_xml)),
        )
        .to_document()
}

pub fn custom_slide_layout_xml(
    name: &str,
    layout_type: &str,
    bg_xml: &str,
    shapes_xml: &str,
) -> String {
    slide_layout_document(layout_type, name, bg_xml, shapes_xml)
}

pub fn slide_layout_xml() -> String {
    slide_layout_document("blank", "Blank", "", "")
}

pub fn slide_layout_rels_xml() -> String {
    relationships_document(vec![relationship(
        "rId1",
        format!("{REL_BASE}/slideMaster"),
        "../slideMasters/slideMaster1.xml".into(),
    )])
}
