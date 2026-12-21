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

const STYLED_MASTER: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld><p:spTree>
                <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
                <p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr>
                  <p:spPr><a:xfrm><a:off x="457200" y="457200"/><a:ext cx="11277600" cy="762000"/></a:xfrm></p:spPr>
                  <p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0" anchor="b"/><a:lstStyle/><a:p/></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="3" name="Body"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
                  <p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="11277600" cy="4114800"/></a:xfrm></p:spPr></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="4" name="Footer"/><p:cNvSpPr/><p:nvPr><p:ph type="ftr" sz="quarter" idx="3"/></p:nvPr></p:nvSpPr>
                  <p:spPr><a:xfrm><a:off x="457200" y="6248400"/><a:ext cx="4572000" cy="304800"/></a:xfrm></p:spPr>
                  <p:txBody><a:bodyPr anchor="ctr"/><a:lstStyle><a:lvl1pPr algn="l"><a:defRPr sz="1000"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>
                  <a:p><a:r><a:rPr lang="en-US"/><a:t>Master footer</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="5" name="Slide Number"/><p:cNvSpPr/><p:nvPr><p:ph type="sldNum" sz="quarter" idx="2"/></p:nvPr></p:nvSpPr>
                  <p:spPr><a:xfrm><a:off x="10820400" y="6248400"/><a:ext cx="914400" cy="304800"/></a:xfrm></p:spPr>
                  <p:txBody><a:bodyPr/><a:lstStyle><a:lvl1pPr algn="r"/></a:lstStyle><a:p><a:fld id="{1}" type="slidenum"><a:t>&#8249;#&#8250;</a:t></a:fld></a:p></p:txBody></p:sp>
              </p:spTree></p:cSld>
              <p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
              <p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
              <p:txStyles>
                <p:titleStyle><a:lvl1pPr algn="l"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:defRPr sz="4400" b="0"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr></p:titleStyle>
                <p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:bodyStyle>
                <p:otherStyle><a:lvl1pPr><a:defRPr sz="1200"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:otherStyle>
              </p:txStyles>
            </p:sldMaster>"#;

const STYLED_LAYOUT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
              <p:cSld name="Content"><p:spTree>
                <p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
                <p:sp><p:nvSpPr><p:cNvPr id="2" name="Title"/><p:cNvSpPr/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:spPr/>
                  <p:txBody><a:bodyPr/><a:lstStyle><a:lvl1pPr><a:defRPr sz="2800"/></a:lvl1pPr></a:lstStyle><a:p><a:r><a:t>Click to edit</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="3" name="Text"/><p:cNvSpPr/><p:nvPr><p:ph type="body" sz="quarter" idx="13"/></p:nvPr></p:nvSpPr>
                  <p:spPr><a:xfrm><a:off x="457200" y="1371600"/><a:ext cx="5486400" cy="2743200"/></a:xfrm></p:spPr></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="4" name="Footer"/><p:cNvSpPr/><p:nvPr><p:ph type="ftr" sz="quarter" idx="12"/></p:nvPr></p:nvSpPr><p:spPr/>
                  <p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang="en-US"/><a:t>Corp Confidential</a:t></a:r></a:p></p:txBody></p:sp>
                <p:sp><p:nvSpPr><p:cNvPr id="5" name="Slide Number"/><p:cNvSpPr/><p:nvPr><p:ph type="sldNum" sz="quarter" idx="4"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>
              </p:spTree></p:cSld>
            </p:sldLayout>"#;

/// A template whose master defines `txStyles`, a colour map and footer and slide-number
/// placeholders, with one "Content" layout: a title (28 pt over the master's 44 pt), a body
/// `idx="13"`, and footer (`idx="12"`, "Corp Confidential") and slide-number (`idx="4"`)
/// placeholders that take their frames from the master.
pub(super) fn styled_template_bytes() -> Vec<u8> {
    let content_types = TEMPLATE_CONTENT_TYPES.replace(
        r#"<Override PartName="/ppt/slideLayouts/slideLayout2.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>"#,
        "",
    );
    let master_rels = TEMPLATE_SLIDE_MASTER_RELS.replace(
        r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout2.xml"/>"#,
        "",
    );
    let parts = [
        ("[Content_Types].xml", content_types.as_str()),
        ("ppt/presentation.xml", TEMPLATE_PRESENTATION),
        (
            "ppt/_rels/presentation.xml.rels",
            TEMPLATE_PRESENTATION_RELS,
        ),
        ("ppt/theme/theme1.xml", TEMPLATE_THEME),
        ("ppt/slideMasters/slideMaster1.xml", STYLED_MASTER),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            master_rels.as_str(),
        ),
        ("ppt/slideLayouts/slideLayout1.xml", STYLED_LAYOUT),
        (
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            TEMPLATE_SLIDE_LAYOUT_RELS,
        ),
    ];
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (path, body) in parts {
        zw.start_file(path, opts).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    zw.finish().unwrap().into_inner()
}
