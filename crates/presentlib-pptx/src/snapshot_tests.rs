//! Snapshot test for the static OOXML part builders in `ooxml.rs`.
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-pptx`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;
use std::io::{Cursor, Write as _};

use presentlib_ir::{DeckMetadata, SlideSection, TemplatePackage, Theme, Weight};
use presentlib_layout::LoadedFont;

use crate::ooxml;

const TEMPLATE_PARTS: [(&str, &str); 4] = [
    (
        "ppt/presentation.xml",
        r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:sldSz cx="9144000" cy="6858000"/></p:presentation>"#,
    ),
    (
        "ppt/_rels/presentation.xml.rels",
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster2.xml"/></Relationships>"#,
    ),
    ("ppt/slideMasters/slideMaster1.xml", "<m1/>"),
    ("ppt/slideMasters/slideMaster2.xml", "<m2/>"),
];

fn template_with_masters() -> TemplatePackage {
    let mut zw = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut all: Vec<(&str, &str)> = TEMPLATE_PARTS.to_vec();
    all.push((
        "[Content_Types].xml",
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="png" ContentType="image/png"/><Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/><Override PartName="/ppt/slideMasters/slideMaster2.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/></Types>"#,
    ));
    for (path, body) in all {
        zw.start_file(path, opts).unwrap();
        zw.write_all(body.as_bytes()).unwrap();
    }
    presentlib_parse::parse_template(&zw.finish().unwrap().into_inner()).unwrap()
}

/// FNV-1a 64-bit, so large combinatorial snapshots stay small and reviewable.
fn digest(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in text.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("len={} hash={hash:016x}", text.len())
}

fn font(family: &str, weight: Weight, italic: bool, embed: bool) -> LoadedFont {
    LoadedFont {
        family: family.into(),
        weight,
        italic,
        embed,
        ext: "ttf".into(),
        bytes: vec![0, 1, 2, 3],
    }
}

fn section(name: &str, start_slide: usize, slide_count: usize) -> SlideSection {
    SlideSection {
        name: name.into(),
        start_slide,
        slide_count,
    }
}

#[test]
fn content_types_xml_is_stable() {
    let template = template_with_masters();
    let exts: Vec<String> = ["png", "JPG", "jpeg", "png", "svg", "mp4", "wav"]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    let mut log = String::new();
    for slides in [0, 1, 4] {
        for layouts in [1, 3] {
            for charts in [0, 2] {
                for diagrams in [0, 1] {
                    for notes in [&[][..], &[1, 3][..]] {
                        for image_exts in [&[][..], &exts[..]] {
                            for has_fonts in [false, true] {
                                for tpl in [None, Some(&template)] {
                                    let xml =
                                        ooxml::content_types_xml(&ooxml::ContentTypesParams {
                                            slide_count: slides,
                                            layout_count: layouts,
                                            chart_count: charts,
                                            chartex_indices: &[],
                                            chart_drawing_indices: &[],
                                            diagram_count: diagrams,
                                            note_slide_nums: notes,
                                            image_exts,
                                            has_fonts,
                                            template: tpl,
                                        });
                                    writeln!(
                                        log,
                                        "{slides} {layouts} {charts} {diagrams} {notes:?} exts={} fonts={has_fonts} tpl={}: {}",
                                        image_exts.len(),
                                        tpl.is_some(),
                                        digest(&xml)
                                    )
                                    .unwrap();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let sample = ooxml::content_types_xml(&ooxml::ContentTypesParams {
        slide_count: 2,
        layout_count: 2,
        chart_count: 1,
        chartex_indices: &[],
        chart_drawing_indices: &[],
        diagram_count: 1,
        note_slide_nums: &[1],
        image_exts: &exts,
        has_fonts: true,
        template: Some(&template),
    });
    writeln!(
        log,
        "sample (with template, fonts, diagram, chart, notes):\n{sample}"
    )
    .unwrap();
    snapshot::assert_snapshot("ooxml_content_types", &log);
}

#[test]
fn presentation_bundle_xml_is_stable() {
    let template = template_with_masters();
    let regular = font("Brand Sans", Weight::Regular, false, true);
    let bold = font("Brand Sans", Weight::Bold, false, true);
    let italic = font("Brand Sans", Weight::Regular, true, true);
    let bold_italic = font("Brand Sans", Weight::Bold, true, true);
    let other = font("Other", Weight::Regular, false, true);
    let preview = font("Preview Only", Weight::Regular, false, false);
    let font_sets: [Vec<&LoadedFont>; 4] = [
        vec![],
        vec![&regular],
        vec![&regular, &bold, &italic, &bold_italic, &other],
        vec![&preview, &other, &bold],
    ];
    let section_sets = [
        vec![],
        vec![section("Intro", 0, 2), section("Body <&> more", 2, 3)],
        vec![section("Out of range", 9, 4), section("Overlap", 0, 99)],
    ];
    let custom_shows = [presentlib_ir::CustomShow {
        name: "Executive".into(),
        slides: vec![1, 0],
    }];
    let mut log = String::new();
    for slides in [0, 1, 5] {
        for (w, h) in [(960.0, 540.0), (720.0, 540.0)] {
            for sections in &section_sets {
                for fonts in &font_sets {
                    for tpl in [None, Some(&template)] {
                        let (pres, rels) =
                            ooxml::presentation_bundle_xml(&ooxml::PresentationParams {
                                slide_count: slides,
                                first_slide_num: 1,
                                width_pt: w,
                                height_pt: h,
                                sections,
                                custom_shows: if slides == 2 { &custom_shows } else { &[] },
                                embeddable_fonts: fonts,
                                template: tpl,
                            });
                        writeln!(
                            log,
                            "{slides} {w}x{h} sections={} fonts={} tpl={}: pres {} | rels {}",
                            sections.len(),
                            fonts.len(),
                            tpl.is_some(),
                            digest(&pres),
                            digest(&rels)
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
    let (pres, rels) = ooxml::presentation_bundle_xml(&ooxml::PresentationParams {
        slide_count: 2,
        first_slide_num: 1,
        width_pt: 960.0,
        height_pt: 540.0,
        sections: &section_sets[1],
        custom_shows: &custom_shows,
        embeddable_fonts: &font_sets[2],
        template: Some(&template),
    });
    writeln!(log, "sample presentation:\n{pres}\nsample rels:\n{rels}").unwrap();
    snapshot::assert_snapshot("ooxml_presentation_bundle", &log);
}

#[test]
fn static_parts_are_stable() {
    let mut log = String::new();
    let full = DeckMetadata {
        start_slide_number: None,
        author: Some("Alice & Bob".into()),
        subject: Some("Q4 <Plan>".into()),
        company: Some("Acme Corp".into()),
        description: Some("Quarterly review".into()),
        keywords: Some("q4,finance".into()),
    };
    for (label, meta) in [("full", full), ("empty", DeckMetadata::default())] {
        writeln!(
            log,
            "core {label}\n{}",
            ooxml::core_props_xml("T & Title", &meta)
        )
        .unwrap();
        writeln!(log, "app {label}\n{}", ooxml::app_props_xml(7, &meta)).unwrap();
    }
    for theme in [Theme::default_theme(), Theme::dark(), Theme::plex()] {
        writeln!(log, "theme {}\n{}", theme.name, ooxml::theme_xml(&theme)).unwrap();
    }
    for layouts in [1, 2, 5] {
        writeln!(
            log,
            "master {layouts}\n{}",
            ooxml::slide_master_xml_with_layouts(layouts)
        )
        .unwrap();
        writeln!(
            log,
            "master rels {layouts}\n{}",
            ooxml::slide_master_rels_xml_with_layouts(layouts)
        )
        .unwrap();
    }
    writeln!(log, "root rels\n{}", ooxml::root_rels_xml()).unwrap();
    writeln!(log, "pres props\n{}", ooxml::pres_props_xml(false, false)).unwrap();
    writeln!(log, "view props\n{}", ooxml::view_props_xml()).unwrap();
    writeln!(log, "table styles\n{}", ooxml::table_styles_xml()).unwrap();
    writeln!(log, "layout\n{}", ooxml::slide_layout_xml()).unwrap();
    writeln!(log, "layout rels\n{}", ooxml::slide_layout_rels_xml()).unwrap();
    writeln!(
        log,
        "custom layout\n{}",
        ooxml::custom_slide_layout_xml("Title & Body", "cust", "<bg/>", "<shapes/>")
    )
    .unwrap();
    writeln!(log, "notes\n{}", ooxml::notes_slide_xml("<tx/>")).unwrap();
    writeln!(
        log,
        "slide\n{}",
        ooxml::slide_document_xml(
            Some("S & 1"),
            false,
            "<bg/>",
            "<sp/>",
            "<tr/>",
            "<tm/>",
            None
        )
    )
    .unwrap();
    writeln!(
        log,
        "slide unnamed\n{}",
        ooxml::slide_document_xml(None, false, "", "", "", "", None)
    )
    .unwrap();
    snapshot::assert_snapshot("ooxml_static_parts", &log);
}

#[test]
fn custom_show_list_precedes_inherited_default_text_style() {
    let mut template = template_with_masters();
    template.default_text_style = Some("<p:defaultTextStyle/>".into());
    let regular = font("Example", Weight::Regular, false, true);
    let (pres, _) = ooxml::presentation_bundle_xml(&ooxml::PresentationParams {
        slide_count: 1,
        first_slide_num: 1,
        width_pt: 960.0,
        height_pt: 540.0,
        sections: &[section("Intro", 0, 1)],
        custom_shows: &[presentlib_ir::CustomShow {
            name: "Executive".into(),
            slides: vec![0],
        }],
        embeddable_fonts: &[&regular],
        template: Some(&template),
    });
    let positions = [
        "<p:embeddedFontLst",
        "<p:custShowLst",
        "<p:defaultTextStyle",
        "<p:extLst",
    ]
    .map(|tag| {
        pres.find(tag)
            .unwrap_or_else(|| panic!("missing {tag}: {pres}"))
    });
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{pres}");
}

#[test]
fn inherited_layout_ids_are_reserved_across_masters() {
    let mut template = template_with_masters();
    for entry in &mut template.preserved_entries {
        if entry.zip_path.ends_with("slideMaster1.xml") {
            entry.bytes = br#"<p:sldMaster xmlns:p="urn:test"><p:sldLayoutId id="2147483648"/></p:sldMaster>"#.to_vec();
        }
        if entry.zip_path.ends_with("slideMaster2.xml") {
            entry.bytes = br#"<p:sldMaster xmlns:p="urn:test"><p:sldLayoutId id="2147483650"></p:sldLayoutId></p:sldMaster>"#.to_vec();
        }
    }
    let (pres, _) = ooxml::presentation_bundle_xml(&ooxml::PresentationParams {
        slide_count: 1,
        first_slide_num: 1,
        width_pt: 960.0,
        height_pt: 540.0,
        sections: &[],
        custom_shows: &[],
        embeddable_fonts: &[],
        template: Some(&template),
    });
    assert!(pres.contains(r#"<p:sldMasterId id="2147483649""#));
    assert!(pres.contains(r#"<p:sldMasterId id="2147483651""#));
}
