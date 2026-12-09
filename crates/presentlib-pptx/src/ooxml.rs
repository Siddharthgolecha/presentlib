//! Static OOXML package parts for a valid, minimal PowerPoint (.pptx) archive.

use std::collections::HashSet;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Color, Theme};
use presentlib_xml::El;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_CONTENT_TYPES: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const NS_RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const NS_EXTENDED_PROPS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
const NS_CORE_PROPS: &str =
    "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const NS_DC: &str = "http://purl.org/dc/elements/1.1/";
const NS_DCTERMS: &str = "http://purl.org/dc/terms/";
const NS_XSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

const REL_BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT_PRESENTATIONML: &str = "application/vnd.openxmlformats-officedocument.presentationml";
const CT_DRAWINGML: &str = "application/vnd.openxmlformats-officedocument.drawingml";

/// First relationship id after master (1), presProps (2), viewProps (3) and tableStyles (4).
const FIRST_SLIDE_RID: usize = 5;
/// First slide id PowerPoint accepts is 256.
const FIRST_SLIDE_ID: usize = 256;
/// Layout ids share the slide-master id space and start above `2^31`.
const FIRST_LAYOUT_ID: u64 = 2_147_483_648;
/// Standard notes page size (EMU), 7.5in x 10in portrait.
const NOTES_SIZE_EMU: (i64, i64) = (6_858_000, 9_144_000);

fn root_with_office_namespaces(tag: &'static str) -> El {
    El::new(tag)
        .attr("xmlns:a", NS_A)
        .attr("xmlns:r", NS_R)
        .attr("xmlns:p", NS_P)
}

fn default_content_type(ext: &str, content_type: &str) -> El {
    El::new("Default")
        .attr("Extension", ext)
        .attr("ContentType", content_type)
}

fn override_content_type(part: String, content_type: String) -> El {
    El::new("Override")
        .attr("PartName", part)
        .attr("ContentType", content_type)
}

