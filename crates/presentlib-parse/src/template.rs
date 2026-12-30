//! Corporate `.pptx` / `.potx` template loading: theme, layout and placeholder extraction and
//! ZIP passthrough. The resulting data types live in `presentlib-ir`.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::Path;

use presentlib_ir::security::limits;
use presentlib_ir::units::EMU_PER_PT;
use presentlib_ir::{
    Color, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout, TemplateZipEntry, ThemeSlot,
};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zip::ZipArchive;

use crate::template_style::{self, MasterStyles, RawTextStyle, ThemeRefs, XmlEl};

mod samples;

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
    parse_template_with_limit(bytes, limits().input_bytes, "input byte limit")
}

/// Parse a project template that was already read under the project asset budget.
pub(crate) fn parse_template_asset(bytes: &[u8]) -> Result<TemplatePackage, TemplateError> {
    parse_template_with_limit(bytes, limits().asset_bytes, "asset byte limit")
}

fn parse_template_with_limit(
    bytes: &[u8],
    input_limit: u64,
    limit_name: &'static str,
) -> Result<TemplatePackage, TemplateError> {
    if bytes.len() as u64 > input_limit {
        return Err(resource_limit(limit_name));
    }
    let entries = read_archive_entries(bytes)?;

    let keep = collect_preserved_parts(&entries)?;
    let (preserved_entries, max_media_index) = preserved_entries_of(&entries, &keep);
    let (extra_default_types, extra_override_types) =
        match entry_text(&entries, "[Content_Types].xml") {
            Some(xml) => parse_content_types(xml, &keep)?,
            None => (Vec::new(), Vec::new()),
        };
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
    let master_paths = find_master_paths(&entries)?;
    let (mut theme_colors, heading_font, body_font) = extract_theme(&entries);
    link_theme_tokens(
        &mut theme_colors,
        &first_master_clr_map(&entries, &master_paths),
    );
    let theme = LayoutTheme {
        colors: &theme_colors,
        major_font: heading_font.as_deref(),
        minor_font: body_font.as_deref(),
        defaults: entry_text(&entries, "ppt/presentation.xml")
            .and_then(template_style::parse_tree)
            .map(|tree| template_style::presentation_default(&tree))
            .unwrap_or_default(),
    };
    let layouts = parse_layouts(&entries, &master_paths, &theme)?;
    let samples = samples::read(&entries, &layouts, height_pt)?;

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
        default_text_style: entry_text(&entries, "ppt/presentation.xml")
            .and_then(default_text_style_element),
        sha256: sha256_hex(bytes),
        samples,
    })
}

/// Load a template supplied by an in-memory project. Reject archives that would leave the
/// generated presentation without the referenced masters or layouts.
pub(crate) fn parse_project_template(bytes: &[u8]) -> Result<TemplatePackage, TemplateError> {
    let pkg = parse_template_asset(bytes)?;
    let contains_master = |name: &str| {
        pkg.preserved_entries
            .iter()
            .any(|part| part.zip_path == name && name.starts_with("ppt/slideMasters/"))
    };
    if pkg.master_paths.is_empty()
        || !pkg.master_paths.iter().all(|name| contains_master(name))
        || pkg.layouts.is_empty()
        || !pkg.layouts.iter().all(|layout| {
            layout
                .master_path
                .as_ref()
                .is_some_and(|master| pkg.master_paths.contains(master))
        })
    {
        return Err(TemplateError::Xml {
            part: "ppt/presentation.xml".into(),
            message: "an uploaded template must provide slide layouts linked to its slide masters"
                .into(),
        });
    }
    Ok(pkg)
}

