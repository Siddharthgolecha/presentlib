//! Static OOXML package parts for a valid, minimal PowerPoint (.pptx) archive.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Color, DeckMetadata, SlideSection, TemplatePackage, Theme};
use presentlib_layout::LoadedFont;
use presentlib_pptx_core::parts::section_guid;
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

/// PowerPoint 2010 extension namespace (section lists).
const NS_P14: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
/// Extension URI identifying the PowerPoint 2010 section list inside `<p:extLst>`.
const SECTION_EXTENSION_URI: &str = "{521415D9-36F7-43E2-AB2F-B90AF26B5E84}";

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
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

/// Accumulates `<Default>` and `<Override>` entries, skipping duplicates.
struct ContentTypes {
    entries: Vec<El>,
    seen_defaults: HashSet<String>,
    seen_overrides: HashSet<String>,
}

impl ContentTypes {
    fn new() -> Self {
        let mut types = Self {
            entries: Vec::new(),
            seen_defaults: HashSet::new(),
            seen_overrides: HashSet::new(),
        };
        types.add_default(
            "rels",
            "application/vnd.openxmlformats-package.relationships+xml",
        );
        types.add_default("xml", "application/xml");
        types.add_default(
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        );
        types
    }

    /// Register a file-extension default; extensions are case-insensitive and first one wins.
    fn add_default(&mut self, ext: &str, content_type: &str) {
        let lower = ext.to_ascii_lowercase();
        if self.seen_defaults.insert(lower.clone()) {
            self.entries
                .push(default_content_type(&lower, content_type));
        }
    }

    /// Register a per-part override; the first registration of a part wins.
    fn add_override(&mut self, part: String, content_type: String) {
        if self.seen_overrides.insert(part.clone()) {
            self.entries.push(override_content_type(part, content_type));
        }
    }

    fn into_document(self) -> String {
        El::new("Types")
            .attr("xmlns", NS_CONTENT_TYPES)
            .children(self.entries)
            .to_document()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ContentTypesParams<'a> {
    pub slide_count: usize,
    pub layout_count: usize,
    pub chart_count: usize,
    pub chartex_indices: &'a [usize],
    pub diagram_count: usize,
    pub note_slide_nums: &'a [usize],
    pub image_exts: &'a [String],
    pub has_fonts: bool,
    pub template: Option<&'a TemplatePackage>,
}

pub fn content_types_xml(params: &ContentTypesParams<'_>) -> String {
    let mut types = ContentTypes::new();
    add_default_types(
        &mut types,
        params.image_exts,
        params.has_fonts,
        params.template,
    );
    add_fixed_overrides(&mut types);
    match params.template {
        Some(tpl) => {
            for (part, ct) in &tpl.extra_override_types {
                types.add_override(part.clone(), ct.clone());
            }
        }
        None => add_builtin_master_overrides(&mut types, params.layout_count),
    }
    add_slide_overrides(&mut types, params.slide_count, params.note_slide_nums);
    add_chart_overrides(&mut types, params.chart_count, params.chartex_indices);
    for i in 1..=params.diagram_count {
        add_diagram_overrides(&mut types, i);
    }
    types.into_document()
}

/// Slide parts `1..=slide_count` plus the notes slides listed in `note_slide_nums`.
fn add_slide_overrides(types: &mut ContentTypes, slide_count: usize, note_slide_nums: &[usize]) {
    for i in 1..=slide_count {
        types.add_override(
            format!("/ppt/slides/slide{i}.xml"),
            format!("{CT_PRESENTATIONML}.slide+xml"),
        );
    }
    for &n in note_slide_nums {
        types.add_override(
            format!("/ppt/notesSlides/notesSlide{n}.xml"),
            format!("{CT_PRESENTATIONML}.notesSlide+xml"),
        );
    }
}

/// Chart parts `1..=chart_count`; those in `chartex_indices` are ChartEx charts.
fn add_chart_overrides(types: &mut ContentTypes, chart_count: usize, chartex_indices: &[usize]) {
    for i in 1..=chart_count {
        if chartex_indices.contains(&i) {
            add_chartex_overrides(types, i);
        } else {
            types.add_override(
                format!("/ppt/charts/chart{i}.xml"),
                format!("{CT_DRAWINGML}.chart+xml"),
            );
        }
    }
}

/// A ChartEx chart plus its style and colour-style parts.
fn add_chartex_overrides(types: &mut ContentTypes, i: usize) {
    types.add_override(
        format!("/ppt/charts/style{i}.xml"),
        "application/vnd.ms-office.chartstyle+xml".into(),
    );
    types.add_override(
        format!("/ppt/charts/colors{i}.xml"),
        "application/vnd.ms-office.chartcolorstyle+xml".into(),
    );
    types.add_override(
        format!("/ppt/charts/chartEx{i}.xml"),
        "application/vnd.ms-office.chartex+xml".into(),
    );
}

fn add_default_types(
    types: &mut ContentTypes,
    image_exts: &[String],
    has_fonts: bool,
    template: Option<&TemplatePackage>,
) {
    if has_fonts {
        types.add_default("fntdata", "application/x-fontdata");
    }
    for ext in image_exts {
        types.add_default(ext, image_content_type(&ext.to_ascii_lowercase()));
    }
    if let Some(tpl) = template {
        for (ext, ct) in &tpl.extra_default_types {
            types.add_default(ext, ct);
        }
    }
}

/// Parts present in every package, regardless of template.
fn add_fixed_overrides(types: &mut ContentTypes) {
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
            "/docProps/core.xml",
            "application/vnd.openxmlformats-package.core-properties+xml".to_string(),
        ),
        (
            "/docProps/app.xml",
            "application/vnd.openxmlformats-officedocument.extended-properties+xml".to_string(),
        ),
    ];
    for (part, ct) in fixed_parts {
        types.add_override(part.to_string(), ct);
    }
}

