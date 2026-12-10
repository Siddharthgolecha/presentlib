//! Corporate `.pptx` / `.potx` template loading, theme/placeholder extraction, and ZIP passthrough.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{Cursor, Read};
use std::path::Path;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zip::ZipArchive;

use crate::theme::{Color, Theme};
use crate::units::EMU_PER_PT;

#[derive(Debug, Error)]
pub enum TemplateError {
    #[error("failed to read template '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("I/O error reading template archive: {0}")]
    ReadIo(#[from] std::io::Error),
    #[error("invalid template ZIP archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("invalid XML in template '{part}': {message}")]
    Xml { part: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplatePlaceholder {
    pub ph_type: Option<String>,
    pub ph_idx: Option<String>,
    pub x_pt: f32,
    pub y_pt: f32,
    pub width_pt: f32,
    pub height_pt: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateSlideLayout {
    pub name: String,
    pub zip_path: String,
    pub layout_num: usize,
    pub placeholders: Vec<TemplatePlaceholder>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateZipEntry {
    pub zip_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct TemplatePackage {
    pub theme_colors: HashMap<String, Color>,
    pub heading_font: Option<String>,
    pub body_font: Option<String>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub layouts: Vec<TemplateSlideLayout>,
    pub master_paths: Vec<String>,
    pub preserved_entries: Vec<TemplateZipEntry>,
    pub extra_default_types: Vec<(String, String)>,
    pub extra_override_types: Vec<(String, String)>,
    pub max_media_index: usize,
}

impl TemplatePackage {
    pub fn load(path: &Path) -> Result<Self, TemplateError> {
        let bytes = std::fs::read(path).map_err(|source| TemplateError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TemplateError> {
        let entries = read_archive_entries(bytes)?;

        let (width_pt, height_pt) = slide_size(&entries);
        let master_paths = find_master_paths(&entries);
        let (theme_colors, heading_font, body_font) = extract_theme(&entries);
        let master_phs = collect_master_placeholders(&entries, &master_paths);
        let layouts = parse_layouts(&entries, &master_phs);

        let keep = collect_preserved_parts(&entries);
        let (preserved_entries, max_media_index) = preserved_entries_of(&entries, &keep);

        // Extra [Content_Types].xml entries for preserved parts
        let (extra_default_types, extra_override_types) =
            entry_text(&entries, "[Content_Types].xml")
                .map(|xml| parse_content_types(xml, &keep))
                .unwrap_or_default();

        Ok(Self {
            theme_colors,
            heading_font,
            body_font,
            width_pt,
            height_pt,
            layouts,
            master_paths,
            preserved_entries,
            extra_default_types,
            extra_override_types,
            max_media_index,
        })
    }

    pub fn apply_to_theme(&self, theme: &mut Theme) {
        theme.apply_template_theme(
            &self.theme_colors,
            self.heading_font.as_deref(),
            self.body_font.as_deref(),
        );
    }

    pub fn find_layout(&self, name: &str) -> Option<&TemplateSlideLayout> {
        let needle = name.trim();
        if needle.is_empty() {
            return None;
        }
        self.layouts
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(needle))
            .or_else(|| {
                self.layouts.iter().find(|l| {
                    l.zip_path
                        .rsplit('/')
                        .next()
                        .and_then(|f| f.strip_suffix(".xml"))
                        .is_some_and(|stem| stem.eq_ignore_ascii_case(needle))
                })
            })
    }

    pub fn find_placeholder(
        &self,
        layout_name: Option<&str>,
        spec: &str,
    ) -> Option<&TemplatePlaceholder> {
        let layout = layout_name
            .and_then(|n| self.find_layout(n))
            .or_else(|| self.find_layout("Title and Content"))
            .or_else(|| self.layouts.first())?;
        match_placeholder_in_layout(layout, spec).or_else(|| {
            if layout_name.is_none() {
                self.layouts
                    .iter()
                    .find_map(|l| match_placeholder_in_layout(l, spec))
            } else {
                None
            }
        })
    }
}

/// Every non-directory ZIP entry, keyed by its normalised path.
type ZipEntries = HashMap<String, Vec<u8>>;

fn read_archive_entries(bytes: &[u8]) -> Result<ZipEntries, TemplateError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut entries = ZipEntries::new();
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let name = normalize_zip_path(f.name());
        let mut buf = Vec::with_capacity(f.size() as usize);
        f.read_to_end(&mut buf)?;
        entries.insert(name, buf);
    }
    Ok(entries)
}

/// The entry at `path` as UTF-8 text, if present and valid.
fn entry_text<'a>(entries: &'a ZipEntries, path: &str) -> Option<&'a str> {
    entries.get(path).and_then(|b| std::str::from_utf8(b).ok())
}

/// Presentation size in points, defaulting to 16:9 (960 x 540).
fn slide_size(entries: &ZipEntries) -> (f32, f32) {
    entry_text(entries, "ppt/presentation.xml")
        .and_then(|xml| parse_slide_size(xml).ok().flatten())
        .unwrap_or((960.0, 540.0))
}

/// Slide master parts listed by the presentation, or `slideMaster1.xml` when none are listed.
fn find_master_paths(entries: &ZipEntries) -> Vec<String> {
    let pres_rels = entry_text(entries, "ppt/_rels/presentation.xml.rels")
        .map(parse_rels)
        .unwrap_or_default();

    let mut master_paths: Vec<String> = pres_rels
        .iter()
        .filter(|r| r.rel_type.ends_with("/slideMaster") && !r.external)
        .map(|r| resolve_rel_target("ppt/presentation.xml", &r.target))
        .collect();
    if master_paths.is_empty() && entries.contains_key("ppt/slideMasters/slideMaster1.xml") {
        master_paths.push("ppt/slideMasters/slideMaster1.xml".to_string());
    }
    master_paths
}

/// Colours and fonts from `theme1.xml` (or the first `ppt/theme/theme*.xml`).
fn extract_theme(entries: &ZipEntries) -> (HashMap<String, Color>, Option<String>, Option<String>) {
    let theme_path = entries
        .keys()
        .filter(|k| k.starts_with("ppt/theme/") && k.ends_with(".xml") && !k.contains("_rels"))
        .min();
    theme_path
        .and_then(|p| entry_text(entries, p))
        .map(parse_theme_xml)
        .unwrap_or_default()
}

/// Placeholders declared on the masters; layouts fall back to these for missing geometry.
fn collect_master_placeholders(
    entries: &ZipEntries,
    master_paths: &[String],
) -> Vec<TemplatePlaceholder> {
    let mut master_phs = Vec::new();
    for mp in master_paths {
        if let Some(xml) = entry_text(entries, mp) {
            master_phs.extend(parse_placeholders(xml, &[]));
        }
    }
    master_phs
}

fn parse_layouts(
    entries: &ZipEntries,
    master_phs: &[TemplatePlaceholder],
) -> Vec<TemplateSlideLayout> {
    let mut layout_paths: Vec<String> = entries
        .keys()
        .filter(|k| {
            k.starts_with("ppt/slideLayouts/") && k.ends_with(".xml") && !k.contains("_rels")
        })
        .cloned()
        .collect();
    layout_paths.sort_by_key(|p| extract_trailing_num(p).unwrap_or(usize::MAX));

    let mut layouts = Vec::new();
    for (idx, lp) in layout_paths.iter().enumerate() {
        let layout_num = extract_trailing_num(lp).unwrap_or(idx + 1);
        let Some(xml) = entry_text(entries, lp) else {
            continue;
        };
        let name = parse_csld_name(xml).unwrap_or_else(|| format!("slideLayout{layout_num}"));
        let placeholders = parse_placeholders(xml, master_phs);
        layouts.push(TemplateSlideLayout {
            name,
            zip_path: lp.clone(),
            layout_num,
            placeholders,
        });
    }
    layouts
}

/// Parts to carry over: themes, masters, layouts and tableStyles plus everything they
/// reference transitively through their relationships.
fn collect_preserved_parts(entries: &ZipEntries) -> HashSet<String> {
    let mut keep: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = entries
        .keys()
        .filter(|k| {
            k.starts_with("ppt/theme/")
                || k.starts_with("ppt/slideMasters/")
                || k.starts_with("ppt/slideLayouts/")
                || *k == "ppt/tableStyles.xml"
        })
        .cloned()
        .collect();
    while let Some(part) = queue.pop_front() {
        if !keep.insert(part.clone()) {
            continue;
        }
        if part.ends_with(".rels") {
            continue;
        }
        let rels_path = rels_path_for(&part);
        if let Some(rels_xml) = entry_text(entries, &rels_path) {
            keep.insert(rels_path);
            for rel in parse_rels(rels_xml) {
                if rel.external {
                    continue;
                }
                let target = resolve_rel_target(&part, &rel.target);
                if entries.contains_key(&target) && !keep.contains(&target) {
                    queue.push_back(target);
                }
            }
        }
    }
    keep
}

/// The kept entries sorted by path, and the highest `ppt/media/*` index among them.
fn preserved_entries_of(
    entries: &ZipEntries,
    keep: &HashSet<String>,
) -> (Vec<TemplateZipEntry>, usize) {
    let mut max_media_index = 0usize;
    let mut preserved: Vec<TemplateZipEntry> = keep
        .iter()
        .filter_map(|p| {
            let b = entries.get(p)?;
            if p.starts_with("ppt/media/")
                && let Some(n) = extract_trailing_num(p)
            {
                max_media_index = max_media_index.max(n);
            }
            Some(TemplateZipEntry {
                zip_path: p.clone(),
                bytes: b.clone(),
            })
        })
        .collect();
    preserved.sort_by(|a, b| a.zip_path.cmp(&b.zip_path));
    (preserved, max_media_index)
}

fn match_placeholder_in_layout<'a>(
    layout: &'a TemplateSlideLayout,
    spec: &str,
) -> Option<&'a TemplatePlaceholder> {
    let trimmed = spec.trim();
    if let Some(idx) = trimmed.strip_prefix("idx:").or_else(|| {
        trimmed
            .chars()
            .all(|c| c.is_ascii_digit())
            .then_some(trimmed)
    }) {
        return layout
            .placeholders
            .iter()
            .find(|p| p.ph_idx.as_deref() == Some(idx.trim()));
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(found) = layout.placeholders.iter().find(|p| {
        p.ph_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case(&lower))
    }) {
        return Some(found);
    }
    // Common alias fallbacks
    match lower.as_str() {
        "title" => layout.placeholders.iter().find(|p| {
            p.ph_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("ctrTitle"))
        }),
        "subtitle" => layout.placeholders.iter().find(|p| {
            p.ph_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("body"))
        }),
        "body" => layout.placeholders.iter().find(|p| {
            p.ph_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("obj"))
                || (p.ph_type.is_none() && p.ph_idx.as_deref() == Some("1"))
        }),
        _ => None,
    }
}

