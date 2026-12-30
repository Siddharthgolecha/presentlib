//! Relationship parts and the presentation part they describe: root `.rels`, `presentation.xml`
//! and its `.rels` (masters, property parts, embedded fonts, slides, sections).

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{CustomShow, SlideSection, TemplatePackage};
use presentlib_layout::LoadedFont;
use presentlib_pptx_core::parts::section_guid;
use presentlib_xml::El;

use super::{FIRST_LAYOUT_ID, root_with_office_namespaces};

const NS_RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

pub(super) const REL_BASE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// PowerPoint 2010 extension namespace (section lists).
const NS_P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
/// Extension URI identifying custom shows inside `<p:extLst>`.
const CUSTOM_SHOW_EXTENSION_URI: &str = "{ECAAB8C8-7F5B-4A2A-8D4D-7E7D2F42A70A}";
/// Extension URI identifying the PowerPoint 2010 section list inside `<p:extLst>`.
const SECTION_EXTENSION_URI: &str = "{521415D9-36F7-43E2-AB2F-B90AF26B5E84}";
/// First slide id PowerPoint accepts is 256.
const FIRST_SLIDE_ID: usize = 256;
/// Standard notes page size (EMU), 7.5in x 10in portrait.
const NOTES_SIZE_EMU: (i64, i64) = (6_858_000, 9_144_000);

pub(super) fn relationship(id: impl std::fmt::Display, rel_type: String, target: String) -> El {
    El::new("Relationship")
        .attr("Id", id)
        .attr("Type", rel_type)
        .attr("Target", target)
}

pub(super) fn relationships_document(relationships: Vec<El>) -> String {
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

/// Hands out `rId1`, `rId2`, ... for the presentation part's relationships.
struct RidAllocator {
    next: usize,
}

impl RidAllocator {
    fn alloc(&mut self) -> String {
        let rid = format!("rId{}", self.next);
        self.next += 1;
        rid
    }
}

/// Embedded font family with the relationship ids of its regular/bold/italic/bold-italic faces.
type FontFamilySlots = (String, [Option<String>; 4]);

/// What `presentation.xml` and its relationships describe.
pub struct PresentationParams<'a> {
    pub slide_count: usize,
    pub first_slide_num: u16,
    pub width_pt: f32,
    pub height_pt: f32,
    pub sections: &'a [SlideSection],
    pub custom_shows: &'a [CustomShow],
    pub embeddable_fonts: &'a [&'a LoadedFont],
    pub template: Option<&'a TemplatePackage>,
}

pub fn presentation_bundle_xml(params: &PresentationParams<'_>) -> (String, String) {
    let PresentationParams {
        slide_count,
        first_slide_num,
        width_pt,
        height_pt,
        sections,
        custom_shows,
        embeddable_fonts,
        template,
    } = *params;
    let mut rids = RidAllocator { next: 1 };
    let mut rels: Vec<El> = Vec::new();

    let master_ids = master_relationships(template, &mut rids, &mut rels);
    property_relationships(&mut rids, &mut rels);
    let font_families = font_relationships(embeddable_fonts, &mut rids, &mut rels);
    let slide_ids = slide_relationships(slide_count, &mut rids, &mut rels);
    let slide_rids: Vec<String> = (0..slide_count)
        .map(|index| format!("rId{}", rids.next - slide_count + index))
        .collect();

    let mut pres = root_with_office_namespaces("p:presentation").attr("saveSubsetFonts", 1);
    if first_slide_num != 1 {
        pres = pres.attr("firstSlideNum", first_slide_num);
    }
    if !font_families.is_empty() {
        // PowerPoint loads embedded fonts only when the presentation says it carries them.
        pres = pres.attr("embedTrueTypeFonts", 1);
    }
    pres = pres
        .child(El::new("p:sldMasterIdLst").children(master_ids))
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
        );
    if !font_families.is_empty() {
        pres = pres.child(embedded_font_list(font_families));
    }
    // Schema order: after `p:embeddedFontLst`, before `p:extLst` (the sections).
    if let Some(style) = template.and_then(|tpl| tpl.default_text_style.as_deref()) {
        pres = pres.raw(style);
    }
    if !sections.is_empty() || !custom_shows.is_empty() {
        pres = pres.child(presentation_extensions(
            sections,
            custom_shows,
            slide_count,
            &slide_rids,
        ));
    }
    (pres.to_document(), relationships_document(rels))
}

