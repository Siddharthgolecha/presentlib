//! Corporate `.pptx` / `.potx` template loading: theme, layout and placeholder extraction and
//! ZIP passthrough. The resulting data types live in `presentlib-ir`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::Path;

use presentlib_ir::units::EMU_PER_PT;
use presentlib_ir::{
    Color, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout, TemplateZipEntry,
};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use thiserror::Error;
use zip::ZipArchive;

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

/// Read and parse a `.pptx` / `.potx` template from disk.
pub fn load_template(path: &Path) -> Result<TemplatePackage, TemplateError> {
    let bytes = presentlib_ir::security::read_input(path).map_err(|source| TemplateError::Io {
        path: path.display().to_string(),
        source,
    })?;
    parse_template(&bytes)
}

/// Parse a `.pptx` / `.potx` template from its ZIP bytes.
pub fn parse_template(bytes: &[u8]) -> Result<TemplatePackage, TemplateError> {
    let entries = read_archive_entries(bytes)?;

    let keep = collect_preserved_parts(&entries);
    let (preserved_entries, max_media_index) = preserved_entries_of(&entries, &keep);
    let (extra_default_types, extra_override_types) = entry_text(&entries, "[Content_Types].xml")
        .map(|xml| parse_content_types(xml, &keep))
        .unwrap_or_default();
    if let Some(part) = presentlib_ir::security::invalid_template_part(
        &preserved_entries,
        &extra_default_types,
        &extra_override_types,
    ) {
        return Err(TemplateError::Xml {
            part: part.to_owned(),
            message: "unsafe package content or relationships".into(),
        });
    }
    let (width_pt, height_pt) = slide_size(&entries);
    let master_paths = find_master_paths(&entries);
    let (theme_colors, heading_font, body_font) = extract_theme(&entries);
    let layouts = parse_layouts(&entries, &master_paths);

    Ok(TemplatePackage {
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

/// Every non-directory ZIP entry, keyed by its normalised path.
type ZipEntries = HashMap<String, Vec<u8>>;

fn read_archive_entries(bytes: &[u8]) -> Result<ZipEntries, TemplateError> {
    const MAX_TEMPLATE_ZIP_ENTRIES: usize = 10_000;
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() > MAX_TEMPLATE_ZIP_ENTRIES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "template archive exceeds entry count limit",
        )
        .into());
    }
    let mut entries = ZipEntries::new();
    let mut remaining = presentlib_ir::security::limits().zip_total_bytes;
    for i in 0..archive.len() {
        let f = archive.by_index(i)?;
        if f.is_dir() {
            continue;
        }
        let Some(name) = normalize_zip_path(&f.name()?) else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid template package path",
            )
            .into());
        };
        let size = f.size();
        let buf = presentlib_ir::security::read_zip_part(f, size, &mut remaining)?;
        if entries.insert(name, buf).is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "duplicate template package part",
            )
            .into());
        }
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
        .filter_map(|r| resolve_rel_target("ppt/presentation.xml", &r.target))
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

/// Find the master linked by this layout. Older single-master fixtures may omit the link.
fn layout_master(entries: &ZipEntries, layout: &str, masters: &[String]) -> Option<String> {
    let linked = rels_path_for(layout)
        .and_then(|path| entry_text(entries, &path))
        .and_then(|xml| {
            parse_rels(xml)
                .into_iter()
                .find(|rel| !rel.external && rel.rel_type.ends_with("/slideMaster"))
        })
        .and_then(|rel| resolve_rel_target(layout, &rel.target));
    linked.or_else(|| (masters.len() == 1).then(|| masters[0].clone()))
}