fn image_content_type(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

pub fn content_types_xml(
    slide_count: usize,
    layout_count: usize,
    chart_count: usize,
    diagram_count: usize,
    image_exts: &[String],
) -> String {
    let mut types = El::new("Types")
        .attr("xmlns", NS_CONTENT_TYPES)
        .child(default_content_type(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        ))
        .child(default_content_type("xml", "application/xml"))
        .child(default_content_type(
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ));

    let mut seen = HashSet::new();
    for ext in image_exts {
        let lower = ext.to_ascii_lowercase();
        if seen.insert(lower.clone()) {
            types = types.child(default_content_type(&lower, image_content_type(&lower)));
        }
    }

    let fixed_parts = [
        (
            "/ppt/presentation.xml",
            format!("{CT_PRESENTATIONML}.presentation.main+xml"),
        ),
        (
            "/ppt/presProps.xml",
            format!("{CT_PRESENTATIONML}.presProps+xml"),
        ),
        (
            "/ppt/viewProps.xml",
            format!("{CT_PRESENTATIONML}.viewProps+xml"),
        ),
        (
            "/ppt/tableStyles.xml",
            format!("{CT_PRESENTATIONML}.tableStyles+xml"),
        ),
        (
            "/ppt/slideMasters/slideMaster1.xml",
            format!("{CT_PRESENTATIONML}.slideMaster+xml"),
        ),
        (
            "/ppt/theme/theme1.xml",
            "application/vnd.openxmlformats-officedocument.theme+xml".to_string(),
        ),
        (
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_string(),
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_string(),
        ),
    ];
    for (part, ct) in fixed_parts {
        types = types.child(override_content_type(part.to_string(), ct));
    }

    for i in 1..=layout_count.max(1) {
        types = types.child(override_content_type(
            format!("/ppt/slideLayouts/slideLayout{i}.xml"),
            format!("{CT_PRESENTATIONML}.slideLayout+xml"),
        ));
    }
    for i in 1..=slide_count {
        types = types.child(override_content_type(
            format!("/ppt/slides/slide{i}.xml"),
            format!("{CT_PRESENTATIONML}.slide+xml"),
        ));
    }
    for i in 1..=chart_count {
        types = types.child(override_content_type(
            format!("/ppt/charts/chart{i}.xml"),
            format!("{CT_DRAWINGML}.chart+xml"),
        ));
    }
    for i in 1..=diagram_count {
        let diagram_parts = [
            ("data", format!("{CT_DRAWINGML}.diagramData+xml")),
            ("layout", format!("{CT_DRAWINGML}.diagramLayout+xml")),
            ("quickStyle", format!("{CT_DRAWINGML}.diagramStyle+xml")),
            ("colors", format!("{CT_DRAWINGML}.diagramColors+xml")),
            (
                "drawing",
                "application/vnd.ms-office.drawingml.diagramDrawing+xml".to_string(),
            ),
        ];
        for (name, ct) in diagram_parts {
            types = types.child(override_content_type(
                format!("/ppt/diagrams/{name}{i}.xml"),
                ct,
            ));
        }
    }
    types.to_document()
}

fn relationship(id: impl std::fmt::Display, rel_type: String, target: String) -> El {
    El::new("Relationship")
        .attr("Id", id)
        .attr("Type", rel_type)
        .attr("Target", target)
}

fn relationships_document(relationships: Vec<El>) -> String {
    El::new("Relationships")
        .attr("xmlns", NS_RELATIONSHIPS)
        .children(relationships)
        .to_document()
}

pub fn root_rels_xml() -> String {
    relationships_document(vec![
        relationship(
            "rId1",
            format!("{REL_BASE}/officeDocument"),
            "ppt/presentation.xml".into(),
        ),
        relationship(
            "rId2",
            "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties"
                .into(),
            "docProps/core.xml".into(),
        ),
        relationship(
            "rId3",
            format!("{REL_BASE}/extended-properties"),
            "docProps/app.xml".into(),
        ),
    ])
}

pub fn core_props_xml(title: &str) -> String {
    El::new("cp:coreProperties")
        .attr("xmlns:cp", NS_CORE_PROPS)
        .attr("xmlns:dc", NS_DC)
        .attr("xmlns:dcterms", NS_DCTERMS)
        .attr("xmlns:xsi", NS_XSI)
        .child(El::new("dc:title").text(title))
        .child(El::new("dc:creator").text("presentlib"))
        .to_document()
}

pub fn app_props_xml(slide_count: usize) -> String {
    El::new("Properties")
        .attr("xmlns", NS_EXTENDED_PROPS)
        .child(El::new("Application").text("presentlib"))
        .child(El::new("Slides").text(slide_count.to_string()))
        .to_document()
}

pub fn presentation_xml(slide_count: usize, width_pt: f32, height_pt: f32) -> String {
    let slide_ids = (1..=slide_count).map(|i| {
        El::new("p:sldId")
            .attr("id", FIRST_SLIDE_ID - 1 + i)
            .attr("r:id", format!("rId{}", FIRST_SLIDE_RID - 1 + i))
    });
    root_with_office_namespaces("p:presentation")
        .attr("saveSubsetFonts", 1)
        .child(
            El::new("p:sldMasterIdLst").child(
                El::new("p:sldMasterId")
                    .attr("id", FIRST_LAYOUT_ID)
                    .attr("r:id", "rId1"),
            ),
        )
        .child(El::new("p:sldIdLst").children(slide_ids))
        .child(
            El::new("p:sldSz")
                .attr("cx", pt_to_emu(width_pt))
                .attr("cy", pt_to_emu(height_pt)),
        )
        .child(
            El::new("p:notesSz")
                .attr("cx", NOTES_SIZE_EMU.0)
                .attr("cy", NOTES_SIZE_EMU.1),
        )
        .to_document()
}

pub fn presentation_rels_xml(slide_count: usize) -> String {
    let fixed = [
        ("slideMaster", "slideMasters/slideMaster1.xml"),
        ("presProps", "presProps.xml"),
        ("viewProps", "viewProps.xml"),
        ("tableStyles", "tableStyles.xml"),
    ];
    let mut rels: Vec<El> = fixed
        .iter()
        .enumerate()
        .map(|(i, (kind, target))| {
            relationship(
                format!("rId{}", i + 1),
                format!("{REL_BASE}/{kind}"),
                (*target).to_string(),
            )
        })
        .collect();
    rels.extend((1..=slide_count).map(|i| {
        relationship(
            format!("rId{}", FIRST_SLIDE_RID - 1 + i),
            format!("{REL_BASE}/slide"),
            format!("slides/slide{i}.xml"),
        )
    }));
    relationships_document(rels)
}

pub fn pres_props_xml() -> String {
    root_with_office_namespaces("p:presentationPr").to_document()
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

fn scheme_color(tag: &'static str, hex: String) -> El {
    El::new(tag).child(El::new("a:srgbClr").attr("val", hex))
}

fn font_group(tag: &'static str, typeface: &str) -> El {
    El::new(tag)
        .child(El::new("a:latin").attr("typeface", typeface))
        .child(El::new("a:ea").attr("typeface", ""))
        .child(El::new("a:cs").attr("typeface", ""))
}

fn placeholder_solid_fill() -> El {
    El::new("a:solidFill").child(El::new("a:schemeClr").attr("val", "phClr"))
}

fn placeholder_line(width_emu: u32) -> El {
    El::new("a:ln")
        .attr("w", width_emu)
        .child(placeholder_solid_fill())
}

/// Three identical children, as required by the format-scheme lists.
fn triple(make: impl Fn() -> El) -> Vec<El> {
    vec![make(), make(), make()]
}

pub fn theme_xml(theme: &Theme) -> String {
    let hex = |key: &str, fallback: Color| -> String {
        theme.resolve_color(key).unwrap_or(fallback).to_ooxml_hex()
    };
    let accent1 = hex("primary", Color::DEFAULT_PRIMARY);
    let accent2 = hex("purple", Color::rgb(165, 110, 255));
    let clr_scheme = El::new("a:clrScheme")
        .attr("name", "presentlib")
        .child(scheme_color("a:dk1", hex("text", Color::DEFAULT_TEXT)))
        .child(scheme_color("a:lt1", hex("background", Color::WHITE)))
        .child(scheme_color("a:dk2", hex("muted", Color::DEFAULT_MUTED)))
        .child(scheme_color(
            "a:lt2",
            hex("surface", Color::rgb(244, 244, 244)),
        ))
        .child(scheme_color("a:accent1", accent1.clone()))
        .child(scheme_color("a:accent2", accent2.clone()))
        .child(scheme_color(
            "a:accent3",
            hex("teal", Color::rgb(0, 157, 154)),
        ))
        .child(scheme_color(
            "a:accent4",
            hex("navy", Color::rgb(0, 45, 92)),
        ))
        .child(scheme_color(
            "a:accent5",
            hex("red", Color::rgb(250, 77, 86)),
        ))
        .child(scheme_color(
            "a:accent6",
            hex("neutral", Color::rgb(220, 220, 220)),
        ))
        .child(scheme_color("a:hlink", accent1))
        .child(scheme_color("a:folHlink", accent2));
    let font_scheme = El::new("a:fontScheme")
        .attr("name", "presentlib")
        .child(font_group("a:majorFont", &theme.heading_font))
        .child(font_group("a:minorFont", &theme.body_font));
    let fmt_scheme = El::new("a:fmtScheme")
        .attr("name", "presentlib")
        .child(El::new("a:fillStyleLst").children(triple(placeholder_solid_fill)))
        .child(El::new("a:lnStyleLst").children([
            placeholder_line(9_525),
            placeholder_line(19_050),
            placeholder_line(25_400),
        ]))
        .child(El::new("a:effectStyleLst").children(triple(|| {
            El::new("a:effectStyle").child(El::new("a:effectLst"))
        })))
        .child(El::new("a:bgFillStyleLst").children(triple(placeholder_solid_fill)));
    El::new("a:theme")
        .attr("xmlns:a", NS_A)
        .attr("name", "presentlib")
        .child(
            El::new("a:themeElements")
                .child(clr_scheme)
                .child(font_scheme)
                .child(fmt_scheme),
        )
        .to_document()
}

/// `<p:spTree>` with only the root group properties, followed by `shapes_xml`.
fn shape_tree(shapes_xml: &str) -> El {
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
        .raw(shapes_xml)
}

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

pub fn custom_slide_layout_xml(name: &str, bg_xml: &str, shapes_xml: &str) -> String {
    slide_layout_document("cust", name, bg_xml, shapes_xml)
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

/// Complete `<p:sld>` document for one slide.
pub fn slide_document_xml(
    name: Option<&str>,
    bg_xml: &str,
    shapes_xml: &str,
    transition_xml: &str,
    timing_xml: &str,
) -> String {
    root_with_office_namespaces("p:sld")
        .child(
            El::new("p:cSld")
                .attr_opt("name", name)
                .raw(bg_xml)
                .child(shape_tree(shapes_xml)),
        )
        .child(El::new("p:clrMapOvr").child(El::new("a:masterClrMapping")))
        .raw(transition_xml)
        .raw(timing_xml)
        .to_document()
}