/// PowerPoint rejects a master ID that also identifies a layout in any master.
/// The template's master parts are preserved, so allocate around their IDs.
fn template_layout_ids(template: &TemplatePackage) -> HashSet<u64> {
    use quick_xml::events::Event;

    let mut ids = HashSet::new();
    for entry in &template.preserved_entries {
        if !template.master_paths.contains(&entry.zip_path) {
            continue;
        }
        let mut reader = quick_xml::Reader::from_reader(entry.bytes.as_slice());
        while let Ok(event) = reader.read_event() {
            let element = match event {
                Event::Start(e) | Event::Empty(e) => e,
                Event::Eof => break,
                _ => continue,
            };
            if element.local_name().as_ref() != b"sldLayoutId" {
                continue;
            }
            if let Ok(Some(attr)) = element.try_get_attribute("id")
                && let Ok(value) = std::str::from_utf8(&attr.value)
                && let Ok(id) = value.parse::<u64>()
            {
                ids.insert(id);
            }
        }
    }
    ids
}

/// Slide-master relationships; returns the matching `<p:sldMasterId>` entries.
fn master_relationships(
    template: Option<&TemplatePackage>,
    rids: &mut RidAllocator,
    rels: &mut Vec<El>,
) -> Vec<El> {
    let master_targets: Vec<String> = match template {
        Some(tpl) if !tpl.master_paths.is_empty() => tpl
            .master_paths
            .iter()
            .map(|p| p.strip_prefix("ppt/").unwrap_or(p).to_string())
            .collect(),
        _ => vec!["slideMasters/slideMaster1.xml".to_string()],
    };
    // Master and layout ids share one id space. A template's masters keep their own
    // `<p:sldLayoutId>` values, so a master id must avoid all of them: a second master
    // numbered 2^31 + 1 would collide with the first master's first layout, and PowerPoint
    // would repair the file.
    let mut master_ids = Vec::new();
    let reserved = template.map(template_layout_ids).unwrap_or_default();
    let available = (FIRST_LAYOUT_ID..).filter(|id| !reserved.contains(id));
    for (target, id) in master_targets.into_iter().zip(available) {
        let rid = rids.alloc();
        rels.push(relationship(
            &rid,
            format!("{REL_BASE}/slideMaster"),
            target,
        ));
        master_ids.push(El::new("p:sldMasterId").attr("id", id).attr("r:id", rid));
    }
    master_ids
}

/// Relationships to the fixed presentation property parts.
fn property_relationships(rids: &mut RidAllocator, rels: &mut Vec<El>) {
    for (kind, target) in [
        ("presProps", "presProps.xml"),
        ("viewProps", "viewProps.xml"),
        ("tableStyles", "tableStyles.xml"),
    ] {
        rels.push(relationship(
            rids.alloc(),
            format!("{REL_BASE}/{kind}"),
            target.to_string(),
        ));
    }
}