struct RelEntry {
    rel_type: String,
    target: String,
    external: bool,
}

fn parse_rels(xml: &str) -> Vec<RelEntry> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "Relationship" {
                    let rel_type = attr_val(&e, "Type").unwrap_or_default();
                    let target = attr_val(&e, "Target").unwrap_or_default();
                    let external = attr_val(&e, "TargetMode")
                        .is_some_and(|m| m.eq_ignore_ascii_case("External"));
                    out.push(RelEntry {
                        rel_type,
                        target,
                        external,
                    });
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn parse_slide_size(xml: &str) -> Result<Option<(f32, f32)>, quick_xml::Error> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::Start(e) | Event::Empty(e) => {
                if local_name(e.name().as_ref()) == "sldSz"
                    && let (Some(cx), Some(cy)) = (
                        attr_val(&e, "cx").and_then(|s| s.parse::<i64>().ok()),
                        attr_val(&e, "cy").and_then(|s| s.parse::<i64>().ok()),
                    )
                {
                    return Ok(Some((cx as f32 / EMU_PER_PT, cy as f32 / EMU_PER_PT)));
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(None)
}

fn parse_theme_xml(xml: &str) -> (HashMap<String, Color>, Option<String>, Option<String>) {
    let mut colors = HashMap::new();
    let mut heading_font = None;
    let mut body_font = None;

    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut in_clr_scheme = false;
    let mut cur_clr_slot: Option<String> = None;
    let mut in_major_font = false;
    let mut in_minor_font = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "clrScheme" => in_clr_scheme = true,
                    "majorFont" => in_major_font = true,
                    "minorFont" => in_minor_font = true,
                    _ if in_clr_scheme && cur_clr_slot.is_none() => {
                        cur_clr_slot = Some(name);
                    }
                    "srgbClr" | "sysClr" if in_clr_scheme => {
                        if let Some(slot) = &cur_clr_slot
                            && let Some(hex) = parse_clr_attr(&e, &name)
                        {
                            insert_theme_color(&mut colors, slot, hex);
                        }
                    }
                    "latin" if in_major_font && heading_font.is_none() => {
                        heading_font = attr_val(&e, "typeface").filter(|s| !s.is_empty());
                    }
                    "latin" if in_minor_font && body_font.is_none() => {
                        body_font = attr_val(&e, "typeface").filter(|s| !s.is_empty());
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref());
                if in_clr_scheme
                    && let Some(slot) = &cur_clr_slot
                    && (name == "srgbClr" || name == "sysClr")
                    && let Some(hex) = parse_clr_attr(&e, &name)
                {
                    insert_theme_color(&mut colors, slot, hex);
                } else if in_major_font && name == "latin" && heading_font.is_none() {
                    heading_font = attr_val(&e, "typeface").filter(|s| !s.is_empty());
                } else if in_minor_font && name == "latin" && body_font.is_none() {
                    body_font = attr_val(&e, "typeface").filter(|s| !s.is_empty());
                }
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "clrScheme" => {
                        in_clr_scheme = false;
                        cur_clr_slot = None;
                    }
                    "majorFont" => in_major_font = false,
                    "minorFont" => in_minor_font = false,
                    _ if in_clr_scheme && cur_clr_slot.as_deref() == Some(name.as_str()) => {
                        cur_clr_slot = None;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    (colors, heading_font, body_font)
}

fn parse_clr_attr(e: &BytesStart<'_>, tag: &str) -> Option<Color> {
    let raw = if tag == "srgbClr" {
        attr_val(e, "val")
    } else {
        attr_val(e, "lastClr").or_else(|| attr_val(e, "val"))
    }?;
    Color::from_hex(&format!("#{}", raw.trim_start_matches('#')))
}

fn insert_theme_color(colors: &mut HashMap<String, Color>, slot: &str, color: Color) {
    let token = match slot {
        "dk1" => Some("text"),
        "lt1" => Some("background"),
        "dk2" => Some("muted"),
        "lt2" => Some("surface"),
        "accent1" => Some("primary"),
        "accent2" => Some("purple"),
        "accent3" => Some("teal"),
        "accent4" => Some("navy"),
        "accent5" => Some("red"),
        "accent6" => Some("orange"),
        _ => None,
    };
    if let Some(t) = token {
        colors.insert(t.to_string(), color);
        if t == "background" {
            colors.insert("bg".to_string(), color);
        }
    }
    colors.insert(slot.to_ascii_lowercase(), color);
}

fn parse_csld_name(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "cSld" {
                    return attr_val(&e, "name").filter(|s| !s.trim().is_empty());
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    None
}

#[expect(
    clippy::too_many_lines,
    reason = "TODO(clean-code): split placeholder parsing by element kind"
)]
fn parse_placeholders(
    xml: &str,
    master_fallback: &[TemplatePlaceholder],
) -> Vec<TemplatePlaceholder> {
    let mut out = Vec::new();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();

    let mut sp_depth = 0usize;
    let mut has_ph = false;
    let mut ph_type: Option<String> = None;
    let mut ph_idx: Option<String> = None;
    let mut in_sp_pr = false;
    let mut xfrm: Option<(f32, f32, f32, f32)> = None;
    let mut off: Option<(f32, f32)> = None;
    let mut ext: Option<(f32, f32)> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "sp" => {
                        if sp_depth == 0 {
                            has_ph = false;
                            ph_type = None;
                            ph_idx = None;
                            in_sp_pr = false;
                            xfrm = None;
                            off = None;
                            ext = None;
                        }
                        sp_depth += 1;
                    }
                    "ph" if sp_depth == 1 => {
                        has_ph = true;
                        ph_type = attr_val(&e, "type");
                        ph_idx = attr_val(&e, "idx");
                    }
                    "spPr" if sp_depth == 1 => in_sp_pr = true,
                    "off" if in_sp_pr => {
                        if let (Some(x), Some(y)) = (
                            attr_val(&e, "x").and_then(|v| v.parse::<i64>().ok()),
                            attr_val(&e, "y").and_then(|v| v.parse::<i64>().ok()),
                        ) {
                            off = Some((x as f32 / EMU_PER_PT, y as f32 / EMU_PER_PT));
                        }
                    }
                    "ext" if in_sp_pr => {
                        if let (Some(w), Some(h)) = (
                            attr_val(&e, "cx").and_then(|v| v.parse::<i64>().ok()),
                            attr_val(&e, "cy").and_then(|v| v.parse::<i64>().ok()),
                        ) {
                            ext = Some((w as f32 / EMU_PER_PT, h as f32 / EMU_PER_PT));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "ph" if sp_depth == 1 => {
                        has_ph = true;
                        ph_type = attr_val(&e, "type");
                        ph_idx = attr_val(&e, "idx");
                    }
                    "off" if in_sp_pr => {
                        if let (Some(x), Some(y)) = (
                            attr_val(&e, "x").and_then(|v| v.parse::<i64>().ok()),
                            attr_val(&e, "y").and_then(|v| v.parse::<i64>().ok()),
                        ) {
                            off = Some((x as f32 / EMU_PER_PT, y as f32 / EMU_PER_PT));
                        }
                    }
                    "ext" if in_sp_pr => {
                        if let (Some(w), Some(h)) = (
                            attr_val(&e, "cx").and_then(|v| v.parse::<i64>().ok()),
                            attr_val(&e, "cy").and_then(|v| v.parse::<i64>().ok()),
                        ) {
                            ext = Some((w as f32 / EMU_PER_PT, h as f32 / EMU_PER_PT));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "xfrm" if in_sp_pr => {
                        if let (Some((x, y)), Some((w, h))) = (off, ext) {
                            xfrm = Some((x, y, w, h));
                        }
                    }
                    "spPr" if sp_depth == 1 => in_sp_pr = false,
                    "sp" if sp_depth > 0 => {
                        sp_depth -= 1;
                        if sp_depth == 0 && has_ph {
                            let resolved = xfrm.or_else(|| {
                                master_fallback
                                    .iter()
                                    .find(|m| {
                                        (ph_type.is_some() && m.ph_type == ph_type)
                                            || (ph_idx.is_some() && m.ph_idx == ph_idx)
                                    })
                                    .map(|m| (m.x_pt, m.y_pt, m.width_pt, m.height_pt))
                            });
                            if let Some((x_pt, y_pt, width_pt, height_pt)) = resolved {
                                out.push(TemplatePlaceholder {
                                    ph_type: ph_type.take(),
                                    ph_idx: ph_idx.take(),
                                    x_pt,
                                    y_pt,
                                    width_pt,
                                    height_pt,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// `(key, content_type)` pairs from `[Content_Types].xml`.
type ContentTypeEntries = Vec<(String, String)>;

fn parse_content_types(
    xml: &str,
    kept_parts: &HashSet<String>,
) -> (ContentTypeEntries, ContentTypeEntries) {
    let mut defaults = Vec::new();
    let mut overrides = Vec::new();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref());
                if name == "Default" {
                    if let (Some(ext), Some(ct)) =
                        (attr_val(&e, "Extension"), attr_val(&e, "ContentType"))
                    {
                        defaults.push((ext.to_ascii_lowercase(), ct));
                    }
                } else if name == "Override"
                    && let (Some(part), Some(ct)) =
                        (attr_val(&e, "PartName"), attr_val(&e, "ContentType"))
                {
                    let norm = normalize_zip_path(&part);
                    if kept_parts.contains(&norm) {
                        overrides.push((format!("/{norm}"), ct));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    (defaults, overrides)
}

fn local_name(bytes: &[u8]) -> String {
    let s = std::str::from_utf8(bytes).unwrap_or("");
    s.rsplit_once(':').map(|(_, l)| l).unwrap_or(s).to_string()
}

fn attr_val(e: &BytesStart<'_>, key: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        let k = std::str::from_utf8(a.key.as_ref()).ok()?;
        if k == key || k.rsplit_once(':').is_some_and(|(_, l)| l == key) {
            return a.unescape_value().ok().map(|s| s.into_owned());
        }
    }
    None
}

fn extract_trailing_num(path: &str) -> Option<usize> {
    let stem = path.rsplit('/').next()?.split('.').next()?;
    let digits: String = stem
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

fn rels_path_for(part_path: &str) -> String {
    let norm = normalize_zip_path(part_path);
    match norm.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{norm}.rels"),
    }
}

fn resolve_rel_target(base_part: &str, target: &str) -> String {
    if target.starts_with('/') {
        return normalize_zip_path(target);
    }
    let base_dir = base_part.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let combined = if base_dir.is_empty() {
        target.to_string()
    } else {
        format!("{base_dir}/{target}")
    };
    normalize_zip_path(&combined)
}

fn normalize_zip_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}