fn parse_layouts(entries: &ZipEntries, masters: &[String]) -> Vec<TemplateSlideLayout> {
    let mut layout_paths: Vec<String> = entries
        .keys()
        .filter(|k| {
            k.starts_with("ppt/slideLayouts/") && k.ends_with(".xml") && !k.contains("_rels")
        })
        .cloned()
        .collect();
    layout_paths.sort_by_key(|p| extract_trailing_num(p).unwrap_or(usize::MAX));

    let mut layouts = Vec::new();
    let mut master_geometry = HashMap::new();
    for (idx, lp) in layout_paths.iter().enumerate() {
        let layout_num = extract_trailing_num(lp).unwrap_or(idx + 1);
        let Some(xml) = entry_text(entries, lp) else {
            continue;
        };
        let name = parse_csld_name(xml).unwrap_or_else(|| format!("slideLayout{layout_num}"));
        let fallback = layout_master(entries, lp, masters).map(|path| {
            master_geometry
                .entry(path)
                .or_insert_with_key(|path| MasterGeometry::from_xml(entry_text(entries, path)))
        });
        let placeholders = parse_placeholders(xml, fallback.as_deref());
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
    let mut keep: HashSet<String> = entries
        .keys()
        .filter(|k| {
            k.starts_with("ppt/theme/")
                || k.starts_with("ppt/slideMasters/")
                || k.starts_with("ppt/slideLayouts/")
                || *k == "ppt/tableStyles.xml"
        })
        .cloned()
        .collect();
    let mut queue: VecDeque<String> = keep.iter().cloned().collect();
    while let Some(part) = queue.pop_front() {
        if part.ends_with(".rels") {
            continue;
        }
        let Some(rels_path) = rels_path_for(&part) else {
            continue;
        };
        if let Some(rels_bytes) = entries.get(&rels_path) {
            keep.insert(rels_path.clone());
            if !presentlib_ir::security::validate_package_part(&rels_path, rels_bytes) {
                continue;
            }
            if let Ok(rels_xml) = std::str::from_utf8(rels_bytes) {
                for rel in parse_rels(rels_xml) {
                    if rel.external {
                        continue;
                    }
                    if let Some(target) = resolve_rel_target(&part, &rel.target)
                        && entries.contains_key(&target)
                        && keep.insert(target.clone())
                    {
                        queue.push_back(target);
                    }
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

#[derive(Default)]
struct ThemeXmlState {
    colors: HashMap<String, Color>,
    heading_font: Option<String>,
    body_font: Option<String>,
    in_clr_scheme: bool,
    cur_clr_slot: Option<String>,
    in_major_font: bool,
    in_minor_font: bool,
}

impl ThemeXmlState {
    fn handle_leaf(&mut self, e: &BytesStart<'_>, name: &str) {
        if self.in_clr_scheme
            && let Some(slot) = &self.cur_clr_slot
            && (name == "srgbClr" || name == "sysClr")
            && let Some(hex) = parse_clr_attr(e, name)
        {
            insert_theme_color(&mut self.colors, slot, hex);
        } else if self.in_major_font && name == "latin" && self.heading_font.is_none() {
            self.heading_font = attr_val(e, "typeface").filter(|s| !s.is_empty());
        } else if self.in_minor_font && name == "latin" && self.body_font.is_none() {
            self.body_font = attr_val(e, "typeface").filter(|s| !s.is_empty());
        }
    }

    fn handle_start(&mut self, e: &BytesStart<'_>, name: String) {
        match name.as_str() {
            "clrScheme" => self.in_clr_scheme = true,
            "majorFont" => self.in_major_font = true,
            "minorFont" => self.in_minor_font = true,
            _ if self.in_clr_scheme && self.cur_clr_slot.is_none() => {
                self.cur_clr_slot = Some(name);
            }
            _ => self.handle_leaf(e, &name),
        }
    }

    fn handle_end(&mut self, name: &str) {
        match name {
            "clrScheme" => {
                self.in_clr_scheme = false;
                self.cur_clr_slot = None;
            }
            "majorFont" => self.in_major_font = false,
            "minorFont" => self.in_minor_font = false,
            _ if self.in_clr_scheme && self.cur_clr_slot.as_deref() == Some(name) => {
                self.cur_clr_slot = None;
            }
            _ => {}
        }
    }
}

fn parse_theme_xml(xml: &str) -> (HashMap<String, Color>, Option<String>, Option<String>) {
    let mut state = ThemeXmlState::default();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref());
                state.handle_start(&e, name);
            }
            Ok(Event::Empty(e)) => {
                let name = local_name(e.name().as_ref());
                state.handle_leaf(&e, &name);
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref());
                state.handle_end(&name);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    (state.colors, state.heading_font, state.body_font)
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

/// An `(i64, i64)` attribute pair converted from EMU to points.
fn emu_pair_pt(e: &BytesStart<'_>, a: &str, b: &str) -> Option<(f32, f32)> {
    let first = attr_val(e, a).and_then(|v| v.parse::<i64>().ok())?;
    let second = attr_val(e, b).and_then(|v| v.parse::<i64>().ok())?;
    Some((first as f32 / EMU_PER_PT, second as f32 / EMU_PER_PT))
}

type Geometry = (f32, f32, f32, f32);

#[derive(Default)]
struct MasterGeometry {
    by_type: HashMap<String, (usize, Geometry)>,
    by_index: HashMap<String, (usize, Geometry)>,
}

impl MasterGeometry {
    fn from_xml(xml: Option<&str>) -> Self {
        let mut geometry = Self::default();
        let Some(xml) = xml else { return geometry };
        for (order, ph) in parse_placeholders(xml, None).into_iter().enumerate() {
            let rect = (ph.x_pt, ph.y_pt, ph.width_pt, ph.height_pt);
            if let Some(kind) = ph.ph_type {
                geometry.by_type.entry(kind).or_insert((order, rect));
            }
            if let Some(index) = ph.ph_idx {
                geometry.by_index.entry(index).or_insert((order, rect));
            }
        }
        geometry
    }

    fn first_match(&self, kind: Option<&str>, index: Option<&str>) -> Option<Geometry> {
        let by_type = kind.and_then(|kind| self.by_type.get(kind));
        let by_index = index.and_then(|index| self.by_index.get(index));
        by_type
            .into_iter()
            .chain(by_index)
            .min_by_key(|(order, _)| *order)
            .map(|(_, rect)| *rect)
    }
}

/// Streaming state for [`parse_placeholders`]: tracks the current top-level `<p:sp>`.
struct PlaceholderScanner<'a> {
    master_fallback: Option<&'a MasterGeometry>,
    out: Vec<TemplatePlaceholder>,
    sp_depth: usize,
    has_ph: bool,
    ph_type: Option<String>,
    ph_idx: Option<String>,
    in_sp_pr: bool,
    xfrm: Option<Geometry>,
    off: Option<(f32, f32)>,
    ext: Option<(f32, f32)>,
}

impl<'a> PlaceholderScanner<'a> {
    fn new(master_fallback: Option<&'a MasterGeometry>) -> Self {
        Self {
            master_fallback,
            out: Vec::new(),
            sp_depth: 0,
            has_ph: false,
            ph_type: None,
            ph_idx: None,
            in_sp_pr: false,
            xfrm: None,
            off: None,
            ext: None,
        }
    }

    fn on_start(&mut self, e: &BytesStart<'_>) {
        match local_name(e.name().as_ref()).as_str() {
            "sp" => self.enter_sp(),
            "spPr" if self.sp_depth == 1 => self.in_sp_pr = true,
            _ => self.on_leaf(e),
        }
    }

    /// Elements that behave the same whether written `<x ..>` or `<x .. />`.
    fn on_leaf(&mut self, e: &BytesStart<'_>) {
        match local_name(e.name().as_ref()).as_str() {
            "ph" if self.sp_depth == 1 => {
                self.has_ph = true;
                self.ph_type = attr_val(e, "type");
                self.ph_idx = attr_val(e, "idx");
            }
            "off" if self.in_sp_pr => {
                if let Some(pair) = emu_pair_pt(e, "x", "y") {
                    self.off = Some(pair);
                }
            }
            "ext" if self.in_sp_pr => {
                if let Some(pair) = emu_pair_pt(e, "cx", "cy") {
                    self.ext = Some(pair);
                }
            }
            _ => {}
        }
    }

    fn on_end(&mut self, name: &str) {
        match name {
            "xfrm" if self.in_sp_pr => {
                if let (Some((x, y)), Some((w, h))) = (self.off, self.ext) {
                    self.xfrm = Some((x, y, w, h));
                }
            }
            "spPr" if self.sp_depth == 1 => self.in_sp_pr = false,
            "sp" if self.sp_depth > 0 => self.leave_sp(),
            _ => {}
        }
    }

    fn enter_sp(&mut self) {
        if self.sp_depth == 0 {
            self.has_ph = false;
            self.ph_type = None;
            self.ph_idx = None;
            self.in_sp_pr = false;
            self.xfrm = None;
            self.off = None;
            self.ext = None;
        }
        self.sp_depth += 1;
    }

    fn leave_sp(&mut self) {
        self.sp_depth -= 1;
        if self.sp_depth != 0 || !self.has_ph {
            return;
        }
        if let Some((x_pt, y_pt, width_pt, height_pt)) = self.resolve_geometry() {
            self.out.push(TemplatePlaceholder {
                ph_type: self.ph_type.take(),
                ph_idx: self.ph_idx.take(),
                x_pt,
                y_pt,
                width_pt,
                height_pt,
            });
        }
    }

    /// Own geometry, else that of the first master placeholder with a matching type or idx.
    fn resolve_geometry(&self) -> Option<Geometry> {
        self.xfrm.or_else(|| {
            self.master_fallback?
                .first_match(self.ph_type.as_deref(), self.ph_idx.as_deref())
        })
    }
}

fn parse_placeholders(
    xml: &str,
    master_fallback: Option<&MasterGeometry>,
) -> Vec<TemplatePlaceholder> {
    let mut scanner = PlaceholderScanner::new(master_fallback);
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => scanner.on_start(&e),
            Ok(Event::Empty(e)) => scanner.on_leaf(&e),
            Ok(Event::End(e)) => scanner.on_end(&local_name(e.name().as_ref())),
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    scanner.out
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
                    && let Some(norm) = normalize_zip_path(&part)
                    && kept_parts.contains(&norm)
                {
                    overrides.push((format!("/{norm}"), ct));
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
            return a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|s| s.into_owned());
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

fn rels_path_for(part_path: &str) -> Option<String> {
    let norm = normalize_zip_path(part_path)?;
    Some(match norm.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{norm}.rels"),
    })
}

fn resolve_rel_target(base_part: &str, target: &str) -> Option<String> {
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

fn normalize_zip_path(path: &str) -> Option<String> {
    if path.contains(['\\', ':']) || path.chars().any(char::is_control) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn template_checks_content_type_for_preserved_parts() {
        let template = |content_type| {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("[Content_Types].xml", options).unwrap();
            write!(
                zip,
                r#"<Types><Default Extension="dat" ContentType="{content_type}"/></Types>"#
            )
            .unwrap();
            zip.start_file("ppt/theme/theme1.dat", options).unwrap();
            zip.write_all(b"test data").unwrap();
            zip.finish().unwrap().into_inner()
        };
        assert!(parse_template(&template("application/octet-stream")).is_ok());
        let error = parse_template(&template("text/html")).unwrap_err();
        assert!(error.to_string().contains("ppt/theme/theme1.dat"));
    }

    #[test]
    fn a_layout_inherits_geometry_only_from_its_linked_master() {
        let layout = "ppt/slideLayouts/slideLayout1.xml";
        let master1 = "ppt/slideMasters/slideMaster1.xml".to_owned();
        let master2 = "ppt/slideMasters/slideMaster2.xml".to_owned();
        let master = |x| {
            format!(
                r#"<p:sldMaster xmlns:p="p" xmlns:a="a"><p:spTree><p:sp>
               <p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
               <p:spPr><a:xfrm><a:off x="{x}" y="0"/><a:ext cx="1270000" cy="508000"/></a:xfrm></p:spPr>
               </p:sp></p:spTree></p:sldMaster>"#
            )
        };
        let mut entries = ZipEntries::new();
        entries.insert(master1.clone(), master(127000).into_bytes());
        entries.insert(master2.clone(), master(254000).into_bytes());
        entries.insert(
            layout.into(),
            br#"<p:sldLayout xmlns:p="p">
            <p:cSld name="Linked"><p:spTree><p:sp>
            <p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>
            </p:sp></p:spTree></p:cSld></p:sldLayout>"#
                .to_vec(),
        );
        entries.insert(rels_path_for(layout).unwrap(), br#"<Relationships>
            <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster"
            Target="../slideMasters/slideMaster2.xml"/>
            </Relationships>"#.to_vec());
        let layouts = parse_layouts(&entries, &[master1, master2]);
        assert_eq!(layouts[0].placeholders[0].x_pt, 20.0);
    }
}