/// Index of `font`'s face (regular, bold, italic, bold-italic) in a [`FontFamilySlots`] array.
fn font_face_slot(font: &LoadedFont) -> usize {
    match (font.weight.is_bold(), font.italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

/// One relationship per embedded font file, grouped by (case-insensitive) family.
fn font_relationships(
    embeddable_fonts: &[&LoadedFont],
    rids: &mut RidAllocator,
    rels: &mut Vec<El>,
) -> Vec<FontFamilySlots> {
    let mut font_families: Vec<FontFamilySlots> = Vec::new();
    let mut family_idx: HashMap<String, usize> = HashMap::new();
    for (font_number, font) in (1..).zip(embeddable_fonts) {
        let rid = rids.alloc();
        rels.push(relationship(
            &rid,
            format!("{REL_BASE}/font"),
            format!("fonts/font{font_number}.fntdata"),
        ));
        let key = font.family.to_ascii_lowercase();
        let entry_idx = *family_idx.entry(key).or_insert_with(|| {
            font_families.push((font.family.clone(), [None, None, None, None]));
            font_families.len() - 1
        });
        let face = &mut font_families[entry_idx].1[font_face_slot(font)];
        if face.is_none() {
            *face = Some(rid);
        }
    }
    font_families
}

/// Slide relationships; returns the matching `<p:sldId>` entries.
fn slide_relationships(slide_count: usize, rids: &mut RidAllocator, rels: &mut Vec<El>) -> Vec<El> {
    let mut slide_ids = Vec::with_capacity(slide_count);
    for i in 1..=slide_count {
        let rid = rids.alloc();
        rels.push(relationship(
            &rid,
            format!("{REL_BASE}/slide"),
            format!("slides/slide{i}.xml"),
        ));
        slide_ids.push(
            El::new("p:sldId")
                .attr("id", FIRST_SLIDE_ID - 1 + i)
                .attr("r:id", rid),
        );
    }
    slide_ids
}

fn embedded_font_list(font_families: Vec<FontFamilySlots>) -> El {
    let mut font_lst = El::new("p:embeddedFontLst");
    for (family, slots) in font_families {
        let mut ef = El::new("p:embeddedFont").child(El::new("p:font").attr("typeface", family));
        let tags = ["p:regular", "p:bold", "p:italic", "p:boldItalic"];
        for (tag, rid_opt) in tags.into_iter().zip(slots) {
            if let Some(rid) = rid_opt {
                ef = ef.child(El::new(tag).attr("r:id", rid));
            }
        }
        font_lst = font_lst.child(ef);
    }
    font_lst
}

/// PowerPoint 2010 sections and custom shows, wrapped in presentation extensions.
fn presentation_extensions(
    sections: &[SlideSection],
    custom_shows: &[CustomShow],
    slide_count: usize,
    slide_rids: &[String],
) -> El {
    let mut extensions = Vec::new();
    if !sections.is_empty() {
        extensions.push(
            El::new("p:ext")
                .attr("uri", SECTION_EXTENSION_URI)
                .child(section_list(sections, slide_count)),
        );
    }
    if !custom_shows.is_empty() {
        extensions.push(
            El::new("p:ext")
                .attr("uri", CUSTOM_SHOW_EXTENSION_URI)
                .child(custom_show_list(custom_shows, slide_count, slide_rids)),
        );
    }
    El::new("p:extLst").children(extensions)
}

/// PowerPoint 2010 section list.
fn section_list(sections: &[SlideSection], slide_count: usize) -> El {
    let mut sec_lst = El::new("p14:sectionLst").attr("xmlns:p14", NS_P14);
    let mut covered = 0;
    let mut next_default_id = sections.len() + 1;
    let mut ordered: Vec<_> = sections.iter().enumerate().collect();
    ordered.sort_by_key(|(_, section)| section.start_slide);
    for (i, sec) in ordered {
        let start = sec.start_slide.min(slide_count);
        let end = start.saturating_add(sec.slide_count).min(slide_count);
        if covered < start {
            sec_lst = sec_lst.child(section_node(
                "Default Section",
                next_default_id,
                covered..start,
            ));
            next_default_id += 1;
        }
        sec_lst = sec_lst.child(section_node(&sec.name, i + 1, start..end));
        covered = covered.max(end);
    }
    if covered < slide_count {
        sec_lst = sec_lst.child(section_node(
            "Default Section",
            next_default_id,
            covered..slide_count,
        ));
    }
    sec_lst
}

fn section_node(name: &str, number: usize, slides: Range<usize>) -> El {
    El::new("p14:section")
        .attr("name", name)
        .attr("id", section_guid(number))
        .child(
            El::new("p14:sldIdLst").children(
                slides.map(|index| El::new("p14:sldId").attr("id", FIRST_SLIDE_ID + index)),
            ),
        )
}

fn custom_show_list(shows: &[CustomShow], slide_count: usize, slide_rids: &[String]) -> El {
    El::new("p14:custShowLst")
        .attr("xmlns:p14", NS_P14)
        .children(shows.iter().enumerate().map(|(index, show)| {
            El::new("p14:custShow")
                .attr("name", &show.name)
                .attr("id", index + 1)
                .child(
                    El::new("p14:sldLst").children(
                        show.slides
                            .iter()
                            .filter(|&&slide_index| slide_index < slide_count)
                            .map(|&slide_index| {
                                El::new("p14:sld").attr("r:id", &slide_rids[slide_index])
                            }),
                    ),
                )
        }))
}