/// The sha256 of `bytes`, as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The `<p:defaultTextStyle>…</p:defaultTextStyle>` element of `presentation.xml`, verbatim.
/// Only taken when it uses the `p:` and `a:` prefixes the output declares and declares no
/// namespaces of its own, so it can be copied into presentlib's `presentation.xml` as is.
fn default_text_style_element(presentation_xml: &str) -> Option<String> {
    const OPEN: &str = "<p:defaultTextStyle>";
    const CLOSE: &str = "</p:defaultTextStyle>";
    const MAX_BYTES: usize = 64 * 1024;
    let start = presentation_xml.find(OPEN)?;
    let end = start + presentation_xml[start..].find(CLOSE)? + CLOSE.len();
    let element = &presentation_xml[start..end];
    if element.len() > MAX_BYTES || element.contains("xmlns") {
        return None;
    }
    // The element is copied verbatim into the output, so it must be well formed on its own,
    // with only `p:` / `a:` elements and no comments, processing instructions or DTD.
    let mut reader = Reader::from_str(element);
    let mut depth = 0usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                copyable_element(&e)?;
                depth += 1;
            }
            Ok(Event::Empty(e)) => copyable_element(&e)?,
            Ok(Event::End(_)) => depth = depth.checked_sub(1)?,
            Ok(Event::Text(_) | Event::GeneralRef(_)) => {}
            Ok(Event::Eof) => break,
            _ => return None,
        }
    }
    (depth == 0).then(|| element.to_owned())
}

