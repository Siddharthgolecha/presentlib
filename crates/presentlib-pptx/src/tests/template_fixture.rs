//! A minimal corporate-template `.pptx` used by the template-related tests.

use std::io::{Cursor, Write};

const TEMPLATE_CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
              <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
              <Default Extension="xml" ContentType="application/xml"/>
              <Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
              <Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
              <Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
              <Override PartName="/ppt/slideLayouts/slideLayout2.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
              <Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
            </Types>"#;

const TEMPLATE_PRESENTATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
              <p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>
              <p:sldSz cx="12192000" cy="6858000"/>
            </p:presentation>"#;

const TEMPLATE_PRESENTATION_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
            </Relationships>"#;

const TEMPLATE_THEME: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Corp">
              <a:themeElements>
                <a:clrScheme name="Corp">
                  <a:dk1><a:srgbClr val="111111"/></a:dk1>
                  <a:lt1><a:srgbClr val="FAFAFA"/></a:lt1>
                  <a:dk2><a:srgbClr val="444444"/></a:dk2>
                  <a:lt2><a:srgbClr val="EEEEEE"/></a:lt2>
                  <a:accent1><a:srgbClr val="123456"/></a:accent1>
                  <a:accent2><a:srgbClr val="654321"/></a:accent2>
                  <a:accent3><a:srgbClr val="008888"/></a:accent3>
                  <a:accent4><a:srgbClr val="001144"/></a:accent4>
                  <a:accent5><a:srgbClr val="CC0000"/></a:accent5>
                  <a:accent6><a:srgbClr val="FF8800"/></a:accent6>
                  <a:hlink><a:srgbClr val="123456"/></a:hlink>
                  <a:folHlink><a:srgbClr val="654321"/></a:folHlink>
                </a:clrScheme>
                <a:fontScheme name="Corp">
                  <a:majorFont><a:latin typeface="Georgia"/></a:majorFont>
                  <a:minorFont><a:latin typeface="Verdana"/></a:minorFont>
                </a:fontScheme>
                <a:fmtScheme name="Corp"/>
              </a:themeElements>
            </a:theme>"#;

const TEMPLATE_SLIDE_MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:spTree></p:cSld>
              <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/><p:sldLayoutId id="2147483650" r:id="rId3"/></p:sldLayoutIdLst>
            </p:sldMaster>"#;

const TEMPLATE_SLIDE_MASTER_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
              <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
              <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout2.xml"/>
            </Relationships>"#;

const TEMPLATE_SLIDE_LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld name="Title Slide">
                <p:spTree>
                  <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
                  <p:grpSpPr/>
                  <p:sp>
                    <p:nvSpPr><p:cNvPr id="2" name="Title 1"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
                    <p:spPr><a:xfrm><a:off x="914400" y="457200"/><a:ext cx="7315200" cy="914400"/></a:xfrm></p:spPr>
                  </p:sp>
                </p:spTree>
              </p:cSld>
            </p:sldLayout>"#;

const TEMPLATE_SLIDE_LAYOUT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
              <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
            </Relationships>"#;

/// A minimal template .pptx with custom accent1 (#123456) and a "Title Slide" layout
/// containing a title placeholder at (72pt, 36pt, 576pt x 72pt).
pub(super) fn corporate_template_bytes() -> Vec<u8> {
    corporate_template_bytes_with_slots(&[])
}

pub(super) fn corporate_template_bytes_with_slots(slots: &[&str]) -> Vec<u8> {
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let content_layout = TEMPLATE_SLIDE_LAYOUT
        .replace("Title Slide", "Title and Content")
        .replace(
            r#"<p:ph type="title"/>"#,
            r#"<p:ph type="title" idx="42"/>"#,
        );
    let mut extra = String::new();
    for (index, slot) in slots.iter().enumerate() {
        use std::fmt::Write as _;
        let id = index + 3;
        let x = 914_400 + index * 2_286_000;
        write!(
            extra,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{slot}"/>
            <p:cNvSpPr/><p:nvPr><p:ph type="{slot}" idx="{id}"/></p:nvPr></p:nvSpPr>
            <p:spPr><a:xfrm><a:off x="{x}" y="1828800"/><a:ext cx="1828800" cy="914400"/>
            </a:xfrm></p:spPr></p:sp>"#
        )
        .unwrap();
    }
    let content_layout = content_layout.replace("</p:spTree>", &format!("{extra}</p:spTree>"));
    let parts = [
        ("[Content_Types].xml", TEMPLATE_CONTENT_TYPES),
        ("ppt/presentation.xml", TEMPLATE_PRESENTATION),
        (
            "ppt/_rels/presentation.xml.rels",
            TEMPLATE_PRESENTATION_RELS,
        ),
        ("ppt/theme/theme1.xml", TEMPLATE_THEME),
        ("ppt/slideMasters/slideMaster1.xml", TEMPLATE_SLIDE_MASTER),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            TEMPLATE_SLIDE_MASTER_RELS,
        ),
        ("ppt/slideLayouts/slideLayout1.xml", TEMPLATE_SLIDE_LAYOUT),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            TEMPLATE_SLIDE_LAYOUT_RELS,
        ),
        ("ppt/slideLayouts/slideLayout2.xml", &content_layout),
        (
            "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
            TEMPLATE_SLIDE_LAYOUT_RELS,
        ),
    ];
    for (path, body) in parts {
        zw.start_file(path, opts).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    zw.finish().unwrap().into_inner()
}
