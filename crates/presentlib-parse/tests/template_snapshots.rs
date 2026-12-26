//! Snapshot test for `parse_template`: theme, size, masters, layouts, placeholder
//! geometry (own, inherited from the master, missing) and transitively preserved parts.
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-parse --test template_snapshots`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use presentlib_parse::parse_template;

const NS: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
                  xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn rels(items: &[(&str, &str, bool)]) -> String {
    let mut s = String::from(
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
    );
    for (i, (kind, target, external)) in items.iter().enumerate() {
        let mode = if *external {
            " TargetMode=\"External\""
        } else {
            ""
        };
        write!(
            s,
            "<Relationship Id=\"rId{i}\" Type=\"{REL}/{kind}\" Target=\"{target}\"{mode}/>"
        )
        .unwrap();
    }
    s.push_str("</Relationships>");
    s
}

fn shape(ph: &str, geometry: Option<(i64, i64, i64, i64)>) -> String {
    let xfrm = geometry.map_or(String::new(), |(x, y, w, h)| {
        format!("<a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm>")
    });
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"S\"/><p:nvPr>{ph}</p:nvPr></p:nvSpPr><p:spPr>{xfrm}</p:spPr></p:sp>"
    )
}

fn slide_part(root: &str, name: Option<&str>, shapes: &str) -> String {
    let name = name.map_or(String::new(), |n| format!(" name=\"{n}\""));
    format!("<p:{root} {NS}><p:cSld{name}><p:spTree>{shapes}</p:spTree></p:cSld></p:{root}>")
}

fn theme(accent1: &str, major: &str, minor: &str) -> String {
    format!(
        "<a:theme {NS}><a:themeElements><a:clrScheme name=\"T\">\
         <a:dk1><a:sysClr val=\"windowText\" lastClr=\"000000\"/></a:dk1>\
         <a:lt1><a:srgbClr val=\"FAFAFA\"/></a:lt1>\
         <a:dk2><a:srgbClr val=\"444444\"/></a:dk2>\
         <a:lt2><a:srgbClr val=\"EEEEEE\"/></a:lt2>\
         <a:accent1><a:srgbClr val=\"{accent1}\"/></a:accent1>\
         <a:accent2><a:srgbClr val=\"654321\"/></a:accent2>\
         </a:clrScheme><a:fontScheme name=\"T\">\
         <a:majorFont><a:latin typeface=\"{major}\"/></a:majorFont>\
         <a:minorFont><a:latin typeface=\"{minor}\"/></a:minorFont>\
         </a:fontScheme></a:themeElements></a:theme>"
    )
}

fn zip(parts: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (path, body) in parts {
        zw.start_file(*path, opts).unwrap();
        zw.write_all(body).unwrap();
    }
    zw.finish().unwrap().into_inner()
}

fn text(s: impl Into<String>) -> Vec<u8> {
    s.into().into_bytes()
}

/// Master with a title, an indexed body and a non-placeholder shape, all with geometry.
fn master_part() -> String {
    let shapes = format!(
        "{}{}{}",
        shape(
            "<p:ph type=\"title\"/>",
            Some((914_400, 457_200, 7_315_200, 914_400))
        ),
        shape(
            "<p:ph type=\"body\" idx=\"1\"/>",
            Some((914_400, 1_828_800, 7_315_200, 3_657_600))
        ),
        shape("", Some((1, 2, 3, 4))),
    );
    slide_part("sldMaster", None, &shapes)
}

/// Layouts 1, 2 and 10: placeholders inheriting geometry, with own geometry, and unnamed.
fn layout_parts() -> [String; 3] {
    let layout1 = format!(
        "{}{}{}",
        shape("<p:ph type=\"title\"/>", None),
        shape("<p:ph idx=\"1\"/>", None),
        shape("<p:ph type=\"dt\" idx=\"10\"/>", None),
    );
    let layout2 = format!(
        "{}{}",
        shape(
            "<p:ph type=\"ctrTitle\"/>",
            Some((12_700, 25_400, 127_000, 254_000))
        ),
        shape(
            "<p:ph type=\"subTitle\" idx=\"1\"/>",
            Some((0, 0, 6_350, 6_350))
        ),
    );
    let layout10 = shape(
        "<p:ph type=\"obj\"/>",
        Some((635_000, 635_000, 1_270_000, 1_270_000)),
    );
    [
        slide_part("sldLayout", Some("Title and Content"), &layout1),
        slide_part("sldLayout", Some("Title Slide"), &layout2),
        slide_part("sldLayout", None, &layout10),
    ]
}

/// Content types, presentation, theme and master parts of the full template.
fn core_parts() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "[Content_Types].xml",
            text(
                "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
                  <Default Extension=\"PNG\" ContentType=\"image/png\"/>\
                  <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
                  <Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"master\"/>\
                  <Override PartName=\"/ppt/slideLayouts/slideLayout2.xml\" ContentType=\"layout\"/>\
                  <Override PartName=\"/ppt/slides/slide1.xml\" ContentType=\"slide\"/>\
                  </Types>",
            ),
        ),
        (
            "ppt/presentation.xml",
            text(format!(
                "<p:presentation {NS}><p:sldSz cx=\"9144000\" cy=\"6858000\"/></p:presentation>"
            )),
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            text(rels(&[
                ("slideMaster", "slideMasters/slideMaster1.xml", false),
                ("slideMaster", "https://example.com/m.xml", true),
                ("theme", "theme/theme1.xml", false),
            ])),
        ),
        (
            "ppt/theme/theme1.xml",
            text(theme("123456", "Georgia", "Verdana")),
        ),
        (
            "ppt/theme/theme2.xml",
            text(theme("FFFFFF", "Other", "Other")),
        ),
        ("ppt/slideMasters/slideMaster1.xml", text(master_part())),
        (
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            text(rels(&[
                ("theme", "../theme/theme1.xml", false),
                ("image", "../media/image3.PNG", false),
                ("image", "../media/missing.png", false),
                ("hyperlink", "https://example.com", true),
            ])),
        ),
    ]
}

/// Layout, media and leftover parts of the full template.
fn layout_and_media_parts() -> Vec<(&'static str, Vec<u8>)> {
    let [layout1, layout2, layout10] = layout_parts();
    vec![
        ("ppt/slideLayouts/slideLayout1.xml", text(layout1)),
        ("ppt/slideLayouts/slideLayout2.xml", text(layout2)),
        ("ppt/slideLayouts/slideLayout10.xml", text(layout10)),
        (
            "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
            text(rels(&[("image", "../media/image12.png", false)])),
        ),
        ("ppt/media/image3.PNG", vec![3; 4]),
        ("ppt/media/image12.png", vec![12; 5]),
        ("ppt/media/unused.png", vec![9; 2]),
        (
            "ppt/tableStyles.xml",
            text(format!("<a:tblStyleLst {NS}/>")),
        ),
        (
            "ppt/slides/slide1.xml",
            text(slide_part(
                "sld",
                None,
                "<p:sp><p:nvSpPr><p:cNvPr id=\"1\" name=\"Title\"/><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>30/42pt headline, 2 lines maximum, sentence case</a:t></a:r></a:p></p:txBody></p:sp>",
            )),
        ),
    ]
}

fn full_template() -> Vec<u8> {
    let mut parts = core_parts();
    parts.extend(layout_and_media_parts());
    zip(&parts)
}

fn minimal_template() -> Vec<u8> {
    zip(&[(
        "ppt/slideMasters/slideMaster1.xml",
        text(slide_part(
            "sldMaster",
            None,
            &shape(
                "<p:ph type=\"title\"/>",
                Some((635_000, 0, 635_000, 635_000)),
            ),
        )),
    )])
}

fn degenerate_templates() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("empty zip", zip(&[])),
        (
            "bad size and non-utf8 theme",
            zip(&[
                (
                    "ppt/presentation.xml",
                    text("<p:presentation><p:sldSz cx=\"x\" cy=\"1\"/></p:presentation>"),
                ),
                ("ppt/theme/theme1.xml", vec![0xff, 0xfe, 0x00]),
                ("ppt/slideLayouts/slideLayout1.xml", vec![0xc3, 0x28]),
            ]),
        ),
        (
            "nested shapes and unbalanced xml",
            zip(&[(
                "ppt/slideLayouts/slideLayout1.xml",
                text(format!(
                    "<p:sldLayout {NS}><p:cSld><p:spTree>\
                     <p:sp><p:nvPr><p:ph type=\"a\"/></p:nvPr><p:spPr><a:xfrm><a:off x=\"1\" y=\"1\"/><a:ext cx=\"1\" cy=\"1\"/></a:xfrm></p:spPr>\
                     <p:sp><p:nvPr><p:ph type=\"inner\"/></p:nvPr></p:sp></p:sp>\
                     <p:sp><p:nvPr><p:ph type=\"b\"/></p:nvPr><p:spPr><a:off x=\"q\" y=\"1\"/></p:spPr></p:sp></p:spTree>"
                )),
            )]),
        ),
    ]
}

fn dump(label: &str, bytes: &[u8], log: &mut String) {
    writeln!(log, "=== {label}").unwrap();
    match parse_template(bytes) {
        Err(e) => writeln!(log, "ERR {e:?}").unwrap(),
        Ok(p) => {
            let mut colors: Vec<_> = p.theme_colors.iter().collect();
            colors.sort_by(|a, b| a.0.cmp(b.0));
            writeln!(log, "colors {colors:?}").unwrap();
            writeln!(log, "fonts {:?} {:?}", p.heading_font, p.body_font).unwrap();
            writeln!(log, "size {} x {}", p.width_pt, p.height_pt).unwrap();
            writeln!(log, "masters {:?}", p.master_paths).unwrap();
            for l in &p.layouts {
                writeln!(log, "layout {} #{} {}", l.name, l.layout_num, l.zip_path).unwrap();
                for ph in &l.placeholders {
                    writeln!(log, "  {ph:?}").unwrap();
                }
            }
            for sample in &p.samples {
                writeln!(
                    log,
                    "sample {} {:?} shapes={} guidance={:?}",
                    sample.number,
                    sample.title,
                    sample.text.len(),
                    sample.guidance
                )
                .unwrap();
            }
            for e in &p.preserved_entries {
                writeln!(log, "keep {} {:?}", e.zip_path, e.bytes.len()).unwrap();
            }
            writeln!(log, "defaults {:?}", p.extra_default_types).unwrap();
            writeln!(log, "overrides {:?}", p.extra_override_types).unwrap();
            writeln!(log, "max media {}", p.max_media_index).unwrap();
        }
    }
}

#[test]
fn template_packages_load_the_same_way() {
    let mut log = String::new();
    dump("full", &full_template(), &mut log);
    dump("master only", &minimal_template(), &mut log);
    for (label, bytes) in degenerate_templates() {
        dump(label, &bytes, &mut log);
    }
    dump("not a zip", b"not a zip", &mut log);
    snapshot::assert_snapshot("template_package", &log);

    let found = parse_template(&full_template()).unwrap();
    assert_eq!(
        found.find_layout("title slide").map(|l| l.layout_num),
        Some(2)
    );
    assert!(
        found
            .find_placeholder(Some("Title Slide"), "title")
            .is_some()
    );
}

#[test]
fn template_layout_match_trims_the_name_from_the_package() {
    let mut parts = layout_and_media_parts();
    let (_, layout) = parts
        .iter_mut()
        .find(|(path, _)| *path == "ppt/slideLayouts/slideLayout2.xml")
        .unwrap();
    let xml = std::str::from_utf8(layout).unwrap();
    *layout = xml
        .replace("Title Slide", "Cover, imagery, half ")
        .into_bytes();
    let mut package = core_parts();
    package.extend(parts);
    let template = parse_template(&zip(&package)).unwrap();
    let requested = "Cover, imagery, half";
    let layout = template.find_layout(requested).unwrap();
    assert_eq!(layout.name, "Cover, imagery, half ");
    assert_eq!(layout.layout_num, 2);
    assert_eq!(
        template
            .resolve_slide_layout(Some(requested))
            .unwrap()
            .layout_num,
        2
    );
}

#[test]
fn template_rejects_external_resources_in_preserved_parts() {
    let mut parts = core_parts();
    let (_, relationships) = parts
        .iter_mut()
        .find(|(path, _)| *path == "ppt/slideMasters/_rels/slideMaster1.xml.rels")
        .unwrap();
    *relationships = text(rels(&[(
        "image",
        "https://example.invalid/asset.png",
        true,
    )]));
    assert!(matches!(
        parse_template(&zip(&parts)),
        Err(presentlib_parse::TemplateError::Xml { .. })
    ));
}