/// Master, theme and layouts generated by presentlib when no template is supplied.
fn add_builtin_master_overrides(types: &mut ContentTypes, layout_count: usize) {
    types.add_override(
        "/ppt/tableStyles.xml".to_string(),
        format!("{CT_PRESENTATIONML}.tableStyles+xml"),
    );
    types.add_override(
        "/ppt/slideMasters/slideMaster1.xml".to_string(),
        format!("{CT_PRESENTATIONML}.slideMaster+xml"),
    );
    types.add_override(
        "/ppt/theme/theme1.xml".to_string(),
        "application/vnd.openxmlformats-officedocument.theme+xml".to_string(),
    );
    for i in 1..=layout_count.max(1) {
        types.add_override(
            format!("/ppt/slideLayouts/slideLayout{i}.xml"),
            format!("{CT_PRESENTATIONML}.slideLayout+xml"),
        );
    }
}

/// The five parts that make up SmartArt diagram number `i`.
fn add_diagram_overrides(types: &mut ContentTypes, i: usize) {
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
        types.add_override(format!("/ppt/diagrams/{name}{i}.xml"), ct);
    }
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

pub fn presentation_bundle_xml(
    slide_count: usize,
    width_pt: f32,
    height_pt: f32,
    sections: &[SlideSection],
    embeddable_fonts: &[&LoadedFont],
    template: Option<&TemplatePackage>,
) -> (String, String) {
    let mut rids = RidAllocator { next: 1 };
    let mut rels: Vec<El> = Vec::new();

    let master_ids = master_relationships(template, &mut rids, &mut rels);
    property_relationships(&mut rids, &mut rels);
    let font_families = font_relationships(embeddable_fonts, &mut rids, &mut rels);
    let slide_ids = slide_relationships(slide_count, &mut rids, &mut rels);

    let mut pres = root_with_office_namespaces("p:presentation")
        .attr("saveSubsetFonts", 1)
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
    if !sections.is_empty() {
        pres = pres.child(section_extension(sections, slide_count));
    }
    (pres.to_document(), relationships_document(rels))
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
    let mut master_ids = Vec::new();
    for (idx, target) in master_targets.into_iter().enumerate() {
        let rid = rids.alloc();
        rels.push(relationship(
            &rid,
            format!("{REL_BASE}/slideMaster"),
            target,
        ));
        master_ids.push(
            El::new("p:sldMasterId")
                .attr("id", FIRST_LAYOUT_ID + idx as u64)
                .attr("r:id", rid),
        );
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

/// PowerPoint 2010 section list, wrapped in the presentation extension.
fn section_extension(sections: &[SlideSection], slide_count: usize) -> El {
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
    El::new("p:extLst").child(
        El::new("p:ext")
            .attr("uri", SECTION_EXTENSION_URI)
            .child(sec_lst),
    )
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

/// Widths (EMU) of the three format-scheme lines: 0.75pt, 1.5pt and 2pt.
const PLACEHOLDER_LINE_WIDTHS_EMU: [u32; 3] = [9_525, 19_050, 25_400];

/// Three identical children, as required by the format-scheme lists.
fn triple(make: impl Fn() -> El) -> Vec<El> {
    vec![make(), make(), make()]
}

const FALLBACK_SURFACE: Color = Color::rgb(244, 244, 244);
const FALLBACK_PURPLE: Color = Color::rgb(165, 110, 255);
const FALLBACK_TEAL: Color = Color::rgb(0, 157, 154);
const FALLBACK_NAVY: Color = Color::rgb(0, 45, 92);
const FALLBACK_RED: Color = Color::rgb(250, 77, 86);
const FALLBACK_NEUTRAL: Color = Color::rgb(220, 220, 220);

/// OOXML theme colour scheme slot mappings: (element tag, theme token key, fallback colour).
/// `a:hlink` and `a:folHlink` reuse the `primary` (accent1) and `purple` (accent2) slots.
const COLOR_SCHEME_SLOTS: [(&str, &str, Color); 12] = [
    ("a:dk1", "text", Color::DEFAULT_TEXT),
    ("a:lt1", "background", Color::WHITE),
    ("a:dk2", "muted", Color::DEFAULT_MUTED),
    ("a:lt2", "surface", FALLBACK_SURFACE),
    ("a:accent1", "primary", Color::DEFAULT_PRIMARY),
    ("a:accent2", "purple", FALLBACK_PURPLE),
    ("a:accent3", "teal", FALLBACK_TEAL),
    ("a:accent4", "navy", FALLBACK_NAVY),
    ("a:accent5", "red", FALLBACK_RED),
    ("a:accent6", "neutral", FALLBACK_NEUTRAL),
    ("a:hlink", "primary", Color::DEFAULT_PRIMARY),
    ("a:folHlink", "purple", FALLBACK_PURPLE),
];

pub fn theme_xml(theme: &Theme) -> String {
    let clr_scheme =
        El::new("a:clrScheme")
            .attr("name", "presentlib")
            .children(COLOR_SCHEME_SLOTS.iter().map(|&(tag, key, fallback)| {
                let hex = theme.resolve_color(key).unwrap_or(fallback).to_ooxml_hex();
                scheme_color(tag, hex)
            }));
    let font_scheme = El::new("a:fontScheme")
        .attr("name", "presentlib")
        .child(font_group("a:majorFont", &theme.heading_font))
        .child(font_group("a:minorFont", &theme.body_font));
    let fmt_scheme = El::new("a:fmtScheme")
        .attr("name", "presentlib")
        .child(El::new("a:fillStyleLst").children(triple(placeholder_solid_fill)))
        .child(El::new("a:lnStyleLst").children(PLACEHOLDER_LINE_WIDTHS_EMU.map(placeholder_line)))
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
        .child(master_color_mapping_override())
        .raw(transition_xml)
        .raw(timing_xml)
        .to_document()
}