/// A `p:` or `a:` element whose attributes are all unprefixed, so none (such as `r:id`) can
/// point at a package part the output does not have.
fn copyable_element(e: &BytesStart<'_>) -> Option<()> {
    let name = e.name();
    let own = name.as_ref().starts_with(b"p:") || name.as_ref().starts_with(b"a:");
    let plain_attributes = e
        .attributes()
        .all(|attr| attr.is_ok_and(|attr| !attr.key.as_ref().contains(&b':')));
    (own && plain_attributes).then_some(())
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
    let mut remaining = limits().zip_total_bytes;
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
fn find_master_paths(entries: &ZipEntries) -> Result<Vec<String>, TemplateError> {
    let pres_rels = match entry_text(entries, "ppt/_rels/presentation.xml.rels") {
        Some(xml) => parse_rels(xml)?,
        None => Vec::new(),
    };

    let mut master_paths: Vec<String> = pres_rels
        .iter()
        .filter(|r| r.rel_type.ends_with("/slideMaster") && !r.external)
        .filter_map(|r| resolve_rel_target("ppt/presentation.xml", &r.target))
        .collect();
    if master_paths.is_empty() && entries.contains_key("ppt/slideMasters/slideMaster1.xml") {
        master_paths.push("ppt/slideMasters/slideMaster1.xml".to_string());
    }
    Ok(master_paths)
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
fn layout_master(
    entries: &ZipEntries,
    layout: &str,
    masters: &[String],
) -> Result<Option<String>, TemplateError> {
    let rels_path = rels_path_for(layout);
    let linked = match rels_path
        .as_deref()
        .and_then(|path| entry_text(entries, path))
    {
        Some(xml) => parse_rels(xml)?
            .into_iter()
            .find(|rel| !rel.external && rel.rel_type.ends_with("/slideMaster"))
            .and_then(|rel| resolve_rel_target(layout, &rel.target)),
        None => None,
    };
    Ok(linked.or_else(|| (masters.len() == 1).then(|| masters[0].clone())))
}

fn parse_layouts(
    entries: &ZipEntries,
    masters: &[String],
    theme: &LayoutTheme<'_>,
) -> Result<Vec<TemplateSlideLayout>, TemplateError> {
    let mut layout_paths: Vec<String> = entries
        .keys()
        .filter(|k| {
            k.starts_with("ppt/slideLayouts/") && k.ends_with(".xml") && !k.contains("_rels")
        })
        .cloned()
        .collect();
    layout_paths.sort_by_key(|p| extract_trailing_num(p).unwrap_or(usize::MAX));
    if layout_paths.len() > limits().template_nodes {
        return Err(resource_limit("template layout count"));
    }

    let mut layouts = Vec::new();
    let mut master_info = HashMap::new();
    for (idx, lp) in layout_paths.iter().enumerate() {
        let layout_num = extract_trailing_num(lp).unwrap_or(idx + 1);
        let Some(xml) = entry_text(entries, lp) else {
            continue;
        };
        let name = parse_csld_name(xml).unwrap_or_else(|| format!("slideLayout{layout_num}"));
        let master_path = layout_master(entries, lp, masters)?;
        let master = if let Some(path) = master_path.as_ref() {
            if !master_info.contains_key(path) {
                master_info.insert(path.clone(), MasterInfo::from_part(entries, path)?);
            }
            master_info.get(path)
        } else {
            None
        };
        // Placeholder text resolves through the layout's own master theme.
        let master_theme = master.and_then(|m| m.theme.as_ref());
        let layout_theme = match master_theme {
            Some((colors, major, minor)) => LayoutTheme {
                colors,
                major_font: major.as_deref().or(theme.major_font),
                minor_font: minor.as_deref().or(theme.minor_font),
                defaults: theme.defaults.clone(),
            },
            None => theme.clone(),
        };
        let placeholders = parse_placeholders(xml, master, &layout_theme);
        let root = template_style::parse_tree(xml);
        let clr_map = root
            .as_ref()
            .and_then(template_style::clr_map_override)
            .or_else(|| master.map(|m| m.styles.clr_map.clone()))
            .unwrap_or_default();
        let mut theme_colors = layout_theme.colors.clone();
        link_theme_tokens(&mut theme_colors, &clr_map);
        // The layout's own background, else the master's, through the layout's colour map.
        let refs = ThemeRefs {
            colors: layout_theme.colors,
            clr_map: &clr_map,
            major_font: layout_theme.major_font,
            minor_font: layout_theme.minor_font,
        };
        let background = root
            .as_ref()
            .and_then(|root| root.path(&["cSld", "bg"]))
            .or_else(|| master.and_then(|m| m.background.as_ref()))
            .and_then(|bg| template_style::background_color(bg, &refs));
        // The master's artwork shows unless the layout hides it with showMasterSp="0".
        let shows_master = root
            .as_ref()
            .and_then(|root| root.attr("showMasterSp"))
            .is_none_or(|v| !matches!(v, "0" | "false"));
        let mut artwork = Vec::new();
        if shows_master && let Some(master) = master {
            artwork.extend_from_slice(&master.artwork);
        }
        if let Some(root) = &root {
            artwork.extend(artwork_frames(root));
        }
        layouts.push(TemplateSlideLayout {
            name,
            zip_path: lp.clone(),
            layout_num,
            placeholders,
            master_name: master.and_then(|m| m.name.clone()),
            master_path,
            theme_colors,
            heading_font: layout_theme.major_font.map(str::to_owned),
            body_font: layout_theme.minor_font.map(str::to_owned),
            background,
            artwork,
            copied_guidance: root
                .as_ref()
                .and_then(crate::template_guidance::copied)
                .unwrap_or_default(),
        });
    }
    Ok(layouts)
}

/// Parts to carry over: themes, masters, layouts and tableStyles plus everything they
/// reference transitively through their relationships.
fn collect_preserved_parts(entries: &ZipEntries) -> Result<HashSet<String>, TemplateError> {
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
                for rel in parse_rels(rels_xml)? {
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
    Ok(keep)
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
    id: String,
    rel_type: String,
    target: String,
    external: bool,
}

fn parse_rels(xml: &str) -> Result<Vec<RelEntry>, TemplateError> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == "Relationship" {
                    let id = attr_val(&e, "Id").unwrap_or_default();
                    let rel_type = attr_val(&e, "Type").unwrap_or_default();
                    let target = attr_val(&e, "Target").unwrap_or_default();
                    let external = attr_val(&e, "TargetMode")
                        .is_some_and(|m| m.eq_ignore_ascii_case("External"));
                    push_template_node(
                        &mut out,
                        RelEntry {
                            id,
                            rel_type,
                            target,
                            external,
                        },
                        "relationship count",
                    )?;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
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

fn parse_theme_xml(xml: &str) -> ParsedTheme {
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

    let mut colors = state.colors;
    link_theme_tokens(&mut colors, &HashMap::new());
    (colors, state.heading_font, state.body_font)
}

/// The first master's `<p:clrMap>`, which maps `tx1`, `bg1`, `tx2` and `bg2` to theme colours.
fn first_master_clr_map(entries: &ZipEntries, masters: &[String]) -> HashMap<String, String> {
    masters
        .first()
        .and_then(|path| entry_text(entries, path))
        .and_then(template_style::parse_tree)
        .and_then(|root| root.child("clrMap").map(template_style::clr_map_of))
        .unwrap_or_default()
}

/// Add presentlib's colour tokens for the theme's slots, each linked to its slot.
///
/// `text`, `background`, `muted` and `surface` stand for `tx1`, `bg1`, `tx2` and `bg2`: their
/// values go through the colour map (standard when `clr_map` is empty), and they are written as
/// those slots, so they follow the master's map in PowerPoint. The accents keep their own slots.
fn link_theme_tokens(colors: &mut HashMap<String, Color>, clr_map: &HashMap<String, String>) {
    for (key, token) in presentlib_ir::theme::DRAWINGML_THEME_TOKENS {
        let Some(slot) = ThemeSlot::from_scheme_val(key).map(ThemeSlot::mapped) else {
            continue;
        };
        let source = clr_map
            .get(slot.scheme_val())
            .map_or(key, String::as_str)
            .to_ascii_lowercase();
        let Some(color) = colors.get(&source).copied() else {
            continue;
        };
        let linked = color.with_theme(slot);
        colors.insert(token.to_owned(), linked);
        if slot.scheme_val() != key {
            colors.insert(slot.scheme_val().to_owned(), linked);
        }
        if token == "background" {
            colors.insert("bg".to_owned(), linked);
        }
    }
}

fn parse_clr_attr(e: &BytesStart<'_>, tag: &str) -> Option<Color> {
    let raw = if tag == "srgbClr" {
        attr_val(e, "val")
    } else {
        attr_val(e, "lastClr").or_else(|| attr_val(e, "val"))
    }?;
    Color::from_hex(&format!("#{}", raw.trim_start_matches('#')))
}

/// Record a theme slot's colour under its slot name, linked to the slot.
fn insert_theme_color(colors: &mut HashMap<String, Color>, slot: &str, color: Color) {
    let color = match ThemeSlot::from_scheme_val(slot) {
        Some(theme_slot) => color.with_theme(theme_slot),
        None => color,
    };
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

type Geometry = (f32, f32, f32, f32);

/// One `<p:sp>` placeholder of a master or layout, before inheritance is applied.
struct RawPlaceholder {
    ph_type: Option<String>,
    ph_idx: Option<String>,
    geometry: Option<Geometry>,
    style: RawTextStyle,
    /// The `lstStyle` levels 2–9 the shape sets itself.
    levels: Vec<RawTextStyle>,
    text: Option<String>,
    chrome_font_size: Option<f32>,
}

/// Every placeholder shape in a master or layout tree, in document order.
fn raw_placeholders(root: &XmlEl) -> Vec<RawPlaceholder> {
    let mut shapes = Vec::new();
    root.find_all("sp", &mut shapes);
    shapes
        .into_iter()
        .filter_map(|sp| {
            let mut found = Vec::new();
            sp.child("nvSpPr")?.find_all("ph", &mut found);
            let ph = found.first()?;
            Some(RawPlaceholder {
                ph_type: ph.attr("type").map(str::to_owned),
                ph_idx: ph.attr("idx").map(str::to_owned),
                geometry: shape_geometry(sp),
                style: RawTextStyle::of_shape(sp),
                levels: RawTextStyle::deeper_levels_of_shape(sp),
                text: template_style::shape_text(sp),
                chrome_font_size: matches!(ph.attr("type"), Some("ftr" | "sldNum" | "dt" | "hdr"))
                    .then(|| template_style::chrome_font_size(sp))
                    .flatten(),
            })
        })
        .collect()
}

/// `<p:spPr><a:xfrm>` offset and extent in points.
fn shape_geometry(sp: &XmlEl) -> Option<Geometry> {
    let xfrm = sp.child("spPr")?.child("xfrm")?;
    let pair = |name: &str, a: &str, b: &str| {
        let el = xfrm.child(name)?;
        let first = el.attr(a)?.parse::<i64>().ok()?;
        let second = el.attr(b)?.parse::<i64>().ok()?;
        Some((first as f32 / EMU_PER_PT, second as f32 / EMU_PER_PT))
    };
    let (x, y) = pair("off", "x", "y")?;
    let (w, h) = pair("ext", "cx", "cy")?;
    Some((x, y, w, h))
}

/// Frames `[x, y, width, height]` in points of a master's or layout's shapes that are not
/// placeholders.
fn artwork_frames(part: &XmlEl) -> Vec<[f32; 4]> {
    let Some(tree) = part.path(&["cSld", "spTree"]) else {
        return Vec::new();
    };
    tree.children
        .iter()
        .filter(|shape| {
            matches!(
                shape.name.as_str(),
                "sp" | "pic" | "grpSp" | "cxnSp" | "graphicFrame"
            )
        })
        .filter(|shape| {
            !shape
                .children
                .iter()
                .any(|nv| nv.path(&["nvPr", "ph"]).is_some())
        })
        .filter_map(|shape| {
            let xfrm = shape
                .path(&["spPr", "xfrm"])
                .or_else(|| shape.path(&["grpSpPr", "xfrm"]))
                .or_else(|| shape.child("xfrm"))?;
            let emu = |el: &str, key: &str| -> Option<f32> {
                let value: f64 = xfrm.child(el)?.attr(key)?.parse().ok()?;
                Some((value / EMU_PER_PT as f64) as f32)
            };
            Some([
                emu("off", "x")?,
                emu("off", "y")?,
                emu("ext", "cx")?,
                emu("ext", "cy")?,
            ])
        })
        .collect()
}

/// A theme part's slot colours (with the standard-map tokens) and its major and minor fonts.
type ParsedTheme = (HashMap<String, Color>, Option<String>, Option<String>);

/// A slide master's placeholders, colour map, text styles, name and theme.
#[derive(Default)]
struct MasterInfo {
    placeholders: Vec<RawPlaceholder>,
    styles: MasterStyles,
    name: Option<String>,
    /// The master's `<p:cSld><p:bg>`, as written.
    background: Option<XmlEl>,
    /// Frames of the master's shapes that are not placeholders.
    artwork: Vec<[f32; 4]>,
    /// The master's own theme: slot colours (and standard-map tokens) and the major and minor
    /// fonts. `None` when the master has no readable theme.
    theme: Option<ParsedTheme>,
}

impl MasterInfo {
    fn from_part(entries: &ZipEntries, path: &str) -> Result<Self, TemplateError> {
        let Some(xml) = entry_text(entries, path) else {
            return Ok(Self::default());
        };
        let Some(root) = template_style::parse_tree(xml) else {
            return Ok(Self::default());
        };
        let theme_rels_path = rels_path_for(path);
        let theme_rel = match theme_rels_path
            .as_deref()
            .and_then(|rels| entry_text(entries, rels))
        {
            Some(rels) => parse_rels(rels)?
                .into_iter()
                .find(|rel| !rel.external && rel.rel_type.ends_with("/theme")),
            None => None,
        };
        let theme = theme_rel
            .and_then(|rel| resolve_rel_target(path, &rel.target))
            .and_then(|theme_path| entry_text(entries, &theme_path))
            .map(parse_theme_xml);
        Ok(Self {
            placeholders: raw_placeholders(&root),
            styles: MasterStyles::from_tree(&root),
            name: parse_csld_name(xml),
            background: root.path(&["cSld", "bg"]).cloned(),
            artwork: artwork_frames(&root),
            theme,
        })
    }

    /// Geometry of the first master placeholder with a matching type or idx.
    fn geometry_for(&self, kind: Option<&str>, index: Option<&str>) -> Option<Geometry> {
        self.placeholders
            .iter()
            .filter(|ph| ph.geometry.is_some())
            .find(|ph| {
                kind.is_some_and(|k| ph.ph_type.as_deref() == Some(k))
                    || index.is_some_and(|i| ph.ph_idx.as_deref() == Some(i))
            })
            .and_then(|ph| ph.geometry)
    }

    /// The master placeholder a layout placeholder inherits text style from: typed placeholders
    /// match by type, content placeholders by idx, then the master body.
    fn style_parent(&self, kind: Option<&str>, index: Option<&str>) -> Option<&RawPlaceholder> {
        let of_type = |k: &str| {
            self.placeholders
                .iter()
                .find(|ph| ph.ph_type.as_deref() == Some(k))
        };
        let of_index = || {
            index.and_then(|i| {
                self.placeholders
                    .iter()
                    .find(|ph| ph.ph_idx.as_deref() == Some(i))
            })
        };
        match kind {
            None | Some("obj") => of_index().or_else(|| of_type("body")),
            Some("ctrTitle") => of_type("ctrTitle").or_else(|| of_type("title")),
            Some("subTitle") => of_type("subTitle").or_else(|| of_type("body")),
            Some(k) => of_type(k).or_else(of_index),
        }
    }
}

/// Theme values and presentation defaults shared by every layout.
#[derive(Clone)]
struct LayoutTheme<'a> {
    colors: &'a HashMap<String, Color>,
    major_font: Option<&'a str>,
    minor_font: Option<&'a str>,
    /// `defaultTextStyle` levels 1–9.
    defaults: Vec<RawTextStyle>,
}

/// The placeholders of one layout, with geometry and text style resolved through `master`.
fn parse_placeholders(
    xml: &str,
    master: Option<&MasterInfo>,
    theme: &LayoutTheme<'_>,
) -> Vec<TemplatePlaceholder> {
    let Some(root) = template_style::parse_tree(xml) else {
        return Vec::new();
    };
    let empty = HashMap::new();
    let clr_map = template_style::clr_map_override(&root)
        .unwrap_or_else(|| master.map_or_else(|| empty.clone(), |m| m.styles.clr_map.clone()));
    let refs = ThemeRefs {
        colors: theme.colors,
        clr_map: &clr_map,
        major_font: theme.major_font,
        minor_font: theme.minor_font,
    };
    raw_placeholders(&root)
        .into_iter()
        .filter_map(|ph| {
            let kind = ph.ph_type.as_deref();
            let index = ph.ph_idx.as_deref();
            let (x_pt, y_pt, width_pt, height_pt) =
                ph.geometry.or_else(|| master?.geometry_for(kind, index))?;
            // Each paragraph level resolves through the same chain: presentation defaults, the
            // master's text styles, the master placeholder, then the layout placeholder.
            let parent = master.and_then(|m| m.style_parent(kind, index));
            let level_style = |level: usize| {
                let mut style = theme.defaults.get(level - 1).cloned().unwrap_or_default();
                if let Some(master) = master {
                    if let Some(raw) = master.styles.for_kind_level(kind, level) {
                        style.merge(raw);
                    }
                    let own = |p: &RawPlaceholder| {
                        if level == 1 {
                            Some(p.style.clone())
                        } else {
                            p.levels.get(level - 2).cloned()
                        }
                    };
                    if let Some(raw) = parent.and_then(own) {
                        style.merge(&raw);
                    }
                }
                let own = if level == 1 {
                    Some(ph.style.clone())
                } else {
                    ph.levels.get(level - 2).cloned()
                };
                if let Some(raw) = own {
                    style.merge(&raw);
                }
                style
            };
            let mut text = level_style(1).resolve(&refs);
            let content_size = ph.chrome_font_size.or_else(|| {
                if ph.style.font_size().is_some() {
                    return None;
                }
                parent?.chrome_font_size
            });
            if let Some(size) = content_size {
                text.font_size_pt = Some(size);
                text.font_size_from_content = true;
            }
            let levels = (2..=template_style::LIST_LEVELS)
                .map(|level| level_style(level).resolve(&refs))
                .collect();
            let default_text = matches!(kind, Some("ftr" | "hdr" | "dt"))
                .then_some(ph.text)
                .flatten();
            Some(TemplatePlaceholder {
                ph_type: ph.ph_type,
                ph_idx: ph.ph_idx,
                x_pt,
                y_pt,
                width_pt,
                height_pt,
                text,
                levels,
                default_text,
            })
        })
        .collect()
}

/// `(key, content_type)` pairs from `[Content_Types].xml`.
type ContentTypeEntries = Vec<(String, String)>;

fn parse_content_types(
    xml: &str,
    kept_parts: &HashSet<String>,
) -> Result<(ContentTypeEntries, ContentTypeEntries), TemplateError> {
    let mut defaults = Vec::new();
    let mut overrides = Vec::new();
    let mut nodes = 0;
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
                        consume_template_node(&mut nodes, "content type count")?;
                        defaults.push((ext.to_ascii_lowercase(), ct));
                    }
                } else if name == "Override"
                    && let (Some(part), Some(ct)) =
                        (attr_val(&e, "PartName"), attr_val(&e, "ContentType"))
                    && let Some(norm) = normalize_zip_path(&part)
                    && kept_parts.contains(&norm)
                {
                    consume_template_node(&mut nodes, "content type count")?;
                    overrides.push((format!("/{norm}"), ct));
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Ok((defaults, overrides))
}

fn consume_template_node(
    nodes: &mut usize,
    description: &'static str,
) -> Result<(), TemplateError> {
    if *nodes >= limits().template_nodes {
        return Err(resource_limit(description));
    }
    *nodes += 1;
    Ok(())
}

pub(super) fn resource_limit(description: &'static str) -> TemplateError {
    TemplateError::ReadIo(std::io::Error::new(
        std::io::ErrorKind::InvalidData,
        format!("template exceeds configured resource limit: {description}"),
    ))
}

pub(super) fn push_template_node<T>(
    values: &mut Vec<T>,
    value: T,
    description: &'static str,
) -> Result<(), TemplateError> {
    if values.len() >= limits().template_nodes {
        return Err(resource_limit(description));
    }
    values.push(value);
    Ok(())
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
    use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};
    use std::io::Write;

    fn minimal_project_template() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (path, xml) in [
            (
                "ppt/presentation.xml",
                r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"/>"#,
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                r#"<Relationships><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/></Relationships>"#,
            ),
            (
                "ppt/slideMasters/slideMaster1.xml",
                r#"<p:sldMaster xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld/></p:sldMaster>"#,
            ),
            (
                "ppt/slideLayouts/slideLayout1.xml",
                r#"<p:sldLayout xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld name="Blank"/></p:sldLayout>"#,
            ),
        ] {
            zip.start_file(path, options).unwrap();
            zip.write_all(xml.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn native_template_bytes_use_input_budget_and_project_templates_use_asset_budget() {
        let bytes = minimal_project_template();
        let options = CompileOptions {
            security: SecurityPolicy::untrusted(),
            limits: ResourceLimits {
                input_bytes: bytes.len() as u64 - 1,
                asset_bytes: bytes.len() as u64,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };

        options.run(|| {
            assert!(matches!(
                parse_template(&bytes),
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("input byte limit")
            ));
            assert!(parse_project_template(&bytes).is_ok());
        });

        let asset_limited = CompileOptions {
            security: SecurityPolicy::untrusted(),
            limits: ResourceLimits {
                input_bytes: bytes.len() as u64,
                asset_bytes: bytes.len() as u64 - 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        asset_limited.run(|| {
            assert!(matches!(
                parse_project_template(&bytes),
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("asset byte limit")
            ));
        });
    }

    #[test]
    fn relationship_count_over_template_node_budget_is_rejected() {
        let options = CompileOptions {
            limits: ResourceLimits {
                template_nodes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        options.run(|| {
            let result = parse_rels(
                r#"<Relationships><Relationship Id="one"/><Relationship Id="two"/></Relationships>"#,
            );
            assert!(matches!(
                result,
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("relationship count")
            ));
        });
    }

    #[test]
    fn content_type_count_over_template_node_budget_is_rejected() {
        let options = CompileOptions {
            limits: ResourceLimits {
                template_nodes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        options.run(|| {
            let xml = r#"<Types><Default Extension="xml" ContentType="application/xml"/><Default Extension="bin" ContentType="application/octet-stream"/></Types>"#;
            let result = parse_content_types(xml, &HashSet::new());
            assert!(matches!(
                result,
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("content type count")
            ));
        });
    }

    #[test]
    fn layout_count_over_template_node_budget_is_rejected() {
        let options = CompileOptions {
            limits: ResourceLimits {
                template_nodes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        let entries = HashMap::from([
            ("ppt/slideLayouts/slideLayout1.xml".to_owned(), Vec::new()),
            ("ppt/slideLayouts/slideLayout2.xml".to_owned(), Vec::new()),
        ]);
        let colors = HashMap::new();
        let theme = LayoutTheme {
            colors: &colors,
            major_font: None,
            minor_font: None,
            defaults: Vec::new(),
        };
        options.run(|| {
            let result = parse_layouts(&entries, &[], &theme);
            assert!(matches!(
                result,
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("template layout count")
            ));
        });
    }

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
        let colors = HashMap::new();
        let theme = LayoutTheme {
            colors: &colors,
            major_font: None,
            minor_font: None,
            defaults: Vec::new(),
        };
        let layouts = parse_layouts(&entries, &[master1, master2], &theme).unwrap();
        assert_eq!(layouts[0].placeholders[0].x_pt, 20.0);
    }

    #[test]
    fn theme_tokens_follow_the_colour_map_and_link_their_slot() {
        // An inverted map, as in some corporate templates: the theme stores dk1 as white and the
        // master maps tx1 to lt1, so text is black.
        let white = Color::rgb(255, 255, 255);
        let black = Color::rgb(0, 0, 0);
        let accent = Color::rgb(10, 20, 30);
        let mut colors = HashMap::new();
        insert_theme_color(&mut colors, "dk1", white);
        insert_theme_color(&mut colors, "lt1", black);
        insert_theme_color(&mut colors, "accent1", accent);
        let map = HashMap::from([
            ("tx1".to_owned(), "lt1".to_owned()),
            ("bg1".to_owned(), "dk1".to_owned()),
        ]);
        link_theme_tokens(&mut colors, &map);

        let text = colors["text"];
        assert_eq!(text, black);
        assert_eq!(text.theme, Some(ThemeSlot::Tx1));
        assert_eq!(colors["tx1"].theme, Some(ThemeSlot::Tx1));
        assert_eq!(colors["background"], white);
        assert_eq!(colors["bg"].theme, Some(ThemeSlot::Bg1));
        // A slot named directly is not mapped.
        assert_eq!(colors["dk1"], white);
        assert_eq!(colors["dk1"].theme, Some(ThemeSlot::Dk1));
        assert_eq!(colors["primary"].theme, Some(ThemeSlot::Accent1));
        assert_eq!(colors["accent1"].theme, Some(ThemeSlot::Accent1));
    }

    #[test]
    fn default_text_style_is_kept_only_when_it_can_be_copied_verbatim() {
        let wrap = |style: &str| {
            format!("<p:presentation><p:sldSz cx=\"1\" cy=\"1\"/>{style}</p:presentation>")
        };
        let plain = r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr sz="1100"><a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:defaultTextStyle>"#;
        assert_eq!(
            default_text_style_element(&wrap(plain)).as_deref(),
            Some(plain)
        );
        for rejected in [
            // A relationship id would point at a part the output does not have.
            r#"<p:defaultTextStyle><a:lvl1pPr><a:defRPr><a:hlinkClick r:id="rId9"/></a:defRPr></a:lvl1pPr></p:defaultTextStyle>"#,
            r#"<p:defaultTextStyle><!-- note --><a:lvl1pPr/></p:defaultTextStyle>"#,
            r#"<p:defaultTextStyle xmlns:x="urn:x"><a:lvl1pPr/></p:defaultTextStyle>"#,
            r#"<p:defaultTextStyle><x:other/></p:defaultTextStyle>"#,
            r#"<p:defaultTextStyle><a:lvl1pPr></p:defaultTextStyle>"#,
        ] {
            assert_eq!(
                default_text_style_element(&wrap(rejected)),
                None,
                "{rejected}"
            );
        }
        assert_eq!(default_text_style_element(&wrap("")), None);
    }
}
